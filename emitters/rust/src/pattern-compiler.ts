// Copyright (c) Microsoft. All rights reserved.

export interface CharRange {
  readonly start: number;
  readonly end: number;
}

export type CharSet = readonly CharRange[];

export type PatternAtom =
  | { readonly kind: "literal"; readonly text: string }
  | { readonly kind: "charset"; readonly ranges: CharSet }
  | { readonly kind: "dot" }
  | { readonly kind: "group"; readonly steps: readonly PatternStep[] };

export interface PatternStep {
  readonly atom: PatternAtom;
  readonly min: number;
  readonly max: number | null;
}

export interface PatternBranch {
  readonly negativePrefixes: readonly string[];
  readonly steps: readonly PatternStep[];
}

export interface CompiledPattern {
  readonly source: string;
  readonly anchoredEnd: boolean;
  readonly branches: readonly PatternBranch[];
}

const ESCAPABLE_LITERALS = new Set(Array.from(".-_:/\\+*?()[]{}^$|"));
const MAX_QUANTIFIER_BOUND = 1024;

function failPattern(pattern: string, reason: string): never {
  throw new Error(`Unsupported ECMA-262 @pattern ${JSON.stringify(pattern)}: ${reason}`);
}

function isPrintableAscii(code: number): boolean {
  return code >= 0x20 && code <= 0x7e;
}

function normalizeRanges(ranges: CharRange[]): CharSet {
  if (ranges.length === 0) return [];
  const sorted = [...ranges].sort((a, b) => a.start - b.start || a.end - b.end);
  const merged: CharRange[] = [sorted[0]];
  for (let i = 1; i < sorted.length; i += 1) {
    const prev = merged[merged.length - 1];
    const next = sorted[i];
    if (next.start <= prev.end + 1) {
      merged[merged.length - 1] = { start: prev.start, end: Math.max(prev.end, next.end) };
    } else {
      merged.push(next);
    }
  }
  return merged;
}

function byteInRanges(byte: number, ranges: CharSet): boolean {
  for (const range of ranges) {
    if (byte >= range.start && byte <= range.end) return true;
  }
  return false;
}

function rangesOverlap(a: CharSet, b: CharSet): boolean {
  for (const left of a) {
    for (const right of b) {
      if (left.start <= right.end && right.start <= left.end) return true;
    }
  }
  return false;
}

function singleByteSet(ch: string): CharSet {
  const code = ch.charCodeAt(0);
  return [{ start: code, end: code }];
}

function isNullable(step: PatternStep): boolean {
  return step.min === 0;
}

function isVariable(step: PatternStep): boolean {
  return step.max === null || step.min < step.max;
}

function followFirstByteSet(
  steps: readonly PatternStep[],
  startIndex: number,
  pattern: string,
): { readonly ranges: CharSet; readonly reachesEnd: boolean } {
  const ranges: CharRange[] = [];
  for (let j = startIndex; j < steps.length; j += 1) {
    const nextStep = steps[j];
    if (nextStep.atom.kind === "dot") {
      failPattern(pattern, "variable-length step before '.*' is not supported");
    }
    ranges.push(...firstByteSet(nextStep, pattern));
    if (!isNullable(nextStep)) {
      return { ranges: normalizeRanges(ranges), reachesEnd: false };
    }
  }
  return { ranges: normalizeRanges(ranges), reachesEnd: true };
}

function firstByteSet(step: PatternStep, pattern: string): CharSet {
  switch (step.atom.kind) {
    case "literal":
      return singleByteSet(step.atom.text[0]);
    case "charset":
      return step.atom.ranges;
    case "group": {
      if (step.atom.steps.length === 0) {
        failPattern(pattern, "empty group is not supported");
      }
      return followFirstByteSet(step.atom.steps, 0, pattern).ranges;
    }
    case "dot":
      failPattern(pattern, "'.' is only supported as a trailing '.*'");
  }
}

function trailingVariableByteSet(step: PatternStep, pattern: string): CharSet | null {
  const variable = isVariable(step);
  switch (step.atom.kind) {
    case "literal":
      return variable ? singleByteSet(step.atom.text[0]) : null;
    case "charset":
      return variable ? step.atom.ranges : null;
    case "dot":
      failPattern(pattern, "'.' is only supported as a trailing '.*'");
    case "group": {
      const inner = step.atom.steps;
      if (inner.length === 0) failPattern(pattern, "empty group is not supported");
      const innerTailRanges: CharRange[] = [];
      for (let k = inner.length - 1; k >= 0; k -= 1) {
        const subTail = trailingVariableByteSet(inner[k], pattern);
        if (subTail !== null) innerTailRanges.push(...subTail);
        if (!isNullable(inner[k])) break;
      }
      const innerTail = innerTailRanges.length > 0 ? normalizeRanges(innerTailRanges) : null;
      const groupFirst = followFirstByteSet(inner, 0, pattern).ranges;
      // Any repeated group (variable OR fixed max > 1) whose trailing variable
      // bytes overlap its own restart requires backtracking.
      if ((step.max === null || step.max > 1) && innerTail !== null) {
        if (rangesOverlap(innerTail, groupFirst)) {
          failPattern(pattern, "ambiguous repeated group requires backtracking");
        }
      }
      if (variable) {
        return innerTail !== null
          ? normalizeRanges([...innerTail, ...groupFirst])
          : groupFirst;
      }
      return innerTail;
    }
  }
}

function parseEscape(source: string, index: number, pattern: string): { ch: string; next: number } {
  if (index >= source.length) failPattern(pattern, "dangling backslash escape");
  const ch = source[index];
  if (!ESCAPABLE_LITERALS.has(ch)) {
    failPattern(pattern, `unsupported escape \\${ch}`);
  }
  return { ch, next: index + 1 };
}

function parseCharClass(source: string, start: number, pattern: string): { ranges: CharSet; next: number } {
  let i = start;
  if (i >= source.length) failPattern(pattern, "unterminated character class");
  if (source[i] === "^") failPattern(pattern, "negated character classes are not supported");
  const ranges: CharRange[] = [];

  const readChar = (): { code: number; next: number } => {
    const ch = source[i];
    if (ch === "\\") {
      const esc = parseEscape(source, i + 1, pattern);
      return { code: esc.ch.charCodeAt(0), next: esc.next };
    }
    const code = source.charCodeAt(i);
    if (!isPrintableAscii(code)) {
      failPattern(pattern, "non-ASCII character in character class");
    }
    return { code, next: i + 1 };
  };

  while (i < source.length && source[i] !== "]") {
    const first = readChar();
    i = first.next;
    if (i + 1 < source.length && source[i] === "-" && source[i + 1] !== "]") {
      i += 1;
      const second = readChar();
      i = second.next;
      if (second.code < first.code) {
        failPattern(pattern, "inverted character range");
      }
      ranges.push({ start: first.code, end: second.code });
    } else {
      ranges.push({ start: first.code, end: first.code });
    }
  }
  if (i >= source.length || source[i] !== "]") {
    failPattern(pattern, "unterminated character class");
  }
  if (ranges.length === 0) failPattern(pattern, "empty character class");
  return { ranges: normalizeRanges(ranges), next: i + 1 };
}

function parseQuantifier(
  source: string,
  start: number,
  pattern: string,
): { min: number; max: number | null; next: number } {
  if (start >= source.length) return { min: 1, max: 1, next: start };
  const ch = source[start];
  let min = 1;
  let max: number | null = 1;
  let next = start;

  if (ch === "*") {
    min = 0;
    max = null;
    next = start + 1;
  } else if (ch === "+") {
    min = 1;
    max = null;
    next = start + 1;
  } else if (ch === "?") {
    min = 0;
    max = 1;
    next = start + 1;
  } else if (ch === "{") {
    const close = source.indexOf("}", start + 1);
    if (close === -1) failPattern(pattern, "unterminated quantifier");
    const body = source.slice(start + 1, close);
    const exact = /^(\d+)$/.exec(body);
    const bounded = /^(\d+),(\d*)$/.exec(body);
    if (exact) {
      min = Number(exact[1]);
      max = min;
    } else if (bounded) {
      min = Number(bounded[1]);
      max = bounded[2] === "" ? null : Number(bounded[2]);
    } else {
      failPattern(pattern, `invalid quantifier {${body}}`);
    }
    if (!Number.isSafeInteger(min) || min > MAX_QUANTIFIER_BOUND) {
      failPattern(pattern, `quantifier minimum ${min} exceeds supported bound`);
    }
    if (
      max !== null &&
      (!Number.isSafeInteger(max) || max === 0 || max < min || max > MAX_QUANTIFIER_BOUND)
    ) {
      failPattern(pattern, `invalid quantifier bounds {${body}}`);
    }
    next = close + 1;
  }

  if (next > start && next < source.length && (source[next] === "?" || source[next] === "+")) {
    failPattern(pattern, "lazy or possessive quantifiers are not supported");
  }
  return { min, max, next };
}

function parseNegativeLookahead(
  source: string,
  start: number,
  pattern: string,
): { prefixes: string[]; next: number } {
  // start points just after "(?!"
  let i = start;
  const prefixes: string[] = [];
  let current = "";
  while (i < source.length) {
    const ch = source[i];
    if (ch === ")") {
      if (current.length === 0) failPattern(pattern, "empty alternative in negative lookahead");
      prefixes.push(current);
      return { prefixes, next: i + 1 };
    }
    if (ch === "|") {
      if (current.length === 0) failPattern(pattern, "empty alternative in negative lookahead");
      prefixes.push(current);
      current = "";
      i += 1;
      continue;
    }
    if (ch === "\\") {
      const esc = parseEscape(source, i + 1, pattern);
      current += esc.ch;
      i = esc.next;
      continue;
    }
    if ("()[]{}*+?^$.".includes(ch)) {
      failPattern(pattern, `non-literal '${ch}' inside negative lookahead`);
    }
    const code = source.charCodeAt(i);
    if (!isPrintableAscii(code)) {
      failPattern(pattern, "non-ASCII character inside negative lookahead");
    }
    current += ch;
    i += 1;
  }
  failPattern(pattern, "unterminated negative lookahead");
}

function splitTopLevelAlternatives(body: string, pattern: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let inClass = false;
  let start = 0;
  for (let i = 0; i < body.length; i += 1) {
    const ch = body[i];
    if (ch === "\\") {
      i += 1;
      continue;
    }
    if (inClass) {
      if (ch === "]") inClass = false;
      continue;
    }
    if (ch === "[") inClass = true;
    else if (ch === "(") depth += 1;
    else if (ch === ")") {
      depth -= 1;
      if (depth < 0) failPattern(pattern, "unmatched closing parenthesis");
    } else if (ch === "|" && depth === 0) {
      parts.push(body.slice(start, i));
      start = i + 1;
    }
  }
  if (inClass) failPattern(pattern, "unterminated character class");
  if (depth !== 0) failPattern(pattern, "unmatched opening parenthesis");
  parts.push(body.slice(start));
  return parts;
}

function unwrapSingleOuterGroup(body: string): string {
  if (!body.startsWith("(") || !body.endsWith(")")) return body;
  if (body.startsWith("(?!") || body.startsWith("(?=") || body.startsWith("(?<")) return body;
  let depth = 0;
  let inClass = false;
  for (let i = 0; i < body.length; i += 1) {
    const ch = body[i];
    if (ch === "\\") {
      i += 1;
      continue;
    }
    if (inClass) {
      if (ch === "]") inClass = false;
      continue;
    }
    if (ch === "[") inClass = true;
    else if (ch === "(") depth += 1;
    else if (ch === ")") {
      depth -= 1;
      if (depth === 0 && i < body.length - 1) return body;
    }
  }
  if (body.startsWith("(?:")) return body.slice(3, -1);
  return body.slice(1, -1);
}

function parseSteps(source: string, pattern: string, allowNestedGroup: boolean): PatternStep[] {
  const rawSteps: PatternStep[] = [];
  let i = 0;
  while (i < source.length) {
    const ch = source[i];
    let atom: PatternAtom;
    if (ch === "[") {
      const cls = parseCharClass(source, i + 1, pattern);
      atom = { kind: "charset", ranges: cls.ranges };
      i = cls.next;
    } else if (ch === ".") {
      atom = { kind: "dot" };
      i += 1;
    } else if (ch === "(") {
      if (!allowNestedGroup) failPattern(pattern, "deeply nested groups are not supported");
      if (source.startsWith("(?:", i)) {
        i += 3;
      } else if (source.startsWith("(?", i)) {
        failPattern(pattern, "unsupported group construct");
      } else {
        i += 1;
      }
      let depth = 1;
      let inClass = false;
      const groupStart = i;
      while (i < source.length && depth > 0) {
        const g = source[i];
        if (g === "\\") {
          i += 2;
          continue;
        }
        if (inClass) {
          if (g === "]") inClass = false;
          i += 1;
          continue;
        }
        if (g === "[") inClass = true;
        else if (g === "(") depth += 1;
        else if (g === ")") depth -= 1;
        else if (g === "|" && depth === 1) {
          failPattern(pattern, "alternation inside nested group is not supported");
        }
        if (depth > 0) i += 1;
      }
      if (depth !== 0) failPattern(pattern, "unterminated group");
      const inner = source.slice(groupStart, i);
      i += 1; // consume ')'
      const innerSteps = parseSteps(inner, pattern, false);
      if (innerSteps.length === 0) failPattern(pattern, "empty group is not supported");
      atom = { kind: "group", steps: innerSteps };
    } else if (ch === "\\") {
      const esc = parseEscape(source, i + 1, pattern);
      atom = { kind: "literal", text: esc.ch };
      i = esc.next;
    } else if ("^$)]}*+?|".includes(ch)) {
      failPattern(pattern, `unexpected metacharacter '${ch}'`);
    } else {
      const code = source.charCodeAt(i);
      if (!isPrintableAscii(code)) {
        failPattern(pattern, "non-ASCII character in pattern");
      }
      atom = { kind: "literal", text: ch };
      i += 1;
    }

    const quant = parseQuantifier(source, i, pattern);
    i = quant.next;
    rawSteps.push({ atom, min: quant.min, max: quant.max });
  }

  // Merge adjacent fixed single-occurrence literals into one literal token.
  const merged: PatternStep[] = [];
  for (const step of rawSteps) {
    const prev = merged[merged.length - 1];
    if (
      prev &&
      prev.atom.kind === "literal" &&
      prev.min === 1 &&
      prev.max === 1 &&
      step.atom.kind === "literal" &&
      step.min === 1 &&
      step.max === 1
    ) {
      merged[merged.length - 1] = {
        atom: { kind: "literal", text: prev.atom.text + step.atom.text },
        min: 1,
        max: 1,
      };
    } else {
      merged.push(step);
    }
  }
  return merged;
}

function validateStepsLinear(
  steps: readonly PatternStep[],
  anchoredEnd: boolean,
  pattern: string,
  allowTrailingDot = true,
): void {
  if (steps.length === 0) {
    failPattern(pattern, "empty branch is not supported");
  }
  for (let i = 0; i < steps.length; i += 1) {
    const step = steps[i];
    const isLast = i === steps.length - 1;
    if (step.atom.kind === "dot") {
      if (!allowTrailingDot || !isLast || step.min !== 0 || step.max !== null) {
        failPattern(pattern, "'.' is only supported as a trailing '.*'");
      }
      continue;
    }
    if (step.atom.kind === "group") {
      validateStepsLinear(
        step.atom.steps,
        true,
        pattern,
        allowTrailingDot && isLast && step.max === 1,
      );
      // Group must consume at least 1 byte on every iteration.
      const minBytes = step.atom.steps.reduce((sum, s) => sum + s.min, 0);
      if (minBytes === 0) {
        failPattern(pattern, "nullable group is not supported");
      }
    }
    if (!isLast) {
      const tailSet = trailingVariableByteSet(step, pattern);
      if (tailSet !== null) {
        const follow = followFirstByteSet(steps, i + 1, pattern);
        if (rangesOverlap(tailSet, follow.ranges)) {
          failPattern(pattern, "ambiguous sequence requires backtracking");
        }
      }
    } else if (step.atom.kind === "group" && (step.max === null || step.max > 1)) {
      // Ensure repeated group's tail doesn't collide with its own start.
      trailingVariableByteSet(step, pattern);
    }
  }
  if (!anchoredEnd) {
    const last = steps[steps.length - 1];
    if (last.atom.kind !== "dot" || last.min !== 0 || last.max !== null) {
      failPattern(pattern, "unanchored end is only supported with trailing '.*'");
    }
  }
}

export function compilePattern(pattern: string): CompiledPattern {
  if (pattern.length === 0) {
    failPattern(pattern, "pattern must be start-anchored with '^'");
  }
  // In ECMA-262 RegExp, top-level '|' has lower precedence than '^' and '$',
  // so `^a|b$` means `(^a)|(b$)`, NOT `^(a|b)$`. Reject ungrouped alternation.
  if (splitTopLevelAlternatives(pattern, pattern).length > 1) {
    failPattern(pattern, "ungrouped top-level alternation is not supported; wrap alternatives in ^(...)$");
  }
  if (!pattern.startsWith("^")) {
    failPattern(pattern, "pattern must be start-anchored with '^'");
  }
  let body = pattern.slice(1);
  let anchoredEnd = false;
  if (body.endsWith("$")) {
    // Verify '$' is not escaped by counting preceding backslashes.
    let slashes = 0;
    for (let i = body.length - 2; i >= 0 && body[i] === "\\"; i -= 1) slashes += 1;
    if (slashes % 2 === 0) {
      anchoredEnd = true;
      body = body.slice(0, -1);
    }
  }
  const unwrapped = unwrapSingleOuterGroup(body);
  const rawBranches = splitTopLevelAlternatives(unwrapped, pattern);
  const branches: PatternBranch[] = rawBranches.map((rawBranch) => {
    let rest = rawBranch;
    const negativePrefixes: string[] = [];
    while (rest.startsWith("(?!")) {
      const lookahead = parseNegativeLookahead(rest, 3, pattern);
      negativePrefixes.push(...lookahead.prefixes);
      rest = rest.slice(lookahead.next);
    }
    const steps = parseSteps(rest, pattern, true);
    validateStepsLinear(steps, anchoredEnd, pattern);
    return { negativePrefixes, steps };
  });

  return { source: pattern, anchoredEnd, branches };
}

function evalSteps(
  bytes: Uint8Array,
  text: string,
  startPos: number,
  steps: readonly PatternStep[],
  anchoredEnd: boolean,
): number | null {
  let pos = startPos;
  for (const step of steps) {
    if (step.atom.kind === "dot") {
      if (!anchoredEnd) {
        return bytes.length;
      }
      // Match all remaining chars except ECMA-262 line terminators (\n, \r, \u2028, \u2029).
      const tail = Buffer.from(bytes.subarray(pos)).toString("utf8");
      if (/[\n\r\u2028\u2029]/.test(tail)) return null;
      return bytes.length;
    }
    if (step.atom.kind === "literal") {
      const lit = Buffer.from(step.atom.text, "ascii");
      let count = 0;
      while (step.max === null || count < step.max) {
        if (pos + lit.length > bytes.length) break;
        let eq = true;
        for (let k = 0; k < lit.length; k += 1) {
          if (bytes[pos + k] !== lit[k]) {
            eq = false;
            break;
          }
        }
        if (!eq) break;
        pos += lit.length;
        count += 1;
      }
      if (count < step.min) return null;
    } else if (step.atom.kind === "charset") {
      let count = 0;
      while (pos < bytes.length && (step.max === null || count < step.max)) {
        if (!byteInRanges(bytes[pos], step.atom.ranges)) break;
        pos += 1;
        count += 1;
      }
      if (count < step.min) return null;
    } else if (step.atom.kind === "group") {
      let count = 0;
      while (step.max === null || count < step.max) {
        const nextPos = evalSteps(bytes, text, pos, step.atom.steps, true);
        if (nextPos === null || nextPos === pos) break;
        pos = nextPos;
        count += 1;
      }
      if (count < step.min) return null;
    }
  }
  return pos;
}

/** Evaluates a CompiledPattern with the exact semantics of the emitted Rust matcher. */
export function evaluateCompiledPattern(compiled: CompiledPattern, input: string): boolean {
  const bytes = Buffer.from(input, "utf8");
  for (const branch of compiled.branches) {
    if (branch.negativePrefixes.some((prefix) => input.startsWith(prefix))) {
      continue;
    }
    const endPos = evalSteps(bytes, input, 0, branch.steps, compiled.anchoredEnd);
    if (endPos === null) continue;
    if (!compiled.anchoredEnd || endPos === bytes.length) return true;
  }
  return false;
}

function rustByteLit(code: number): string {
  const ch = String.fromCharCode(code);
  if (ch === "'" || ch === "\\") return `b'\\${ch}'`;
  return `b'${ch}'`;
}

function rustByteString(text: string): string {
  let out = 'b"';
  for (const ch of text) {
    if (ch === "\\" || ch === '"') out += `\\${ch}`;
    else out += ch;
  }
  return out + '"';
}

function rustBytePattern(ranges: CharSet): string {
  return ranges
    .map((range) =>
      range.start === range.end
        ? rustByteLit(range.start)
        : `${rustByteLit(range.start)}..=${rustByteLit(range.end)}`,
    )
    .join(" | ");
}

function rustBytePredicate(expr: string, ranges: CharSet): string {
  return `matches!(${expr}, ${rustBytePattern(ranges)})`;
}

function emitStepsRust(
  steps: readonly PatternStep[],
  anchoredEnd: boolean,
  indent: string,
  posVar: string,
  failStmt: string,
  depth: number,
): string[] {
  const lines: string[] = [];
  for (let i = 0; i < steps.length; i += 1) {
    const step = steps[i];
    if (step.atom.kind === "dot") {
      if (anchoredEnd) {
        lines.push(
          `${indent}if value[${posVar}..].chars().any(|c| matches!(c, '\\n' | '\\r' | '\\u{2028}' | '\\u{2029}')) {`,
          `${indent}    ${failStmt}`,
          `${indent}}`,
          `${indent}${posVar} = bytes.len();`,
        );
      }
      continue;
    }
    if (step.atom.kind === "literal") {
      const lit = rustByteString(step.atom.text);
      const len = step.atom.text.length;
      if (step.min === 1 && step.max === 1) {
        if (len === 1) {
          lines.push(
            `${indent}if bytes.get(${posVar}) != Some(&${rustByteLit(step.atom.text.charCodeAt(0))}) {`,
            `${indent}    ${failStmt}`,
            `${indent}}`,
            `${indent}${posVar} += 1;`,
          );
        } else {
          lines.push(
            `${indent}if !bytes[${posVar}..].starts_with(${lit}) {`,
            `${indent}    ${failStmt}`,
            `${indent}}`,
            `${indent}${posVar} += ${len};`,
          );
        }
      } else {
        const needsCount = step.min > 0 || step.max !== null;
        const countVar = `count_${depth}_${i}`;
        if (needsCount) {
          lines.push(`${indent}let mut ${countVar} = 0usize;`);
        }
        const cap = step.max === null ? "" : ` && ${countVar} < ${step.max}`;
        lines.push(
          `${indent}while bytes[${posVar}..].starts_with(${lit})${cap} {`,
          `${indent}    ${posVar} += ${len};`,
        );
        if (needsCount) {
          lines.push(`${indent}    ${countVar} += 1;`);
        }
        lines.push(`${indent}}`);
        if (step.min > 0) {
          lines.push(
            `${indent}if ${countVar} < ${step.min} {`,
            `${indent}    ${failStmt}`,
            `${indent}}`,
          );
        }
      }
      continue;
    }
    if (step.atom.kind === "charset") {
      if (step.min === 1 && step.max === 1) {
        const failExpr = failStmt.replace(/;$/, "");
        lines.push(
          `${indent}match bytes.get(${posVar}).copied() {`,
          `${indent}    Some(${rustBytePattern(step.atom.ranges)}) => ${posVar} += 1,`,
          `${indent}    _ => ${failExpr},`,
          `${indent}}`,
        );
      } else if (step.min === step.max) {
        lines.push(
          `${indent}if bytes.len().saturating_sub(${posVar}) < ${step.min}`,
          `${indent}    || !bytes[${posVar}..${posVar} + ${step.min}]`,
          `${indent}        .iter()`,
          `${indent}        .all(|&b| ${rustBytePredicate("b", step.atom.ranges)})`,
          `${indent}{`,
          `${indent}    ${failStmt}`,
          `${indent}}`,
          `${indent}${posVar} += ${step.min};`,
        );
      } else {
        const needsCount = step.min > 0 || step.max !== null;
        const countVar = `count_${depth}_${i}`;
        if (needsCount) {
          lines.push(`${indent}let mut ${countVar} = 0usize;`);
        }
        if (step.max === null) {
          lines.push(
            `${indent}while bytes`,
            `${indent}    .get(${posVar})`,
            `${indent}    .is_some_and(|&b| ${rustBytePredicate("b", step.atom.ranges)})`,
            `${indent}{`,
          );
        } else {
          lines.push(
            `${indent}while ${countVar} < ${step.max}`,
            `${indent}    && bytes`,
            `${indent}        .get(${posVar})`,
            `${indent}        .is_some_and(|&b| ${rustBytePredicate("b", step.atom.ranges)})`,
            `${indent}{`,
          );
        }
        lines.push(`${indent}    ${posVar} += 1;`);
        if (needsCount) {
          lines.push(`${indent}    ${countVar} += 1;`);
        }
        lines.push(`${indent}}`);
        if (step.min > 0) {
          lines.push(
            `${indent}if ${countVar} < ${step.min} {`,
            `${indent}    ${failStmt}`,
            `${indent}}`,
          );
        }
      }
      continue;
    }
    if (step.atom.kind === "group") {
      const needsCount = step.min > 0 || step.max !== null;
      const countVar = `groups_${depth}_${i}`;
      const subPos = `next_${depth}_${i}`;
      if (needsCount) {
        lines.push(`${indent}let mut ${countVar} = 0usize;`);
      }
      const loopHeader = step.max === null ? "loop" : `while ${countVar} < ${step.max}`;
      lines.push(
        `${indent}${loopHeader} {`,
        `${indent}    let mut ${subPos} = ${posVar};`,
        ...emitStepsRust(step.atom.steps, true, `${indent}    `, subPos, "break;", depth + 1),
        `${indent}    ${posVar} = ${subPos};`,
      );
      if (needsCount) {
        lines.push(`${indent}    ${countVar} += 1;`);
      }
      lines.push(`${indent}}`);
      if (step.min > 0) {
        lines.push(
          `${indent}if ${countVar} < ${step.min} {`,
          `${indent}    ${failStmt}`,
          `${indent}}`,
        );
      }
    }
  }
  return lines;
}

function emitBranchRust(branch: PatternBranch, anchoredEnd: boolean, indent: string): string[] {
  // Fast path: unanchored `^(?!a|b).*`
  if (
    !anchoredEnd &&
    branch.steps.length === 1 &&
    branch.steps[0].atom.kind === "dot" &&
    branch.steps[0].min === 0 &&
    branch.steps[0].max === null
  ) {
    if (branch.negativePrefixes.length === 0) {
      return [`${indent}return true;`];
    }
    const checks = branch.negativePrefixes.map((p) => `!bytes.starts_with(${rustByteString(p)})`);
    const cond = checks.join(" && ");
    if (`${indent}if ${cond} {`.length <= 100) {
      return [`${indent}if ${cond} {`, `${indent}    return true;`, `${indent}}`];
    }
    return [
      `${indent}if ${checks.join(`\n${indent}    && `)}`,
      `${indent}{`,
      `${indent}    return true;`,
      `${indent}}`,
    ];
  }

  // Fast path: anchored single exact literal `^lit$` without lookaheads
  if (
    anchoredEnd &&
    branch.negativePrefixes.length === 0 &&
    branch.steps.length === 1 &&
    branch.steps[0].atom.kind === "literal" &&
    branch.steps[0].min === 1 &&
    branch.steps[0].max === 1
  ) {
    return [
      `${indent}if bytes == ${rustByteString(branch.steps[0].atom.text)} {`,
      `${indent}    return true;`,
      `${indent}}`,
    ];
  }

  const lines: string[] = [];
  const label = "'branch";
  lines.push(`${indent}${label}: {`);
  for (const prefix of branch.negativePrefixes) {
    lines.push(
      `${indent}    if bytes.starts_with(${rustByteString(prefix)}) {`,
      `${indent}        break ${label};`,
      `${indent}    }`,
    );
  }
  lines.push(`${indent}    let mut pos = 0usize;`);
  lines.push(
    ...emitStepsRust(branch.steps, anchoredEnd, `${indent}    `, "pos", `break ${label};`, 0),
  );
  if (anchoredEnd) {
    lines.push(
      `${indent}    if pos == bytes.len() {`,
      `${indent}        return true;`,
      `${indent}    }`,
    );
  } else {
    lines.push(`${indent}    return true;`);
  }
  lines.push(`${indent}}`);
  return lines;
}

/** Renders a compiled ECMA-262 pattern into a standalone zero-dep Rust matcher function. */
export function emitRustPatternFn(fnName: string, compiled: CompiledPattern): string {
  const needsValue = compiled.anchoredEnd &&
    compiled.branches.some((b) => b.steps.some((s) => s.atom.kind === "dot"));
  const bodyLines: string[] = [];
  bodyLines.push(`    let bytes = value.as_bytes();`);
  for (const branch of compiled.branches) {
    bodyLines.push(...emitBranchRust(branch, compiled.anchoredEnd, "    "));
  }
  bodyLines.push("    false");

  // Optimize simple single-branch functions that immediately return on a prefix check.
  if (
    compiled.branches.length === 1 &&
    !compiled.anchoredEnd &&
    compiled.branches[0].steps.length === 1 &&
    compiled.branches[0].steps[0].atom.kind === "dot" &&
    compiled.branches[0].negativePrefixes.length > 0
  ) {
    const checks = compiled.branches[0].negativePrefixes.map(
      (p) => `!bytes.starts_with(${rustByteString(p)})`,
    );
    const expr = checks.join(" && ");
    const line = `    ${expr}`;
    return [
      `fn ${fnName}(value: &str) -> bool {`,
      "    let bytes = value.as_bytes();",
      line.length <= 100 ? line : `    ${checks.join("\n        && ")}`,
      "}",
    ].join("\n");
  }

  void needsValue;
  return [
    `fn ${fnName}(value: &str) -> bool {`,
    ...bodyLines,
    "}",
  ].join("\n");
}
