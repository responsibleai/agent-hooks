// Copyright (c) Microsoft. All rights reserved.

import type { Field, WireConstraints } from "./contract.js";

const keywords = new Set(
  "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while abstract become box do final gen macro override priv try typeof unsized virtual yield".split(" "),
);

export function fail(reason: string): never {
  throw new Error(`Rust emitter: ${reason}`);
}

export function ordered<T>(items: readonly T[], key: (item: T) => string): T[] {
  return [...items].sort((a, b) => (key(a) < key(b) ? -1 : key(a) > key(b) ? 1 : 0));
}

export function claim(names: Set<string>, name: string, reason: string): string {
  if (names.has(name)) fail(`${reason}: ${name}`);
  names.add(name);
  return name;
}

function words(name: string): string[] {
  const result = name.match(/[A-Za-z0-9]+/g);
  if (result === null) fail("unsupported empty Rust identifier");
  return result;
}

function escaped(name: string): string {
  return keywords.has(name) ? `${name}_` : /^[0-9]/.test(name) ? `_${name}` : name;
}

export function typeName(name: string): string {
  const id = words(name).map((part) => part[0].toUpperCase() + part.slice(1)).join("");
  return id === "Self" ? "SelfType" : escaped(id);
}

export function fieldName(name: string): string {
  return escaped(
    words(name)
      .join("_")
      .replace(/([A-Z])(?=[A-Z][a-z])/g, "$1_")
      .replace(/([a-z0-9])([A-Z])/g, "$1_$2")
      .toLowerCase(),
  );
}

export function constName(name: string): string {
  return fieldName(name).toUpperCase();
}

export function rustString(value: string): string {
  if (typeof value !== "string") fail("expected a wire string");
  let result = '"';
  for (const character of value) {
    const code = character.codePointAt(0)!;
    if (code >= 0xd800 && code <= 0xdfff) fail("unpaired surrogate in a wire string");
    if (character === "\\" || character === '"') {
      result += `\\${character}`;
    } else if (code < 0x20 || code > 0x7e) {
      result += `\\u{${code.toString(16)}}`;
    } else {
      result += character;
    }
  }
  return result + '"';
}

/** Normalizes TypeSpec documentation for a `///` comment; undefined when there is nothing to document. */
export function doc(text: string | undefined): string | undefined {
  if (!text) return undefined;
  const trimmed = text.trimEnd();
  if (!trimmed) return undefined;
  return trimmed
    .split(/\r\n|[\n\r\u0085\u2028\u2029]/)
    .map((line) =>
      line.trimEnd().replace(
        /[\x00-\x08\x0b\x0c\x0e-\x1f\u202a-\u202e\u2066-\u2069]/g,
        (control) => `\\u{${control.charCodeAt(0).toString(16)}}`,
      ),
    )
    .join("\n");
}

// rustfmt orders `use` items as snake_case, then CamelCase, then SCREAMING_CASE.
function rustImportOrder(a: string, b: string): number {
  const rank = (s: string): number =>
    /^[a-z]/.test(s) ? 0 : /^[A-Z0-9_]+$/.test(s) ? 2 : 1;
  const diff = rank(a) - rank(b);
  if (diff !== 0) return diff;
  return a < b ? -1 : a > b ? 1 : 0;
}

/** A rustfmt-formatted `use prefix{...};` statement. */
export function rustUseList(prefix: string, items: readonly string[]): string {
  const sorted = [...items].sort(rustImportOrder);
  const single = `${prefix}{${sorted.join(", ")}};`;
  if (single.length <= 100) return single;
  const lines: string[] = [`${prefix}{`];
  let current = "    ";
  for (const item of sorted) {
    const token = `${item},`;
    if (current === "    ") {
      current += token;
    } else if (current.length + 1 + token.length <= 100) {
      current += ` ${token}`;
    } else {
      lines.push(current);
      current = `    ${token}`;
    }
  }
  if (current.length > 4) lines.push(current);
  lines.push("};");
  return lines.join("\n");
}

export function isElidedLiteral(field: Field): boolean {
  return !field.optional && field.type.kind === "literal";
}

export function mergeConstraints(
  outer?: WireConstraints,
  inner?: WireConstraints,
): WireConstraints | undefined {
  if (!outer && !inner) return undefined;
  return {
    ...(inner ?? {}),
    ...(outer ?? {}),
  };
}
