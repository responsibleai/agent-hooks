// Copyright (c) Microsoft. All rights reserved.

import { createNamePolicy, List, Output, render, type Children } from "@alloy-js/core";
import {
  AssociatedType,
  CrateDirectory,
  Declaration as RustDeclaration,
  DeriveAttribute,
  DocComment,
  EnumDeclaration,
  EnumVariant,
  Field as RustField,
  FunctionDeclaration,
  Name,
  SourceFile,
  StructDeclaration,
  TraitDeclaration,
} from "@alloy-js/rust";
import {
  checkValueCycles,
  type ContractGraph,
  type Declaration,
  type Field,
  type HookInterface,
  type Operation,
  type PointMetadata,
  type WireConstraints,
  type WireLiteral,
  type WireType,
} from "./inspect.js";
import { compilePattern, emitRustPatternFn } from "./pattern-compiler.js";

type ModelDecl = Extract<Declaration, { kind: "model" }>;
type EnumDecl = Extract<Declaration, { kind: "enum" }>;
type AliasDecl = Extract<Declaration, { kind: "alias" }>;
type UnionDecl = Extract<Declaration, { kind: "union" }>;

export type RenderedFiles = Readonly<Record<string, string>>;

const namePolicy = createNamePolicy((name) => name);

function commaLines(children: readonly Children[]): Children {
  return <List comma hardline enderPunctuation>{[...children]}</List>;
}

function sections(...children: Children[]): Children {
  return <List doubleHardline>{children}</List>;
}

const keywords = new Set(
  "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while abstract become box do final gen macro override priv try typeof unsized virtual yield".split(" "),
);

function fail(reason: string): never {
  throw new Error(`Rust emitter: ${reason}`);
}

function ordered<T>(items: readonly T[], key: (item: T) => string): T[] {
  return [...items].sort((a, b) => (key(a) < key(b) ? -1 : key(a) > key(b) ? 1 : 0));
}

function claim(names: Set<string>, name: string, reason: string): string {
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

function typeName(name: string): string {
  const id = words(name).map((part) => part[0].toUpperCase() + part.slice(1)).join("");
  return id === "Self" ? "SelfType" : escaped(id);
}

function fieldName(name: string): string {
  return escaped(
    words(name)
      .join("_")
      .replace(/([A-Z])(?=[A-Z][a-z])/g, "$1_")
      .replace(/([a-z0-9])([A-Z])/g, "$1_$2")
      .toLowerCase(),
  );
}

function constName(name: string): string {
  return fieldName(name).toUpperCase();
}

function rustString(value: string): string {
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

function doc(text: string | undefined): string | undefined {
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

function docCommentBlock(text: string | undefined, indent = ""): string[] {
  const clean = doc(text);
  if (!clean) return [];
  return clean.split("\n").map((line) => (line.length === 0 ? `${indent}///` : `${indent}/// ${line}`));
}

function rustImportOrder(a: string, b: string): number {
  const rank = (s: string): number =>
    /^[a-z]/.test(s) ? 0 : /^[A-Z0-9_]+$/.test(s) ? 2 : 1;
  const diff = rank(a) - rank(b);
  if (diff !== 0) return diff;
  return a < b ? -1 : a > b ? 1 : 0;
}

function rustUseList(prefix: string, items: readonly string[]): string {
  const sorted = [...items].sort(rustImportOrder);
  const single = `${prefix}{${sorted.join(", ")}};`;
  if (single.length <= 100) return single;
  const lines: string[] = [`${prefix}{`];
  let current = "    ";
  for (let i = 0; i < sorted.length; i += 1) {
    const item = sorted[i];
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

function matchArm(indent: string, pattern: string, expr: string): string {
  const inline = `${indent}${pattern} => ${expr},`;
  if (inline.length <= 100) return inline;
  return `${indent}${pattern} => {\n${indent}    ${expr}\n${indent}}`;
}

function fnHeader(name: string, params: readonly string[]): string {
  const inline = `fn ${name}(${params.join(", ")}) {`;
  if (inline.length <= 100) return inline;
  return `fn ${name}(\n${params.map((p) => `    ${p},`).join("\n")}\n) {`;
}

function list(prefix: string, items: readonly string[], suffix: string, width = 60): string {
  const contents = items.join(", ");
  const inline = prefix + contents + suffix;
  if (inline.length <= 100 && contents.length <= width) return inline;
  const indent = prefix.match(/^\s*/)?.[0] ?? "";
  return `${prefix}\n${items.map((item) => `${indent}    ${item},\n`).join("")}${indent}${suffix}`;
}

function isElidedLiteral(field: Field): boolean {
  return !field.optional && field.type.kind === "literal";
}

function mergeConstraints(
  outer?: WireConstraints,
  inner?: WireConstraints,
): WireConstraints | undefined {
  if (!outer && !inner) return undefined;
  return {
    ...(inner ?? {}),
    ...(outer ?? {}),
  };
}

class Renderer {
  readonly #graph: ContractGraph;
  readonly #names = new Set(
    "WireError WireJsonError WireResult Wire Checked Json PayloadTimestamp Tag Object SCHEMA_ROOTS SPEC_VERSION SchemaRoot ValidationError ValidateWire TransformTarget JcsRequiredMember InterceptionPointMetadata RawValue Entry BTreeMap HashMap HashSet Box Vec Option Some None Result Ok Err String Deserialize DeserializeOwned Deserializer Serialize Serializer SerializeMap MapAccess Visitor FromStr Send Sync Sized Arc Deref DerefMut".split(" "),
  );
  readonly #declarations = new Map<string, { type: Declaration; name: string }>();
  readonly #hasFloatMemo = new Map<string, boolean>();
  readonly #canDefaultMemo = new Map<string, boolean>();
  readonly #patterns = new Map<string, string>();
  readonly #sharedPatterns = new Set<string>();
  readonly #schemaNodeNames = new Map<string, string>();

  constructor(graph: ContractGraph) {
    this.#graph = graph;
    const sourceNames = new Set<string>();
    for (const type of graph.declarations) {
      claim(sourceNames, type.name, "duplicate graph declaration");
      this.#declarations.set(type.name, {
        type,
        name: claim(this.#names, typeName(type.name), "colliding Rust type identifier"),
      });
    }
  }

  #get(name: string): { type: Declaration; name: string } {
    return this.#declarations.get(name) ?? fail(`unknown graph declaration reference: ${name}`);
  }

  #fileHeader(): string {
    return [
      "// Copyright (c) Microsoft. All rights reserved.",
      "",
      `// @generated from spec/${this.#graph.edition} by @agent-hooks/emitter-rust. Do not edit.`,
    ].join("\n");
  }

  #patternFn(pattern: string, shared = false): string {
    let fnName = this.#patterns.get(pattern);
    if (fnName === undefined) {
      compilePattern(pattern);
      fnName = `match_pattern_${this.#patterns.size}`;
      this.#patterns.set(pattern, fnName);
    }
    if (shared) this.#sharedPatterns.add(pattern);
    return fnName;
  }

  #typeHasFloat(type: WireType, visiting = new Set<string>()): boolean {
    switch (type.kind) {
      case "float":
        return true;
      case "array":
      case "record":
      case "nullable":
        return this.#typeHasFloat(type.value, visiting);
      case "ref":
        return this.#declHasFloat(type.name, visiting);
      default:
        return false;
    }
  }

  #declHasFloat(name: string, visiting = new Set<string>()): boolean {
    const cached = this.#hasFloatMemo.get(name);
    if (cached !== undefined) return cached;
    if (visiting.has(name)) return false;
    visiting.add(name);
    const { type } = this.#get(name);
    let result = false;
    if (type.kind === "model") {
      result =
        type.fields.some((f) => !isElidedLiteral(f) && this.#typeHasFloat(f.type, visiting)) ||
        (type.additional !== null && this.#typeHasFloat(type.additional, visiting));
    } else if (type.kind === "alias") {
      result = this.#typeHasFloat(type.type, visiting);
    } else if (type.kind === "union") {
      result = type.variants.some((v) => this.#typeHasFloat(v, visiting));
    }
    visiting.delete(name);
    this.#hasFloatMemo.set(name, result);
    return result;
  }

  #fieldHasValidDefault(field: Field, visiting = new Set<string>()): boolean {
    if (field.optional) return true;
    const c = field.constraints;
    return this.#typeHasValidDefault(field.type, c, visiting);
  }

  #typeHasValidDefault(
    type: WireType,
    constraints: WireConstraints | undefined,
    visiting = new Set<string>(),
  ): boolean {
    switch (type.kind) {
      case "nullable":
        return true; // None serializes as null, which is always valid for nullable.
      case "array":
        return (constraints?.minItems ?? 0) === 0;
      case "record":
        return true;
      case "boolean":
        return true;
      case "ref": {
        const { type: decl } = this.#get(type.name);
        if (decl.kind === "alias") {
          return this.#typeHasValidDefault(
            decl.type,
            mergeConstraints(constraints, decl.constraints),
            visiting,
          );
        }
        if (decl.kind === "model") {
          return this.#modelCanDefault(decl.name, visiting);
        }
        return false;
      }
      // Never fabricate empty strings, PayloadTimestamp, Json, enums, unions, or numbers.
      default:
        return false;
    }
  }

  #modelCanDefault(name: string, visiting = new Set<string>()): boolean {
    const cached = this.#canDefaultMemo.get(name);
    if (cached !== undefined) return cached;
    if (visiting.has(name)) return false;
    visiting.add(name);
    const { type } = this.#get(name);
    const result =
      type.kind === "model" &&
      type.fields
        .filter((f) => !isElidedLiteral(f))
        .every((f) => this.#fieldHasValidDefault(f, visiting));
    visiting.delete(name);
    this.#canDefaultMemo.set(name, result);
    return result;
  }

  #rustType(type: WireType): string {
    switch (type.kind) {
      case "boolean":
        return "bool";
      case "string":
        return "String";
      case "timestamp":
        return "PayloadTimestamp";
      case "integer":
        return type.unsigned ? "u64" : "i64";
      case "float":
        return "f64";
      case "json":
        return "Json";
      case "null":
        return "()";
      case "ref":
        return this.#get(type.name).name;
      case "array":
        return `Vec<${this.#rustType(type.value)}>`;
      case "record":
        return `BTreeMap<String, ${this.#rustType(type.value)}>`;
      case "nullable":
        return `Option<${this.#rustType(type.value)}>`;
      case "literal":
        if (typeof type.value === "boolean") return "bool";
        return "String";
      default:
        return fail("unsupported wire type");
    }
  }

  #constDeclarationForElided(field: Field): string {
    if (field.type.kind !== "literal") fail("expected literal field");
    if (field.wireName === "spec") {
      return "    pub const SPEC_VERSION: &'static str = SPEC_VERSION;";
    }
    const name = constName(field.wireName);
    if (field.type.enumRef) {
      const enumRust = this.#get(field.type.enumRef.enumName).name;
      const memberRust = typeName(field.type.enumRef.memberName);
      return `    pub const ${name}: ${enumRust} = ${enumRust}::${memberRust};`;
    }
    if (typeof field.type.value === "boolean") {
      return `    pub const ${name}: bool = ${field.type.value};`;
    }
    return `    pub const ${name}: &'static str = ${rustString(field.type.value)};`;
  }

  #enumDecl(declaration: EnumDecl, name: string): Children {
    const names = new Set<string>(declaration.open ? ["Other"] : []);
    const values = new Set<string>();
    // Preserve TypeSpec declaration order (§3 lifecycle order, §7.2 table order, §7.7.6 pipeline order).
    const members = declaration.members.map((member) => ({
      ...member,
      id: claim(names, typeName(member.name), "colliding Rust enum member"),
      text: rustString(claim(values, member.value, "duplicate enum wire value")),
    }));
    if (members.length === 0) fail("empty enum");

    const variants = members.map((member) => <EnumVariant name={member.id} doc={doc(member.doc)} />);
    if (declaration.open) {
      variants.push(<EnumVariant name="Other" tuple={["String"]} doc="An unrecognized wire value." />);
    }
    const traits = declaration.open
      ? ["Clone", "Debug", "Eq", "Hash", "PartialEq"]
      : ["Clone", "Copy", "Debug", "Eq", "Hash", "PartialEq"];
    const definition = (
      <EnumDeclaration name={name} doc={doc(declaration.doc)} pub derives={traits}>
        {commaLines(variants)}
      </EnumDeclaration>
    );

    const implBlocks: string[] = [];
    if (!declaration.open) {
      const allItems = members.map((m) => `Self::${m.id}`);
      const allLine = list("    pub const ALL: &'static [Self] = &[", allItems, "];");
      implBlocks.push(
        [
          `impl ${name} {`,
          allLine,
          "",
          "    pub const fn as_str(&self) -> &'static str {",
          "        match self {",
          ...members.map((m) => `            Self::${m.id} => ${m.text},`),
          "        }",
          "    }",
          "",
          "    pub fn from_wire(value: &str) -> Option<Self> {",
          "        match value {",
          ...members.map((m) => `            ${m.text} => Some(Self::${m.id}),`),
          "            _ => None,",
          "        }",
          "    }",
          "}",
        ].join("\n"),
      );
      implBlocks.push(
        [
          `impl TryFrom<&str> for ${name} {`,
          "    type Error = WireError;",
          "",
          "    fn try_from(value: &str) -> Result<Self, Self::Error> {",
          '        Self::from_wire(value).ok_or(WireError("unknown contract enum value"))',
          "    }",
          "}",
        ].join("\n"),
      );
    } else {
      const openMethods: string[] = [
        `impl ${name} {`,
        "    pub fn as_str(&self) -> &str {",
        "        match self {",
        ...members.map((m) => `            Self::${m.id} => ${m.text},`),
        "            Self::Other(value) => value.as_str(),",
        "        }",
        "    }",
        "",
        "    pub fn from_wire(value: &str) -> Self {",
        "        match value {",
        ...members.map((m) => `            ${m.text} => Self::${m.id},`),
        "            _ => Self::Other(value.to_owned()),",
        "        }",
        "    }",
        "",
        "    pub fn is_known(&self) -> bool {",
        "        !matches!(self, Self::Other(_))",
        "    }",
      ];
      if (declaration.baseEnumName) {
        const baseRust = this.#get(declaration.baseEnumName).name;
        openMethods.push(
          "",
          `    pub fn as_known(&self) -> Option<${baseRust}> {`,
          "        match self {",
          ...members.map((m) => `            Self::${m.id} => Some(${baseRust}::${m.id}),`),
          "            Self::Other(_) => None,",
          "        }",
          "    }",
        );
      }
      openMethods.push("}");
      implBlocks.push(openMethods.join("\n"));

      if (declaration.baseEnumName) {
        const baseRust = this.#get(declaration.baseEnumName).name;
        implBlocks.push(
          [
            `impl From<${baseRust}> for ${name} {`,
            `    fn from(value: ${baseRust}) -> Self {`,
            "        match value {",
            ...members.map((m) => `            ${baseRust}::${m.id} => Self::${m.id},`),
            "        }",
            "    }",
            "}",
          ].join("\n"),
        );
      }

      implBlocks.push(
        [
          `impl From<&str> for ${name} {`,
          "    fn from(value: &str) -> Self {",
          "        Self::from_wire(value)",
          "    }",
          "}",
        ].join("\n"),
      );
      implBlocks.push(
        [
          `impl From<String> for ${name} {`,
          "    fn from(value: String) -> Self {",
          "        match value.as_str() {",
          ...members.map((m) => `            ${m.text} => Self::${m.id},`),
          "            _ => Self::Other(value),",
          "        }",
          "    }",
          "}",
        ].join("\n"),
      );
    }

    implBlocks.push(
      [
        `impl fmt::Display for ${name} {`,
        "    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {",
        "        formatter.write_str(self.as_str())",
        "    }",
        "}",
      ].join("\n"),
    );

    implBlocks.push(
      [
        `impl Wire for ${name} {`,
        "    fn decode(raw: &RawValue) -> WireResult<Self> {",
        ...(declaration.open
          ? ["        Ok(Self::from(String::decode(raw)?))"]
          : [
              '        Self::from_wire(&String::decode(raw)?).ok_or(WireError("unknown contract enum value"))',
            ]),
        "    }",
        "",
        "    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {",
        "        serializer.serialize_str(self.as_str())",
        "    }",
        "}",
      ].join("\n"),
    );
    implBlocks.push(`json_serde!(${name});`);
    return sections(definition, ...implBlocks);
  }

  #aliasIsNewtype(declaration: AliasDecl): boolean {
    const t = declaration.type;
    if (t.kind === "record" || t.kind === "integer" || t.kind === "float" || t.kind === "array") {
      return true;
    }
    if (t.kind === "string") {
      const c = declaration.constraints;
      return Boolean(
        c &&
          (c.pattern !== undefined ||
            c.minLength !== undefined ||
            c.maxLength !== undefined ||
            c.dateTime),
      );
    }
    if (t.kind === "nullable") {
      if (declaration.constraints && Object.keys(declaration.constraints).length > 0) {
        return true;
      }
      if (t.value.kind === "json" || t.value.kind === "timestamp") return false;
      if (t.value.kind === "ref") {
        const inner = this.#get(t.value.name).type;
        return inner.kind === "alias" ? !this.#aliasIsNewtype(inner) : false;
      }
      return true;
    }
    return false;
  }

  #formatRustFloat(n: number): string {
    const text = String(n);
    return text.includes(".") || text.includes("e") || text.includes("E") ? text : `${text}.0`;
  }

  #numericBoundCheck(
    kind: "u64" | "i64" | "f64",
    constraints: WireConstraints | undefined,
    valueExpr: string,
  ): { cond: string; errMsg: string } | null {
    if (!constraints) return null;
    const isFloat = kind === "f64";
    const rawMin = constraints.minValue;
    const min = kind === "u64" ? (rawMin !== undefined && rawMin > 0 ? rawMin : undefined) : rawMin;
    const max = constraints.maxValue;
    if (min === undefined && max === undefined) return null;
    const fmtVal = (n: number): string => (isFloat ? this.#formatRustFloat(n) : String(n));
    if (min !== undefined && max !== undefined) {
      return {
        cond: `!(${fmtVal(min)}..=${fmtVal(max)}).contains(&${valueExpr})`,
        errMsg: isFloat ? "contract number out of range" : "contract integer out of range",
      };
    }
    if (min !== undefined) {
      return {
        cond: `${valueExpr} < ${fmtVal(min)}`,
        errMsg: isFloat ? "contract number below minimum" : "contract integer below minimum",
      };
    }
    return {
      cond: `${valueExpr} > ${fmtVal(max!)}`,
      errMsg: isFloat ? "contract number above maximum" : "contract integer above maximum",
    };
  }

  #fieldNumericCheck(
    field: Field,
    targetExpr: string,
    errWrap: (msg: string) => string,
    indent: string,
  ): string[] {
    if (isElidedLiteral(field) || !field.constraints) return [];
    let inner = field.type;
    let isNullable = false;
    if (inner.kind === "nullable") {
      isNullable = true;
      inner = inner.value;
    }
    let scalarKind: "u64" | "i64" | "f64" | null = null;
    if (inner.kind === "integer") {
      scalarKind = inner.unsigned ? "u64" : "i64";
    } else if (inner.kind === "float") {
      scalarKind = "f64";
    } else {
      return [];
    }
    const boundVar = field.optional || isNullable ? "value" : targetExpr;
    const check = this.#numericBoundCheck(scalarKind, field.constraints, boundVar);
    if (!check) return [];

    const errStmt = `return Err(${errWrap(check.errMsg)});`;
    const errLines =
      `${indent}        ${errStmt}`.length <= 100
        ? [`${indent}        ${errStmt}`]
        : [
            `${indent}        return Err(`,
            `${indent}            ${errWrap(check.errMsg)},`,
            `${indent}        );`,
          ];
    if (field.optional && isNullable) {
      return [
        `${indent}if let Some(Some(value)) = ${targetExpr} {`,
        `${indent}    if ${check.cond} {`,
        ...errLines,
        `${indent}    }`,
        `${indent}}`,
      ];
    }
    if (field.optional || isNullable) {
      return [
        `${indent}if let Some(value) = ${targetExpr} {`,
        `${indent}    if ${check.cond} {`,
        ...errLines,
        `${indent}    }`,
        `${indent}}`,
      ];
    }
    const reqErrLines =
      `${indent}    ${errStmt}`.length <= 100
        ? [`${indent}    ${errStmt}`]
        : [
            `${indent}    return Err(`,
            `${indent}        ${errWrap(check.errMsg)},`,
            `${indent}    );`,
          ];
    return [`${indent}if ${check.cond} {`, ...reqErrLines, `${indent}}`];
  }

  #aliasDecl(declaration: AliasDecl, name: string): string {
    const docLines = docCommentBlock(declaration.doc);
    if (!this.#aliasIsNewtype(declaration)) {
      const base = this.#rustType(declaration.type);
      return [...docLines, `pub type ${name} = ${base};`].join("\n");
    }

    const t = declaration.type;
    if (t.kind === "record") {
      const valTy = this.#rustType(t.value);
      const mapTy = `BTreeMap<String, ${valTy}>`;
      const derives = this.#declHasFloat(declaration.name)
        ? "Clone, Debug, Default, PartialEq"
        : "Clone, Debug, Default, Eq, PartialEq";
      const hasKeyPattern = declaration.keyPattern !== undefined;
      const keyErr = '"property name does not match required pattern"';

      const blocks: string[] = [
        [...docLines, `#[derive(${derives})]`, `pub struct ${name}(${mapTy});`].join("\n"),
      ];

      const inherent: string[] = [
        `impl ${name} {`,
        "    pub fn new() -> Self {",
        "        Self(BTreeMap::new())",
        "    }",
        "",
        `    pub fn as_map(&self) -> &${mapTy} {`,
        "        &self.0",
        "    }",
      ];
      if (!hasKeyPattern) {
        inherent.push(
          "",
          `    pub fn as_map_mut(&mut self) -> &mut ${mapTy} {`,
          "        &mut self.0",
          "    }",
        );
      }
      inherent.push(
        "",
        `    pub fn into_inner(self) -> ${mapTy} {`,
        "        self.0",
        "    }",
      );
      const patFn = hasKeyPattern ? this.#patternFn(declaration.keyPattern!, true) : undefined;
      if (hasKeyPattern && patFn) {
        const insertSig = `    pub fn insert(&mut self, key: impl Into<String>, value: ${valTy}) -> Result<Option<${valTy}>, WireError> {`;
        const insertHeader = insertSig.length <= 100
          ? [insertSig]
          : [
              "    pub fn insert(",
              "        &mut self,",
              "        key: impl Into<String>,",
              `        value: ${valTy},`,
              `    ) -> Result<Option<${valTy}>, WireError> {`,
            ];
        inherent.push(
          "",
          "    pub fn is_valid_key(key: &str) -> bool {",
          `        super::validate::${patFn}(key)`,
          "    }",
          "",
          ...insertHeader,
          "        let key = key.into();",
          "        if !Self::is_valid_key(&key) {",
          `            return Err(WireError(${keyErr}));`,
          "        }",
          "        Ok(self.0.insert(key, value))",
          "    }",
          "",
          `    pub fn remove(&mut self, key: &str) -> Option<${valTy}> {`,
          "        self.0.remove(key)",
          "    }",
          "",
          "    pub fn clear(&mut self) {",
          "        self.0.clear();",
          "    }",
        );
      }
      inherent.push("}");
      blocks.push(inherent.join("\n"));

      blocks.push(
        [
          `impl Deref for ${name} {`,
          `    type Target = ${mapTy};`,
          "",
          "    fn deref(&self) -> &Self::Target {",
          "        &self.0",
          "    }",
          "}",
        ].join("\n"),
      );

      if (!hasKeyPattern) {
        blocks.push(
          [
            `impl DerefMut for ${name} {`,
            "    fn deref_mut(&mut self) -> &mut Self::Target {",
            "        &mut self.0",
            "    }",
            "}",
          ].join("\n"),
        );
        blocks.push(
          [
            `impl From<${mapTy}> for ${name} {`,
            `    fn from(value: ${mapTy}) -> Self {`,
            "        Self(value)",
            "    }",
            "}",
          ].join("\n"),
        );
        blocks.push(
          [
            `impl FromIterator<(String, ${valTy})> for ${name} {`,
            `    fn from_iter<I: IntoIterator<Item = (String, ${valTy})>>(iter: I) -> Self {`,
            "        Self(BTreeMap::from_iter(iter))",
            "    }",
            "}",
          ].join("\n"),
        );
      } else {
        blocks.push(
          [
            `impl TryFrom<${mapTy}> for ${name} {`,
            "    type Error = WireError;",
            "",
            `    fn try_from(value: ${mapTy}) -> Result<Self, Self::Error> {`,
            "        if value.keys().any(|key| !Self::is_valid_key(key)) {",
            `            return Err(WireError(${keyErr}));`,
            "        }",
            "        Ok(Self(value))",
            "    }",
            "}",
          ].join("\n"),
        );
      }

      blocks.push(
        [
          `impl From<${name}> for ${mapTy} {`,
          `    fn from(value: ${name}) -> Self {`,
          "        value.0",
          "    }",
          "}",
        ].join("\n"),
      );
      blocks.push(
        [
          `impl IntoIterator for ${name} {`,
          `    type Item = (String, ${valTy});`,
          `    type IntoIter = std::collections::btree_map::IntoIter<String, ${valTy}>;`,
          "",
          "    fn into_iter(self) -> Self::IntoIter {",
          "        self.0.into_iter()",
          "    }",
          "}",
        ].join("\n"),
      );
      blocks.push(
        [
          `impl<'a> IntoIterator for &'a ${name} {`,
          `    type Item = (&'a String, &'a ${valTy});`,
          `    type IntoIter = std::collections::btree_map::Iter<'a, String, ${valTy}>;`,
          "",
          "    fn into_iter(self) -> Self::IntoIter {",
          "        self.0.iter()",
          "    }",
          "}",
        ].join("\n"),
      );
      if (!hasKeyPattern) {
        blocks.push(
          [
            `impl<'a> IntoIterator for &'a mut ${name} {`,
            `    type Item = (&'a String, &'a mut ${valTy});`,
            `    type IntoIter = std::collections::btree_map::IterMut<'a, String, ${valTy}>;`,
            "",
            "    fn into_iter(self) -> Self::IntoIter {",
            "        self.0.iter_mut()",
            "    }",
            "}",
          ].join("\n"),
        );
      }

      const decodeBody = hasKeyPattern
        ? [
            `        let map: ${mapTy} = Object::parse(raw)?.additional()?;`,
            "        if map.keys().any(|key| !Self::is_valid_key(key)) {",
            `            return Err(WireError(${keyErr}));`,
            "        }",
            "        Ok(Self(map))",
          ]
        : ["        Object::parse(raw)?.additional().map(Self)"];
      const encodeBody = hasKeyPattern
        ? [
            "        if self.0.keys().any(|key| !Self::is_valid_key(key)) {",
            "            return Err(S::Error::custom(",
            `                ${keyErr},`,
            "            ));",
            "        }",
            "        self.0.encode(serializer, budget)",
          ]
        : ["        self.0.encode(serializer, budget)"];

      blocks.push(
        [
          `impl Wire for ${name} {`,
          "    fn decode(raw: &RawValue) -> WireResult<Self> {",
          ...decodeBody,
          "    }",
          "",
          "    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {",
          ...encodeBody,
          "    }",
          "}",
        ].join("\n"),
      );
      blocks.push(`json_serde!(${name});`);
      return blocks.join("\n\n");
    }

    if (t.kind === "integer" || t.kind === "float") {
      const prim: "u64" | "i64" | "f64" =
        t.kind === "integer" ? (t.unsigned ? "u64" : "i64") : "f64";
      const isFloat = prim === "f64";
      const c = declaration.constraints;
      const checkNew = this.#numericBoundCheck(prim, c, "value");
      const checkEncode = this.#numericBoundCheck(prim, c, "self.0");
      const canDefault = !isFloat &&
        (c?.minValue === undefined || c.minValue <= 0) &&
        (c?.maxValue === undefined || c.maxValue >= 0);
      const derives = isFloat
        ? ["Clone", "Copy", "Debug", "PartialEq", "PartialOrd"]
        : [
            "Clone",
            "Copy",
            ...(canDefault ? ["Default"] : []),
            "Debug",
            "Eq",
            "Hash",
            "Ord",
            "PartialEq",
            "PartialOrd",
          ];
      derives.sort();

      const constLines: string[] = [];
      if (c?.minValue !== undefined) {
        const val = isFloat ? this.#formatRustFloat(c.minValue) : String(c.minValue);
        constLines.push(`    pub const MIN: ${prim} = ${val};`);
      }
      if (c?.maxValue !== undefined) {
        const val = isFloat ? this.#formatRustFloat(c.maxValue) : String(c.maxValue);
        constLines.push(`    pub const MAX: ${prim} = ${val};`);
      }

      const newChecks: string[] = [];
      if (isFloat) {
        newChecks.push(
          "        if !value.is_finite() {",
          '            return Err(WireError("nonfinite contract float"));',
          "        }",
        );
      }
      if (checkNew) {
        newChecks.push(
          `        if ${checkNew.cond} {`,
          `            return Err(WireError(${rustString(checkNew.errMsg)}));`,
          "        }",
        );
      }

      const encodeChecks: string[] = [];
      if (checkEncode) {
        encodeChecks.push(
          `        if ${checkEncode.cond} {`,
          `            return Err(S::Error::custom(${rustString(checkEncode.errMsg)}));`,
          "        }",
        );
      }

      const blocks: string[] = [
        [...docLines, `#[derive(${derives.join(", ")})]`, `pub struct ${name}(${prim});`].join("\n"),
        [
          `impl ${name} {`,
          ...constLines,
          ...(constLines.length > 0 ? [""] : []),
          `    pub fn new(value: ${prim}) -> Result<Self, WireError> {`,
          ...newChecks,
          "        Ok(Self(value))",
          "    }",
          "",
          `    pub const fn get(self) -> ${prim} {`,
          "        self.0",
          "    }",
          "",
          `    pub const fn into_inner(self) -> ${prim} {`,
          "        self.0",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl fmt::Display for ${name} {`,
          "    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {",
          '        write!(formatter, "{}", self.0)',
          "    }",
          "}",
        ].join("\n"),
        [
          `impl TryFrom<${prim}> for ${name} {`,
          "    type Error = WireError;",
          "",
          `    fn try_from(value: ${prim}) -> Result<Self, Self::Error> {`,
          "        Self::new(value)",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl From<${name}> for ${prim} {`,
          `    fn from(value: ${name}) -> Self {`,
          "        value.0",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl PartialEq<${prim}> for ${name} {`,
          `    fn eq(&self, other: &${prim}) -> bool {`,
          "        self.0 == *other",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl Wire for ${name} {`,
          "    fn decode(raw: &RawValue) -> WireResult<Self> {",
          `        Self::new(${prim}::decode(raw)?)`,
          "    }",
          "",
          "    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {",
          ...encodeChecks,
          "        self.0.encode(serializer, budget)",
          "    }",
          "}",
        ].join("\n"),
        `json_serde!(${name});`,
      ];
      return blocks.join("\n\n");
    }

    if (t.kind === "string") {
      const c = declaration.constraints;
      const patFn = c?.pattern !== undefined ? this.#patternFn(c.pattern, true) : undefined;
      const checkLines = (varExpr: string, errFn: (msg: string) => string[]): string[] => {
        const out: string[] = [];
        if (c?.dateTime) {
          out.push(
            `        if !is_valid_rfc3339_datetime(${varExpr}) {`,
            ...errFn("expected an RFC 3339 date-time string"),
            "        }",
          );
        }
        if (c?.minLength !== undefined || c?.maxLength !== undefined) {
          out.push(`        let char_len = ${varExpr}.chars().count();`);
          if (c.minLength !== undefined) {
            out.push(
              `        if char_len < ${c.minLength} {`,
              ...errFn("contract string shorter than minimum length"),
              "        }",
            );
          }
          if (c.maxLength !== undefined) {
            out.push(
              `        if char_len > ${c.maxLength} {`,
              ...errFn("contract string longer than maximum length"),
              "        }",
            );
          }
        }
        if (patFn) {
          out.push(
            `        if !super::validate::${patFn}(${varExpr}) {`,
            ...errFn("contract string does not match required pattern"),
            "        }",
          );
        }
        return out;
      };

      const wireErrLines = (msg: string): string[] => {
        const inline = `            return Err(WireError(${rustString(msg)}));`;
        return inline.length <= 100
          ? [inline]
          : ["            return Err(WireError(", `                ${rustString(msg)},`, "            ));"];
      };
      const serErrLines = (msg: string): string[] => {
        const inline = `            return Err(S::Error::custom(${rustString(msg)}));`;
        return inline.length <= 80
          ? [inline]
          : [
              "            return Err(S::Error::custom(",
              `                ${rustString(msg)},`,
              "            ));",
            ];
      };

      const blocks: string[] = [
        [
          ...docLines,
          "#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]",
          `pub struct ${name}(String);`,
        ].join("\n"),
        [
          `impl ${name} {`,
          "    pub fn new(value: impl Into<String>) -> Result<Self, WireError> {",
          "        let text = value.into();",
          ...checkLines("&text", wireErrLines),
          "        Ok(Self(text))",
          "    }",
          "",
          "    pub fn as_str(&self) -> &str {",
          "        self.0.as_str()",
          "    }",
          "",
          "    pub fn into_inner(self) -> String {",
          "        self.0",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl Deref for ${name} {`,
          "    type Target = str;",
          "",
          "    fn deref(&self) -> &Self::Target {",
          "        self.as_str()",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl AsRef<str> for ${name} {`,
          "    fn as_ref(&self) -> &str {",
          "        self.as_str()",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl fmt::Display for ${name} {`,
          "    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {",
          "        formatter.write_str(self.as_str())",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl FromStr for ${name} {`,
          "    type Err = WireError;",
          "",
          "    fn from_str(value: &str) -> Result<Self, Self::Err> {",
          "        Self::new(value)",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl TryFrom<String> for ${name} {`,
          "    type Error = WireError;",
          "",
          "    fn try_from(value: String) -> Result<Self, Self::Error> {",
          "        Self::new(value)",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl TryFrom<&str> for ${name} {`,
          "    type Error = WireError;",
          "",
          "    fn try_from(value: &str) -> Result<Self, Self::Error> {",
          "        Self::new(value)",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl From<${name}> for String {`,
          `    fn from(value: ${name}) -> Self {`,
          "        value.0",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl PartialEq<str> for ${name} {`,
          "    fn eq(&self, other: &str) -> bool {",
          "        self.as_str() == other",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl PartialEq<&str> for ${name} {`,
          "    fn eq(&self, other: &&str) -> bool {",
          "        self.as_str() == *other",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl PartialEq<String> for ${name} {`,
          "    fn eq(&self, other: &String) -> bool {",
          "        self.as_str() == other.as_str()",
          "    }",
          "}",
        ].join("\n"),
        [
          `impl Wire for ${name} {`,
          "    fn decode(raw: &RawValue) -> WireResult<Self> {",
          "        Self::new(String::decode(raw)?)",
          "    }",
          "",
          "    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {",
          ...checkLines("self.as_str()", serErrLines),
          "        serializer.serialize_str(self.as_str())",
          "    }",
          "}",
        ].join("\n"),
        `json_serde!(${name});`,
      ];
      return blocks.join("\n\n");
    }

    // Fallback generic Wire newtype (e.g. array or nullable wrapping non-strict type).
    const base = this.#rustType(t);
    const derives = this.#declHasFloat(declaration.name)
      ? "Clone, Debug, PartialEq"
      : "Clone, Debug, Eq, PartialEq";
    return [
      [...docLines, `#[derive(${derives})]`, `pub struct ${name}(pub ${base});`].join("\n"),
      [
        `impl Wire for ${name} {`,
        "    fn decode(raw: &RawValue) -> WireResult<Self> {",
        `        <${base} as Wire>::decode(raw).map(Self)`,
        "    }",
        "",
        "    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {",
        "        self.0.encode(serializer, budget)",
        "    }",
        "}",
      ].join("\n"),
      `json_serde!(${name});`,
    ].join("\n\n");
  }

  #modelDecl(model: ModelDecl, name: string): Children {
    const locals = new Set<string>(model.additional === null ? [] : ["additional"]);
    const keys = new Set<string>();
    const elidedFields: Field[] = [];
    const structFields: {
      id: string;
      key: string;
      type: string;
      field: Field;
    }[] = [];

    for (const field of model.fields) {
      claim(keys, field.wireName, "duplicate model wire key");
      if (isElidedLiteral(field)) {
        elidedFields.push(field);
      } else {
        const id = claim(locals, fieldName(field.wireName), "colliding Rust field identifier");
        const key = rustString(field.wireName);
        const rustTy = this.#rustType(field.type);
        structFields.push({ id, key, type: rustTy, field });
      }
    }

    const prohibited = ordered(model.prohibitedKeys, (key) => key).map((key) =>
      rustString(claim(keys, key, "duplicate or declared prohibited model wire key")),
    );
    const additional = model.additional === null ? null : this.#rustType(model.additional);

    const derives: string[] = ["Clone", "Debug"];
    if (this.#modelCanDefault(model.name)) derives.push("Default");
    if (!this.#declHasFloat(model.name)) derives.push("Eq");
    derives.push("PartialEq");

    const members = structFields.map(({ id, type, field }) => (
      <RustField
        name={id}
        type={field.optional ? `Option<${type}>` : type}
        pub
        doc={doc(field.doc)}
      />
    ));
    if (additional !== null) {
      members.push(
        <RustField
          name="additional"
          type={`BTreeMap<String, ${additional}>`}
          pub
          doc={
            prohibited.length === 0
              ? "Additional wire members, excluding the model's declared keys."
              : "Additional wire members, excluding the model's declared and prohibited keys."
          }
        />,
      );
    }

    const documentation = doc(model.doc);
    const declaration = members.length > 0
      ? (
        <StructDeclaration name={name} doc={documentation} kind="struct" pub derives={derives}>
          {commaLines(members)}
        </StructDeclaration>
      )
      : (
        <RustDeclaration
          name={name}
          nameKind="struct"
          pub
          doc={documentation ? <DocComment>{documentation}</DocComment> : undefined}
          attributes={[<DeriveAttribute traits={derives} />]}
        >
          {"struct "}<Name />{" {}"}
        </RustDeclaration>
      );

    const implLines: string[] = [`impl ${name} {`];
    for (const elided of elidedFields) {
      implLines.push(this.#constDeclarationForElided(elided));
    }
    if (elidedFields.length > 0) implLines.push("");

    const needsMut = elidedFields.length > 0 || structFields.length > 0;
    implLines.push(`    pub(super) fn from_object(${needsMut ? "mut " : ""}object: Object) -> WireResult<Self> {`);
    if (prohibited.length !== 0) {
      implLines.push(list("        object.check_additional(Some(&[", prohibited, "]))?;"));
    }
    for (const elided of elidedFields) {
      if (elided.type.kind !== "literal") fail("expected literal");
      const key = rustString(elided.wireName);
      if (typeof elided.type.value === "boolean") {
        implLines.push(`        object.required_literal_bool(${key}, ${elided.type.value})?;`);
      } else if (elided.wireName === "spec") {
        implLines.push(`        object.required_literal_str(${key}, SPEC_VERSION)?;`);
      } else {
        implLines.push(`        object.required_literal_str(${key}, ${rustString(elided.type.value)})?;`);
      }
    }

    const decodeRangeChecks = structFields.flatMap(({ id, field }) =>
      this.#fieldNumericCheck(field, `value.${id}`, (msg) => `WireError(${rustString(msg)})`, "        "),
    );
    const encodeRangeChecks = structFields.flatMap(({ id, field }) =>
      this.#fieldNumericCheck(field, `self.${id}`, (msg) => `S::Error::custom(${rustString(msg)})`, "        "),
    );
    const bindValue = additional === null || decodeRangeChecks.length > 0;

    if (additional === null && structFields.length === 0) {
      implLines.push("        object.check_additional(None)?;", "        Ok(Self {})");
    } else {
      implLines.push(bindValue ? "        let value = Self {" : "        Ok(Self {");
      for (const { id, key, field } of structFields) {
        let expr: string;
        if (field.optional && field.type.kind === "literal") {
          if (typeof field.type.value === "boolean") {
            expr = `object.optional_literal_bool(${key}, ${field.type.value})?`;
          } else {
            expr = `object.optional_literal_str(${key}, ${rustString(field.type.value)})?`;
          }
        } else {
          const method = field.optional ? "optional" : "required";
          expr = `object.${method}(${key})?`;
        }
        const line = `            ${id}: ${expr},`;
        if (line.length <= 100) {
          implLines.push(line);
        } else {
          implLines.push(`            ${id}: ${expr.replace("object.", "object\n                .")},`);
        }
      }
      if (additional !== null) {
        implLines.push("            additional: object.additional()?,");
      }
      if (bindValue) {
        implLines.push("        };");
        if (additional === null) {
          implLines.push("        object.check_additional(None)?;");
        }
        implLines.push(...decodeRangeChecks, "        Ok(value)");
      } else {
        implLines.push("        })");
      }
    }
    implLines.push("    }", "}");

    const wireLines: string[] = [
      `impl Wire for ${name} {`,
      "    fn decode(raw: &RawValue) -> WireResult<Self> {",
      "        Self::from_object(Object::parse(raw)?)",
      "    }",
      "",
      "    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {",
    ];

    const reservedKeys = [
      ...model.fields.map((f) => rustString(f.wireName)),
      ...prohibited,
    ];
    if (additional !== null && reservedKeys.length !== 0) {
      const args = ["&self.additional", `&[${reservedKeys.join(", ")}]`];
      if (args.join(", ").length <= 60) {
        wireLines.push(`        reject_collisions(${args.join(", ")})?;`);
      } else {
        wireLines.push(
          "        reject_collisions(",
          "            &self.additional,",
          list("            &[", reservedKeys, "],"),
          "        )?;",
        );
      }
    }

    wireLines.push(...encodeRangeChecks);

    for (const { id, field } of structFields) {
      if (field.optional && field.type.kind === "literal") {
        const errMsg = rustString(`invalid fixed literal value for ${field.wireName}`);
        const errLines = [
          "            return Err(S::Error::custom(",
          `                ${errMsg},`,
          "            ));",
        ];
        if (typeof field.type.value === "boolean") {
          wireLines.push(
            `        if self.${id} == Some(${!field.type.value}) {`,
            ...errLines,
            "        }",
          );
        } else {
          wireLines.push(
            `        if self.${id}.as_deref().is_some_and(|v| v != ${rustString(field.type.value)}) {`,
            ...errLines,
            "        }",
          );
        }
      }
    }

    const hasEntries = model.fields.length !== 0 || additional !== null;
    const needsBudget = structFields.length !== 0 || additional !== null;
    wireLines.push(
      `        ${needsBudget ? "let budget = " : ""}enter_container::<S::Error>(budget)?;`,
      `        let ${hasEntries ? "mut " : ""}map = serializer.serialize_map(None)?;`,
    );

    const structFieldByWire = new Map(structFields.map((sf) => [sf.field.wireName, sf]));
    for (const field of model.fields) {
      const key = rustString(field.wireName);
      if (isElidedLiteral(field) && field.type.kind === "literal") {
        if (typeof field.type.value === "boolean") {
          wireLines.push(list("        map.serialize_entry(", [key, `&${field.type.value}`], ")?;"));
        } else if (field.wireName === "spec") {
          wireLines.push(list("        map.serialize_entry(", [key, "SPEC_VERSION"], ")?;"));
        } else {
          wireLines.push(list("        map.serialize_entry(", [key, rustString(field.type.value)], ")?;"));
        }
      } else {
        const sf = structFieldByWire.get(field.wireName)!;
        if (field.optional) {
          wireLines.push(
            `        if let Some(value) = &self.${sf.id} {`,
            list("            map.serialize_entry(", [key, "&Checked(value, budget)"], ")?;"),
            "        }",
          );
        } else {
          wireLines.push(
            list("        map.serialize_entry(", [key, `&Checked(&self.${sf.id}, budget)`], ")?;"),
          );
        }
      }
    }

    if (additional !== null) {
      wireLines.push(
        "        for (key, value) in &self.additional {",
        "            map.serialize_entry(key, &Checked(value, budget))?;",
        "        }",
      );
    }
    wireLines.push("        map.end()", "    }", "}");

    return sections(declaration, implLines.join("\n"), wireLines.join("\n"), `json_serde!(${name});`);
  }

  #unionDecl(union: UnionDecl, name: string): Children {
    const branchNames = new Set<string>();
    const variantNames = new Set<string>();
    // Preserve TypeSpec variant declaration order (§3 lifecycle order for AgentContext, Allow/Deny/Transform, etc.).
    const variants = union.variants.map((reference) => {
      if (reference.kind !== "ref") fail("tagged union variant must reference a model");
      const resolved = this.#get(reference.name);
      if (resolved.type.kind !== "model") fail("tagged union variant must reference a model");
      claim(branchNames, reference.name, "duplicate tagged union variant");
      const tagEntry = union.tag.values.find((item) => item.variant === reference.name);
      if (!tagEntry) fail("missing tagged union discriminator entry");
      const variantId = claim(variantNames, typeName(tagEntry.variantName), "colliding Rust union variant");
      return { variantId, modelRust: resolved.name, model: resolved.type, tag: tagEntry };
    });
    if (variants.length === 0) fail("empty tagged union");

    // Re-verify unambiguous discriminator against model fields.
    const tagCandidates = variants[0].model.fields.filter((candidate) => {
      if (candidate.type.kind !== "literal") return false;
      const values = new Set<WireLiteral>();
      let optional = false;
      for (const { model } of variants) {
        const field = model.fields.find((item) => item.wireName === candidate.wireName);
        if (field?.type.kind !== "literal" || values.has(field.type.value) || (optional && field.optional)) {
          return false;
        }
        values.add(field.type.value);
        optional ||= field.optional;
      }
      return true;
    });
    if (
      tagCandidates.length !== 1 ||
      tagCandidates[0].wireName !== union.tag.wireName ||
      union.tag.values.length !== variants.length
    ) {
      fail("ambiguous or invalid tagged union discriminator");
    }

    const key = rustString(union.tag.wireName);
    const branches = variants.map(({ variantId, modelRust, model, tag }) => {
      const field = model.fields.find((item) => item.wireName === union.tag.wireName);
      if (field?.type.kind !== "literal" || tag.value !== field.type.value || tag.optional !== field.optional) {
        fail("tagged union discriminator does not match model");
      }
      const pattern = typeof tag.value === "boolean"
        ? `Tag::Boolean(${tag.value})`
        : `Tag::Text(value) if value == ${rustString(tag.value)}`;
      const patterns = tag.optional ? ["Tag::Missing", pattern] : [pattern];
      return { variantId, modelRust, patterns };
    });

    const derives = this.#declHasFloat(union.name)
      ? ["Clone", "Debug", "PartialEq"]
      : ["Clone", "Debug", "Eq", "PartialEq"];

    const definition = (
      <EnumDeclaration name={name} doc={doc(union.doc)} pub derives={derives}>
        {commaLines(
          branches.map(({ variantId, modelRust }) => (
            <EnumVariant name={variantId} tuple={[`Box<${modelRust}>`]} />
          )),
        )}
      </EnumDeclaration>
    );

    const implBlocks = [
      ...branches.map(({ variantId, modelRust }) =>
        [
          `impl From<${modelRust}> for ${name} {`,
          `    fn from(value: ${modelRust}) -> Self {`,
          `        Self::${variantId}(Box::new(value))`,
          "    }",
          "}",
        ].join("\n"),
      ),
      [
        `impl Wire for ${name} {`,
        "    fn decode(raw: &RawValue) -> WireResult<Self> {",
        "        let object = Object::parse(raw)?;",
        `        match object.tag(${key})? {`,
        ...branches.flatMap(({ modelRust, patterns }) =>
          patterns.flatMap((pattern) => {
            const target = `${modelRust}::from_object(object).map(Self::from)`;
            const inline = `            ${pattern} => ${target},`;
            return inline.length <= 100
              ? [inline]
              : [`            ${pattern} => {`, `                ${target}`, "            }"];
          }),
        ),
        '            _ => Err(WireError("unknown contract tag")),',
        "        }",
        "    }",
        "",
        "    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {",
        "        match self {",
        ...branches.map(({ variantId }) => `            Self::${variantId}(value) => value.encode(serializer, budget),`),
        "        }",
        "    }",
        "}",
      ].join("\n"),
      `json_serde!(${name});`,
    ];

    return sections(definition, ...implBlocks);
  }

  #renderModFile(): Children {
    const rootNames = new Set<string>();
    const roots = ordered(this.#graph.roots, (root) => root).map((root) => {
      this.#get(root);
      return rustString(claim(rootNames, root, "duplicate schema root"));
    });
    const modules = [
      "mod enums;",
      "mod hooks;",
      "mod models;",
      "mod points;",
      "mod responses;",
      "mod validate;",
    ].join("\n");
    const reexports = [
      "pub use enums::*;",
      "pub use hooks::*;",
      "pub use models::*;",
      "pub use points::*;",
      "pub use validate::*;",
    ].join("\n");
    const specConst = [
      "/// The wire specification version string for these generated contracts.",
      `pub const SPEC_VERSION: &str = ${rustString(this.#graph.specVersion)};`,
    ].join("\n");
    const schemaRoots = [
      "/// TypeSpec public JSON Schema roots covered by this module.",
      list("pub const SCHEMA_ROOTS: &[&str] = &[", roots, "];"),
    ].join("\n");
    return sections(this.#fileHeader(), modules, reexports, specConst, schemaRoots);
  }

  #renderEnumsFile(): Children {
    const enums = ordered(
      this.#graph.declarations.filter((d): d is EnumDecl => d.kind === "enum"),
      (d) => d.name,
    );
    const imports = [
      "use super::super::wire::{json_serde, Wire, WireError, WireResult};",
      "use serde::Serializer;",
      "use serde_json::value::RawValue;",
      "use std::fmt;",
    ].join("\n");
    return sections(
      this.#fileHeader(),
      imports,
      ...enums.map((decl) => this.#enumDecl(decl, this.#get(decl.name).name)),
    );
  }

  #renderModelsFile(): Children {
    const aliases = ordered(
      this.#graph.declarations.filter((d): d is AliasDecl => d.kind === "alias"),
      (d) => d.name,
    );
    const models = ordered(
      this.#graph.declarations.filter((d): d is ModelDecl => d.kind === "model"),
      (d) => d.name,
    );
    const unions = ordered(
      this.#graph.declarations.filter((d): d is UnionDecl => d.kind === "union"),
      (d) => d.name,
    );

    const newtypeAliases = aliases.filter((a) => this.#aliasIsNewtype(a));
    const hasRecordNewtype = newtypeAliases.some((a) => a.type.kind === "record");
    const hasMutableRecordNewtype = newtypeAliases.some(
      (a) => a.type.kind === "record" && a.keyPattern === undefined,
    );
    const hasKeyPatternAlias = newtypeAliases.some(
      (a) => a.type.kind === "record" && a.keyPattern !== undefined,
    );
    const hasNumericNewtype = newtypeAliases.some(
      (a) => a.type.kind === "integer" || a.type.kind === "float",
    );
    const hasNumericBoundAlias = newtypeAliases.some(
      (a) =>
        (a.type.kind === "integer" || a.type.kind === "float") &&
        this.#numericBoundCheck(
          a.type.kind === "integer" ? (a.type.unsigned ? "u64" : "i64") : "f64",
          a.constraints,
          "v",
        ) !== null,
    );
    const hasStringNewtype = newtypeAliases.some((a) => a.type.kind === "string");
    const hasStringDateTimeAlias = newtypeAliases.some(
      (a) => a.type.kind === "string" && Boolean(a.constraints?.dateTime),
    );
    const hasModelRangeCheck = models.some((m) =>
      m.fields.some((f) => this.#fieldNumericCheck(f, "v", (msg) => msg, "").length > 0),
    );

    const hasEnumRef = models.some((m) => m.fields.some((f) => f.type.kind === "literal" && f.type.enumRef))
      || models.some((m) => m.fields.some((f) => this.#usesEnum(f.type)));
    const hasSpecConst = models.some((m) => m.fields.some((f) => isElidedLiteral(f) && f.wireName === "spec"));
    const hasTimestamp = models.some((m) => m.fields.some((f) => this.#usesKind(f.type, "timestamp")));
    const hasJson = models.some((m) => m.additional !== null || m.fields.some((f) => this.#usesKind(f.type, "json")))
      || aliases.some((a) => this.#usesKind(a.type, "json"));
    const hasBTreeMap = models.some((m) => m.additional !== null || m.fields.some((f) => this.#usesKind(f.type, "record")))
      || aliases.some((a) => this.#usesKind(a.type, "record"));
    const hasOptionalLiteral = models.some((m) => m.fields.some((f) => f.optional && f.type.kind === "literal"));
    const hasAdditionalReserved = models.some(
      (m) => m.additional !== null && (m.fields.length > 0 || m.prohibitedKeys.length > 0),
    );
    const hasUnion = unions.length > 0;
    const hasChecked = models.some((m) =>
      m.additional !== null || m.fields.some((f) => !isElidedLiteral(f)),
    );
    const hasModelOrUnion = models.length > 0 || unions.length > 0;
    const usesObject = hasModelOrUnion || hasRecordNewtype;
    const usesEnterContainer = models.length > 0;
    const usesJsonSerde = hasModelOrUnion || newtypeAliases.length > 0;
    const usesWire = hasModelOrUnion || newtypeAliases.length > 0;
    const usesWireError =
      hasUnion ||
      hasKeyPatternAlias ||
      hasNumericNewtype ||
      hasStringNewtype ||
      hasModelRangeCheck;
    const usesSerError =
      hasOptionalLiteral ||
      hasKeyPatternAlias ||
      hasNumericBoundAlias ||
      hasStringNewtype ||
      hasModelRangeCheck;
    const usesSerializeMap = models.length > 0;

    const wireImports: string[] = [];
    if (hasChecked) wireImports.push("Checked");
    if (usesEnterContainer) wireImports.push("enter_container");
    if (hasStringDateTimeAlias) wireImports.push("is_valid_rfc3339_datetime");
    if (hasJson) wireImports.push("Json");
    if (usesJsonSerde) wireImports.push("json_serde");
    if (usesObject) wireImports.push("Object");
    if (hasTimestamp) wireImports.push("PayloadTimestamp");
    if (hasAdditionalReserved) wireImports.push("reject_collisions");
    if (hasUnion) wireImports.push("Tag");
    if (usesWire) {
      wireImports.push("Wire");
      wireImports.push("WireResult");
    }
    if (usesWireError) wireImports.push("WireError");
    wireImports.sort();

    const importLines: string[] = [];
    if (wireImports.length > 0) {
      importLines.push(rustUseList("use super::super::wire::", wireImports));
    }
    if (hasEnumRef) importLines.push("use super::enums::*;");
    if (hasSpecConst) importLines.push("use super::SPEC_VERSION;");
    const serImports: string[] = [];
    if (usesSerError) serImports.push("Error as _");
    if (usesSerializeMap) serImports.push("SerializeMap");
    if (serImports.length === 1) {
      importLines.push(`use serde::ser::${serImports[0]};`);
    } else if (serImports.length > 1) {
      importLines.push(`use serde::ser::{${serImports.join(", ")}};`);
    }
    if (usesWire) {
      importLines.push("use serde::Serializer;");
      importLines.push("use serde_json::value::RawValue;");
    }
    if (hasBTreeMap) importLines.push("use std::collections::BTreeMap;");
    if (hasNumericNewtype || hasStringNewtype) importLines.push("use std::fmt;");
    if (hasRecordNewtype || hasStringNewtype) {
      importLines.push(
        hasMutableRecordNewtype
          ? "use std::ops::{Deref, DerefMut};"
          : "use std::ops::Deref;",
      );
    }
    if (hasStringNewtype) importLines.push("use std::str::FromStr;");

    const renderedAliases = aliases.map((decl) => this.#aliasDecl(decl, this.#get(decl.name).name));
    const renderedModels = models.map((decl) => this.#modelDecl(decl, this.#get(decl.name).name));
    const renderedUnions = unions.map((decl) => this.#unionDecl(decl, this.#get(decl.name).name));

    const body: Children[] = [
      this.#fileHeader(),
      ...(importLines.length > 0 ? [importLines.join("\n")] : []),
      ...renderedAliases,
      ...renderedModels,
      ...renderedUnions,
    ];
    return sections(...body);
  }

  #usesKind(type: WireType, kind: WireType["kind"]): boolean {
    if (type.kind === kind) return true;
    if (type.kind === "array" || type.kind === "record" || type.kind === "nullable") {
      return this.#usesKind(type.value, kind);
    }
    return false;
  }

  #usesEnum(type: WireType): boolean {
    if (type.kind === "ref") {
      const decl = this.#declarations.get(type.name)?.type;
      return decl?.kind === "enum";
    }
    if (type.kind === "array" || type.kind === "record" || type.kind === "nullable") {
      return this.#usesEnum(type.value);
    }
    return false;
  }

  #renderResponsesFile(): Children {
    if (this.#graph.points.length === 0) {
      return sections(this.#fileHeader());
    }

    const extensionsDecl = this.#declarations.get("Extensions")?.type;
    const extensionsHasKeyPattern =
      extensionsDecl?.kind === "alias" &&
      extensionsDecl.type.kind === "record" &&
      extensionsDecl.keyPattern !== undefined;

    const blocks: string[] = [];
    const imports = [
      extensionsHasKeyPattern
        ? "use super::super::wire::{Json, WireError};"
        : "use super::super::wire::Json;",
      "use super::models::*;",
      "use std::collections::BTreeMap;",
    ].join("\n");

    // Fluent verdict-level helpers on AllowVerdict, DenyVerdict, and all *TransformVerdict models.
    const verdictModels = this.#graph.declarations.filter(
      (d): d is ModelDecl =>
        d.kind === "model" &&
        (d.name === "AllowVerdict" || d.name === "DenyVerdict" || d.name.endsWith("TransformVerdict")),
    );
    for (const vm of ordered(verdictModels, (m) => m.name)) {
      const rustName = this.#get(vm.name).name;
      const lines = [
        `impl ${rustName} {`,
        "    pub fn with_message(mut self, message: impl Into<String>) -> Self {",
        "        self.message = Some(message.into());",
        "        self",
        "    }",
        "",
        "    pub fn with_warning(mut self, warning: Warning) -> Self {",
        "        self.warnings.get_or_insert_with(Vec::new).push(warning);",
        "        self",
        "    }",
        "",
        "    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {",
        "        self.result_labels",
        "            .get_or_insert_with(Vec::new)",
        "            .push(label.into());",
        "        self",
        "    }",
        "",
        "    pub fn with_evidence(mut self, evidence: Evidence) -> Self {",
        "        self.evidence = Some(evidence);",
        "        self",
        "    }",
      ];
      if (vm.fields.some((f) => f.wireName === "approval")) {
        lines.push(
          "",
          "    pub fn with_approval(mut self, approval: JsonObject) -> Self {",
          "        self.approval = Some(approval);",
          "        self",
          "    }",
        );
      }
      lines.push("}");
      blocks.push(lines.join("\n"));
    }

    // Response factories and fluent builders on every point's response struct.
    for (const point of this.#graph.points) {
      const respEntry = this.#get(point.responseModel);
      if (respEntry.type.kind !== "model") fail(`expected model for ${point.responseModel}`);
      const respName = respEntry.name;
      const verdictField = respEntry.type.fields.find((f) => f.wireName === "verdict");
      if (!verdictField || verdictField.type.kind !== "ref") {
        fail(`expected verdict union on ${point.responseModel}`);
      }
      const verdictUnionEntry = this.#get(verdictField.type.name);
      if (verdictUnionEntry.type.kind !== "union") {
        fail(`expected union for ${verdictField.type.name}`);
      }
      const verdictUnionRust = verdictUnionEntry.name;
      const hasTransform = verdictUnionEntry.type.tag.values.some((v) => v.value === "transform");
      const transformTag = verdictUnionEntry.type.tag.values.find((v) => v.value === "transform");

      const lines: string[] = [
        `impl ${respName} {`,
        "    /// Creates a response that allows the action.",
        "    pub fn allow() -> Self {",
        "        Self {",
        `            verdict: ${verdictUnionRust}::Allow(Box::default()),`,
        "            extensions: None,",
        "            additional: BTreeMap::new(),",
        "        }",
        "    }",
        "",
        "    /// Creates a response that denies the action.",
        "    pub fn deny(reason: impl Into<String>) -> Self {",
        "        Self {",
        `            verdict: ${verdictUnionRust}::Deny(Box::new(DenyVerdict {`,
        "                reason: Some(reason.into()),",
        "                ..DenyVerdict::default()",
        "            })),",
        "            extensions: None,",
        "            additional: BTreeMap::new(),",
        "        }",
        "    }",
      ];

      if (point.allowsEscalate) {
        lines.push(
          "",
          "    /// Creates a response that denies the action as liftable by the approval seam (§9).",
          "    pub fn escalate(reason: impl Into<String>) -> Self {",
          "        Self {",
          `            verdict: ${verdictUnionRust}::Deny(Box::new(DenyVerdict {`,
          "                reason: Some(reason.into()),",
          "                approval: Some(JsonObject::new()),",
          "                ..DenyVerdict::default()",
          "            })),",
          "            extensions: None,",
          "            additional: BTreeMap::new(),",
          "        }",
          "    }",
        );
      }

      if (hasTransform && transformTag) {
        const tvEntry = this.#get(transformTag.variant);
        if (tvEntry.type.kind !== "model") fail(`expected model for ${transformTag.variant}`);
        const transformField = tvEntry.type.fields.find((f) => f.wireName === "transform");
        if (!transformField || transformField.type.kind !== "ref") {
          fail(`expected transform model field on ${tvEntry.name}`);
        }
        const tmEntry = this.#get(transformField.type.name);
        if (tmEntry.type.kind !== "model" || tmEntry.type.fields.length !== 1) {
          fail(`expected single-property transform model ${tmEntry.name}`);
        }
        const [targetField] = tmEntry.type.fields;
        const paramName = fieldName(targetField.wireName);
        const paramType = this.#rustType(targetField.type);
        const fnName = `transform_${paramName}`;
        lines.push(
          "",
          `    /// Creates a response that proceeds with a replacement \`${targetField.wireName}\` target.`,
          `    pub fn ${fnName}(${paramName}: ${paramType}) -> Self {`,
          "        Self {",
          `            verdict: ${verdictUnionRust}::Transform(Box::new(${tvEntry.name} {`,
          "                reason: None,",
          "                message: None,",
          "                warnings: None,",
          "                evidence: None,",
          "                result_labels: None,",
          `                transform: ${tmEntry.name} {`,
          `                    ${paramName},`,
          "                    additional: BTreeMap::new(),",
          "                },",
          "                additional: BTreeMap::new(),",
          "            })),",
          "            extensions: None,",
          "            additional: BTreeMap::new(),",
          "        }",
          "    }",
        );
      }

      const arms = (body: (v: string) => string[]): string[] => {
        const out: string[] = [];
        const variantArms = hasTransform ? ["Allow", "Deny", "Transform"] : ["Allow", "Deny"];
        for (const variant of variantArms) {
          const inner = body("verdict");
          if (inner.length === 1 && `            ${verdictUnionRust}::${variant}(verdict) => ${inner[0]},`.length <= 100) {
            out.push(`            ${verdictUnionRust}::${variant}(verdict) => ${inner[0]},`);
          } else {
            out.push(`            ${verdictUnionRust}::${variant}(verdict) => {`);
            for (const stmt of inner) out.push(`                ${stmt}`);
            out.push("            }");
          }
        }
        return out;
      };

      lines.push(
        "",
        "    pub fn with_message(mut self, message: impl Into<String>) -> Self {",
        "        match &mut self.verdict {",
        ...arms((v) => [`${v}.message = Some(message.into())`]),
        "        }",
        "        self",
        "    }",
        "",
        "    pub fn with_warning(mut self, warning: Warning) -> Self {",
        "        match &mut self.verdict {",
        ...arms((v) => [`${v}.warnings.get_or_insert_with(Vec::new).push(warning);`]),
        "        }",
        "        self",
        "    }",
        "",
        "    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {",
        "        match &mut self.verdict {",
        ...arms((v) => [
          `${v}`,
          "    .result_labels",
          "    .get_or_insert_with(Vec::new)",
          "    .push(label.into());",
        ]),
        "        }",
        "        self",
        "    }",
        "",
        "    pub fn with_evidence(mut self, evidence: Evidence) -> Self {",
        "        match &mut self.verdict {",
        ...arms((v) => [`${v}.evidence = Some(evidence)`]),
        "        }",
        "        self",
        "    }",
      );

      if (point.allowsEscalate) {
        lines.push(
          "",
          "    /// Attaches approver-facing metadata when this response carries a `Deny` verdict;",
          "    /// leaves non-deny verdicts unchanged.",
          "    pub fn with_approval(mut self, approval: JsonObject) -> Self {",
          `        if let ${verdictUnionRust}::Deny(verdict) = &mut self.verdict {`,
          "            verdict.approval = Some(approval);",
          "        }",
          "        self",
          "    }",
        );
      }

      if (extensionsHasKeyPattern) {
        lines.push(
          "",
          "    pub fn with_extension(",
          "        mut self,",
          "        key: impl Into<String>,",
          "        value: Json,",
          "    ) -> Result<Self, WireError> {",
          "        self.extensions",
          "            .get_or_insert_with(Extensions::new)",
          "            .insert(key, value)?;",
          "        Ok(self)",
          "    }",
          "}",
        );
      } else {
        lines.push(
          "",
          "    pub fn with_extension(mut self, key: impl Into<String>, value: Json) -> Self {",
          "        self.extensions",
          "            .get_or_insert_with(Extensions::new)",
          "            .insert(key.into(), value);",
          "        self",
          "    }",
          "}",
        );
      }
      blocks.push(lines.join("\n"));
    }

    // ApprovalRequest identity-echoing helpers (§9).
    if (this.#declarations.has("ApprovalRequest") && this.#declarations.has("ApprovalResolution")) {
      blocks.push(
        [
          "impl ApprovalRequest {",
          "    /// Creates an approval resolution lifting the deny, echoing `context_identity` (§9).",
          "    pub fn approve(&self) -> ApprovalResolution {",
          "        self.approve_with(AllowVerdict::default())",
          "    }",
          "",
          "    /// Creates an approval resolution with a custom `AllowVerdict`, echoing `context_identity` (§9).",
          "    pub fn approve_with(&self, verdict: AllowVerdict) -> ApprovalResolution {",
          "        ApprovalResolution::Approve(Box::new(ApproveResolution {",
          "            context_identity: self.context_identity.clone(),",
          "            verdict,",
          "            additional: BTreeMap::new(),",
          "        }))",
          "    }",
          "",
          "    /// Creates a rejection resolution upholding the deny, echoing `context_identity` (§9).",
          "    pub fn reject(&self, reason: impl Into<String>) -> ApprovalResolution {",
          "        self.reject_with(DenyVerdict {",
          "            reason: Some(reason.into()),",
          "            ..DenyVerdict::default()",
          "        })",
          "    }",
          "",
          "    /// Creates a rejection resolution with a custom `DenyVerdict`, echoing `context_identity` (§9).",
          "    pub fn reject_with(&self, verdict: DenyVerdict) -> ApprovalResolution {",
          "        ApprovalResolution::Reject(Box::new(RejectResolution {",
          "            context_identity: self.context_identity.clone(),",
          "            verdict,",
          "            additional: BTreeMap::new(),",
          "        }))",
          "    }",
          "",
          "    /// Creates an unresolved resolution when no approval decision was reached, echoing `context_identity` (§9).",
          "    pub fn unresolved(&self) -> ApprovalResolution {",
          "        ApprovalResolution::Unresolved(Box::new(UnresolvedResolution {",
          "            context_identity: self.context_identity.clone(),",
          "            additional: BTreeMap::new(),",
          "        }))",
          "    }",
          "}",
        ].join("\n"),
      );
    }

    return sections(this.#fileHeader(), imports, ...blocks);
  }

  #hookTrait(name: string, operation: Operation, comment?: string): Children {
    claim(this.#names, name, "colliding Rust trait identifier");
    const method = fieldName(operation.name);
    const request = this.#rustType(operation.request);
    const response = this.#rustType(operation.response);
    const traitDecl = (
      <TraitDeclaration
        name={name}
        doc={doc(comment)}
        pub
        supertraits={["Send", "Sync"]}
        attributes={["async_trait::async_trait"]}
      >
        {sections(
          <AssociatedType name="Error" bounds={["std::error::Error", "Send", "Sync"]} />,
          <FunctionDeclaration
            name={method}
            doc={doc(operation.doc)}
            async
            receiver="&self"
            parameters={[{ name: "request", type: request }]}
            returnType={`Result<${response}, Self::Error>`}
          />,
        )}
      </TraitDeclaration>
    );

    const forwarding = (wrapper: string): string => {
      const sig = `    async fn ${method}(&self, request: ${request}) -> Result<${response}, Self::Error> {`;
      const fnHeader = sig.length <= 100
        ? [sig]
        : [
            `    async fn ${method}(`,
            "        &self,",
            `        request: ${request},`,
            `    ) -> Result<${response}, Self::Error> {`,
          ];
      return [
        "#[async_trait::async_trait]",
        `impl<T: ${name} + ?Sized> ${name} for ${wrapper}<T> {`,
        "    type Error = T::Error;",
        "",
        ...fnHeader,
        `        (**self).${method}(request).await`,
        "    }",
        "}",
      ].join("\n");
    };

    return sections(traitDecl, forwarding("Arc"), forwarding("Box"));
  }

  #renderHooksFile(): Children {
    if (this.#graph.interfaces.length === 0) {
      return sections(this.#fileHeader());
    }

    const blocks: Children[] = [];
    const usesModels = this.#graph.interfaces.some((iface) =>
      iface.operations.some((op) => op.request.kind === "ref" || op.response.kind === "ref"),
    );
    const importLines: string[] = [];
    if (usesModels) importLines.push("use super::models::*;");
    importLines.push("use std::sync::Arc;");

    for (const spec of ordered(this.#graph.interfaces, (iface) => iface.name)) {
      if (spec.name === "ApprovalResolver" && spec.operations.length === 1) {
        blocks.push(this.#hookTrait("ApprovalResolver", spec.operations[0], spec.doc));
        continue;
      }
      if (spec.name !== "Interceptor" || spec.operations.length === 0) {
        fail("unsupported hook interface");
      }
      claim(this.#names, "Interceptor", "colliding Rust trait identifier");
      // Preserve TypeSpec declaration order (§3 lifecycle order!).
      const names = new Set<string>();
      const hooks = spec.operations.map((operation) => {
        claim(names, fieldName(operation.name), "colliding Rust hook method");
        return [`${typeName(operation.name)}Hook`, operation] as const;
      });
      const traits = hooks.map(([name, operation]) => this.#hookTrait(name, operation));
      const bounds = hooks.map(([name]) => name);
      const documentation = doc(spec.doc);
      const combined = (
        <RustDeclaration
          name="Interceptor"
          nameKind="trait"
          pub
          doc={documentation ? <DocComment>{documentation}</DocComment> : undefined}
        >
          <group>
            {"trait "}<Name />{":"}
            <indent><br /><List joiner={<><br />{"+ "}</>}>{bounds}</List></indent>
            <br />{"{"}<sbr />{"}"}
          </group>
        </RustDeclaration>
      );
      const blanket = `impl<T> Interceptor for T where T: ${bounds.join(" + ")} + ?Sized {}`;
      const implementation = blanket.length <= 100
        ? blanket
        : [
            "impl<T> Interceptor for T where",
            `    T: ${bounds.join("\n        + ")}\n        + ?Sized`,
            "{",
            "}",
          ].join("\n");
      blocks.push(sections(...traits, combined, implementation));
    }

    return sections(this.#fileHeader(), importLines.join("\n"), ...blocks);
  }

  #renderPointsFile(): Children {
    if (this.#graph.points.length === 0) {
      return sections(this.#fileHeader());
    }

    const imports = [
      "use super::enums::InterceptionPoint;",
      "use super::validate::SchemaRoot;",
    ].join("\n");

    const typesBlock = [
      "/// The hook transform property name and the request JSON path it replaces (§5).",
      "#[derive(Clone, Copy, Debug, Eq, PartialEq)]",
      "pub struct TransformTarget {",
      "    pub member: &'static str,",
      "    pub path: &'static [&'static str],",
      "}",
      "",
      "/// A required top-level member in the §10.2 `jcs-sha256` identity preimage.",
      "/// When `subfields` is `Some`, only those required subfields of the object are",
      "/// retained; when `None`, the member value is included whole.",
      "#[derive(Clone, Copy, Debug, Eq, PartialEq)]",
      "pub struct JcsRequiredMember {",
      "    pub key: &'static str,",
      "    pub subfields: Option<&'static [&'static str]>,",
      "}",
      "",
      "/// Metadata describing an interception point's wire name, schemas, transform",
      "/// target, escalation eligibility, and §10.2 identity projection.",
      "#[derive(Clone, Copy, Debug, Eq, PartialEq)]",
      "pub struct InterceptionPointMetadata {",
      "    pub point: InterceptionPoint,",
      "    pub wire_name: &'static str,",
      "    pub schema_root: SchemaRoot,",
      "    pub response_schema_root: SchemaRoot,",
      "    pub transform_target: Option<TransformTarget>,",
      "    pub allows_escalate: bool,",
      "    pub jcs_required_members: &'static [JcsRequiredMember],",
      "}",
    ].join("\n");

    const entryConst = (point: PointMetadata): string => {
      const constId = constName(point.enumMemberName);
      const memberRust = typeName(point.enumMemberName);
      const reqRoot = typeName(point.requestModel);
      const respRoot = typeName(point.responseModel);
      const targetLines = point.transformTarget === null
        ? ["    transform_target: None,"]
        : [
            "    transform_target: Some(TransformTarget {",
            `        member: ${rustString(point.transformTarget.member)},`,
            `        path: &[${point.transformTarget.path.map(rustString).join(", ")}],`,
            "    }),",
          ];
      const jcsLines: string[] = ["    jcs_required_members: &["];
      for (const req of point.jcsRequiredMembers) {
        const sub = req.subfields === null
          ? "None"
          : `Some(&[${req.subfields.map(rustString).join(", ")}])`;
        jcsLines.push(
          "        JcsRequiredMember {",
          `            key: ${rustString(req.key)},`,
          `            subfields: ${sub},`,
          "        },",
        );
      }
      jcsLines.push("    ],");

      return [
        `const ${constId}_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {`,
        `    point: InterceptionPoint::${memberRust},`,
        `    wire_name: ${rustString(point.wireName)},`,
        `    schema_root: SchemaRoot::${reqRoot},`,
        `    response_schema_root: SchemaRoot::${respRoot},`,
        ...targetLines,
        `    allows_escalate: ${point.allowsEscalate},`,
        ...jcsLines,
        "};",
      ].join("\n");
    };

    const constBlocks = this.#graph.points.map(entryConst);

    const allBlock = [
      "impl InterceptionPointMetadata {",
      "    /// Metadata for every interception point in §3 lifecycle order.",
      "    pub const ALL: &'static [InterceptionPointMetadata] = &[",
      ...this.#graph.points.map((p) => `        ${constName(p.enumMemberName)}_METADATA,`),
      "    ];",
      "",
      "    pub const fn get(point: InterceptionPoint) -> &'static InterceptionPointMetadata {",
      "        match point {",
      ...this.#graph.points.map(
        (p) => `            InterceptionPoint::${typeName(p.enumMemberName)} => &${constName(p.enumMemberName)}_METADATA,`,
      ),
      "        }",
      "    }",
      "",
      "    pub fn from_wire_name(wire_name: &str) -> Option<&'static InterceptionPointMetadata> {",
      "        match wire_name {",
      ...this.#graph.points.map(
        (p) => `            ${rustString(p.wireName)} => Some(&${constName(p.enumMemberName)}_METADATA),`,
      ),
      "            _ => None,",
      "        }",
      "    }",
      "}",
      "",
      "impl InterceptionPoint {",
      "    pub const fn metadata(self) -> &'static InterceptionPointMetadata {",
      "        InterceptionPointMetadata::get(self)",
      "    }",
      "}",
    ].join("\n");

    return sections(this.#fileHeader(), imports, typesBlock, ...constBlocks, allBlock);
  }

  #validateFnName(declName: string): string {
    return `validate_${fieldName(declName)}`;
  }

  #schemaNodeName(key: string): string {
    const existing = this.#schemaNodeNames.get(key);
    if (existing !== undefined) return existing;
    const id = typeName(key);
    this.#schemaNodeNames.set(key, id);
    return id;
  }

  #emitCheckType(
    type: WireType,
    constraints: WireConstraints | undefined,
    rawVar: string,
    pathVar: string,
    indent: string,
    depth: number,
  ): string[] {
    const lines: string[] = [];
    const pathRef = `&${pathVar}`;
    const pathOwned = `${pathVar}.clone()`;

    if (type.kind === "nullable") {
      if (
        type.value.kind === "string" &&
        !constraints?.dateTime &&
        constraints?.minLength === undefined &&
        constraints?.maxLength === undefined &&
        constraints?.pattern === undefined
      ) {
        lines.push(
          `${indent}if ${rawVar}.get() != "null" && String::decode(${rawVar}).is_err() {`,
          `${indent}    errors.push(ValidationError {`,
          `${indent}        pointer: ${pathOwned},`,
          `${indent}        code: "type",`,
          `${indent}    });`,
          `${indent}}`,
        );
        return lines;
      }
      lines.push(
        `${indent}if ${rawVar}.get() != "null" {`,
        ...this.#emitCheckType(type.value, constraints, rawVar, pathVar, `${indent}    `, depth + 1),
        `${indent}}`,
      );
      return lines;
    }

    if (type.kind === "ref") {
      const { type: decl } = this.#get(type.name);
      if (decl.kind === "alias") {
        const merged = mergeConstraints(constraints, decl.constraints);
        if (decl.type.kind === "record" && decl.keyPattern) {
          const patFn = this.#patternFn(decl.keyPattern);
          lines.push(
            `${indent}if let Ok(map) = Object::parse(${rawVar}) {`,
            `${indent}    if map.keys().any(|k| !${patFn}(k)) {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "propertyNames",`,
            `${indent}        });`,
            `${indent}    }`,
            ...(decl.type.value.kind !== "json"
              ? [
                  `${indent}    for (_, v) in map.iter() {`,
                  ...this.#emitCheckType(decl.type.value, undefined, "v", pathVar, `${indent}        `, depth + 1),
                  `${indent}    }`,
                ]
              : []),
            `${indent}} else {`,
            `${indent}    errors.push(ValidationError {`,
            `${indent}        pointer: ${pathOwned},`,
            `${indent}        code: "type",`,
            `${indent}    });`,
            `${indent}}`,
          );
          return lines;
        }
        return this.#emitCheckType(decl.type, merged, rawVar, pathVar, indent, depth);
      }
      if (decl.kind === "enum") {
        lines.push(
          `${indent}if let Ok(text) = String::decode(${rawVar}) {`,
          ...(!decl.open
            ? [
                `${indent}    if ${this.#get(decl.name).name}::from_wire(&text).is_none() {`,
                `${indent}        errors.push(ValidationError {`,
                `${indent}            pointer: ${pathOwned},`,
                `${indent}            code: "enum",`,
                `${indent}        });`,
                `${indent}    }`,
              ]
            : [`${indent}    let _ = text;`]),
          `${indent}} else {`,
          `${indent}    errors.push(ValidationError {`,
          `${indent}        pointer: ${pathOwned},`,
          `${indent}        code: "type",`,
          `${indent}    });`,
          `${indent}}`,
        );
        return lines;
      }
      lines.push(`${indent}${this.#validateFnName(decl.name)}(${rawVar}, ${pathRef}, errors);`);
      return lines;
    }

    switch (type.kind) {
      case "json":
        return lines;
      case "null":
        lines.push(
          `${indent}if ${rawVar}.get() != "null" {`,
          `${indent}    errors.push(ValidationError {`,
          `${indent}        pointer: ${pathOwned},`,
          `${indent}        code: "type",`,
          `${indent}    });`,
          `${indent}}`,
        );
        return lines;
      case "boolean":
        lines.push(
          `${indent}if ${rawVar}.get() != "true" && ${rawVar}.get() != "false" {`,
          `${indent}    errors.push(ValidationError {`,
          `${indent}        pointer: ${pathOwned},`,
          `${indent}        code: "type",`,
          `${indent}    });`,
          `${indent}}`,
        );
        return lines;
      case "literal":
        if (typeof type.value === "boolean") {
          lines.push(
            `${indent}match ${rawVar}.get() {`,
            `${indent}    ${rustString(String(type.value))} => {}`,
            `${indent}    ${rustString(String(!type.value))} => errors.push(ValidationError {`,
            `${indent}        pointer: ${pathOwned},`,
            `${indent}        code: "const",`,
            `${indent}    }),`,
            `${indent}    _ => errors.push(ValidationError {`,
            `${indent}        pointer: ${pathOwned},`,
            `${indent}        code: "type",`,
            `${indent}    }),`,
            `${indent}}`,
          );
        } else {
          lines.push(
            `${indent}if let Ok(text) = String::decode(${rawVar}) {`,
            `${indent}    if text != ${rustString(type.value)} {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "const",`,
            `${indent}        });`,
            `${indent}    }`,
            `${indent}} else {`,
            `${indent}    errors.push(ValidationError {`,
            `${indent}        pointer: ${pathOwned},`,
            `${indent}        code: "type",`,
            `${indent}    });`,
            `${indent}}`,
          );
        }
        return lines;
      case "string":
      case "timestamp": {
        const checkDateTime = type.kind === "timestamp" || Boolean(constraints?.dateTime);
        const innerChecks: string[] = [];
        if (checkDateTime) {
          innerChecks.push(
            `${indent}    if !is_valid_rfc3339_datetime(&text) {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "format",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        if (constraints?.minLength !== undefined || constraints?.maxLength !== undefined) {
          innerChecks.push(`${indent}    let char_len = text.chars().count();`);
          if (constraints.minLength !== undefined) {
            innerChecks.push(
              `${indent}    if char_len < ${constraints.minLength} {`,
              `${indent}        errors.push(ValidationError {`,
              `${indent}            pointer: ${pathOwned},`,
              `${indent}            code: "minLength",`,
              `${indent}        });`,
              `${indent}    }`,
            );
          }
          if (constraints.maxLength !== undefined) {
            innerChecks.push(
              `${indent}    if char_len > ${constraints.maxLength} {`,
              `${indent}        errors.push(ValidationError {`,
              `${indent}            pointer: ${pathOwned},`,
              `${indent}            code: "maxLength",`,
              `${indent}        });`,
              `${indent}    }`,
            );
          }
        }
        if (constraints?.pattern !== undefined) {
          const patFn = this.#patternFn(constraints.pattern);
          innerChecks.push(
            `${indent}    if !${patFn}(&text) {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "pattern",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        if (innerChecks.length === 0) {
          lines.push(
            `${indent}if String::decode(${rawVar}).is_err() {`,
            `${indent}    errors.push(ValidationError {`,
            `${indent}        pointer: ${pathOwned},`,
            `${indent}        code: "type",`,
            `${indent}    });`,
            `${indent}}`,
          );
        } else {
          lines.push(
            `${indent}if let Ok(text) = String::decode(${rawVar}) {`,
            ...innerChecks,
            `${indent}} else {`,
            `${indent}    errors.push(ValidationError {`,
            `${indent}        pointer: ${pathOwned},`,
            `${indent}        code: "type",`,
            `${indent}    });`,
            `${indent}}`,
          );
        }
        return lines;
      }
      case "integer": {
        const rangeChecks: string[] = [];
        if (constraints?.minValue !== undefined) {
          const minRaw = constraints.minValueRaw ?? String(constraints.minValue);
          rangeChecks.push(
            `${indent}    if compare_json_numbers(token, ${rustString(minRaw)}) == Ordering::Less {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "minimum",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        if (constraints?.maxValue !== undefined) {
          const maxRaw = constraints.maxValueRaw ?? String(constraints.maxValue);
          rangeChecks.push(
            `${indent}    if compare_json_numbers(token, ${rustString(maxRaw)}) == Ordering::Greater {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "maximum",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        lines.push(
          `${indent}let token = ${rawVar}.get();`,
          `${indent}if is_json_integer(token) {`,
          ...rangeChecks,
          `${indent}} else {`,
          `${indent}    errors.push(ValidationError {`,
          `${indent}        pointer: ${pathOwned},`,
          `${indent}        code: "type",`,
          `${indent}    });`,
          `${indent}}`,
        );
        return lines;
      }
      case "float": {
        const rangeChecks: string[] = [];
        if (constraints?.minValue !== undefined) {
          const minRaw = constraints.minValueRaw ?? String(constraints.minValue);
          rangeChecks.push(
            `${indent}    if compare_json_numbers(token, ${rustString(minRaw)}) == Ordering::Less {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "minimum",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        if (constraints?.maxValue !== undefined) {
          const maxRaw = constraints.maxValueRaw ?? String(constraints.maxValue);
          rangeChecks.push(
            `${indent}    if compare_json_numbers(token, ${rustString(maxRaw)}) == Ordering::Greater {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "maximum",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        lines.push(
          `${indent}let token = ${rawVar}.get();`,
          `${indent}if is_json_number(token) {`,
          ...rangeChecks,
          `${indent}} else {`,
          `${indent}    errors.push(ValidationError {`,
          `${indent}        pointer: ${pathOwned},`,
          `${indent}        code: "type",`,
          `${indent}    });`,
          `${indent}}`,
        );
        return lines;
      }
      case "record": {
        lines.push(
          `${indent}if let Ok(map) = Object::parse(${rawVar}) {`,
          ...(type.value.kind !== "json"
            ? [
                `${indent}    for (_, v) in map.iter() {`,
                ...this.#emitCheckType(type.value, undefined, "v", pathVar, `${indent}        `, depth + 1),
                `${indent}    }`,
              ]
            : [`${indent}    let _ = map;`]),
          `${indent}} else {`,
          `${indent}    errors.push(ValidationError {`,
          `${indent}        pointer: ${pathOwned},`,
          `${indent}        code: "type",`,
          `${indent}    });`,
          `${indent}}`,
        );
        return lines;
      }
      case "array": {
        lines.push(`${indent}if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(${rawVar}.get()) {`);
        if (constraints?.minItems !== undefined) {
          const check = constraints.minItems === 1 ? "items.is_empty()" : `items.len() < ${constraints.minItems}`;
          lines.push(
            `${indent}    if ${check} {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "minItems",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        if (constraints?.maxItems !== undefined) {
          lines.push(
            `${indent}    if items.len() > ${constraints.maxItems} {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "maxItems",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        if (constraints?.uniqueItems) {
          lines.push(
            `${indent}    let mut seen = HashSet::new();`,
            `${indent}    let mut has_duplicate = false;`,
          );
        }
        lines.push(`${indent}    for (idx, item) in items.iter().enumerate() {`);
        lines.push(`${indent}        let item_path = format!("{path}/{idx}", path = ${pathRef});`);
        lines.push(
          ...this.#emitCheckType(type.value, undefined, "item", "item_path", `${indent}        `, depth + 1),
        );
        if (constraints?.uniqueItems) {
          lines.push(
            `${indent}        if let Ok(text) = String::decode(item) {`,
            `${indent}            if !seen.insert(text) {`,
            `${indent}                has_duplicate = true;`,
            `${indent}            }`,
            `${indent}        }`,
          );
        }
        lines.push(`${indent}    }`);
        if (constraints?.uniqueItems) {
          lines.push(
            `${indent}    if has_duplicate {`,
            `${indent}        errors.push(ValidationError {`,
            `${indent}            pointer: ${pathOwned},`,
            `${indent}            code: "uniqueItems",`,
            `${indent}        });`,
            `${indent}    }`,
          );
        }
        lines.push(
          `${indent}} else {`,
          `${indent}    errors.push(ValidationError {`,
          `${indent}        pointer: ${pathOwned},`,
          `${indent}        code: "type",`,
          `${indent}    });`,
          `${indent}}`,
        );
        return lines;
      }
      default:
        return fail(`unsupported validation wire type: ${(type as WireType).kind}`);
    }
  }

  #renderValidateFile(): Children {
    const roots = ordered(this.#graph.roots, (r) => r);
    const models = ordered(
      this.#graph.declarations.filter((d): d is ModelDecl => d.kind === "model"),
      (d) => d.name,
    );
    const unions = ordered(
      this.#graph.declarations.filter((d): d is UnionDecl => d.kind === "union"),
      (d) => d.name,
    );

    // Pre-generate model & union validator bodies so #patterns is completely populated before emitting pattern fns.
    const validatorFns: string[] = [];
    for (const model of models) {
      const fnName = this.#validateFnName(model.name);
      const body: string[] = [
        fnHeader(fnName, ["raw: &RawValue", "path: &str", "errors: &mut Vec<ValidationError>"]),
        "    let Ok(object) = Object::parse(raw) else {",
        "        errors.push(ValidationError {",
        "            pointer: path.to_owned(),",
        '            code: "type",',
        "        });",
        "        return;",
        "    };",
      ];
      for (const field of model.fields) {
        const keyLit = rustString(field.wireName);
        const checkLines = this.#emitCheckType(field.type, field.constraints, "val", "field_path", "        ", 0);
        body.push(
          `    if let Some(val) = object.get(${keyLit}) {`,
          ...(checkLines.length > 0
            ? [`        let field_path = child_pointer(path, ${keyLit});`, ...checkLines]
            : ["        let _ = val;"]),
          ...(field.optional
            ? ["    }"]
            : [
                "    } else {",
                "        errors.push(ValidationError {",
                `            pointer: child_pointer(path, ${keyLit}),`,
                '            code: "required",',
                "        });",
                "    }",
              ]),
        );
      }
      for (const key of ordered(model.prohibitedKeys, (k) => k)) {
        const keyLit = rustString(key);
        body.push(
          `    if object.contains_key(${keyLit}) {`,
          "        errors.push(ValidationError {",
          `            pointer: child_pointer(path, ${keyLit}),`,
          '            code: "not",',
          "        });",
          "    }",
        );
      }
      if (model.additional === null) {
        const allowed = model.fields.map((f) => rustString(f.wireName));
        body.push(
          "    for key in object.keys() {",
          `        if ![${allowed.join(", ")}].contains(&key.as_str()) {`,
          "            errors.push(ValidationError {",
          "                pointer: path.to_owned(),",
          '                code: "additionalProperties",',
          "            });",
          "            break;",
          "        }",
          "    }",
        );
      } else if (model.additional.kind !== "json") {
        const allowed = model.fields.map((f) => rustString(f.wireName));
        body.push(
          "    for (key, val) in object.iter() {",
          `        if ![${allowed.join(", ")}].contains(&key.as_str()) {`,
          "            let field_path = path.to_owned();",
          ...this.#emitCheckType(model.additional, undefined, "val", "field_path", "            ", 0),
          "        }",
          "    }",
        );
      }
      if (model.recordAllOfProfiles) {
        const profiles = model.recordAllOfProfiles.map(rustString).join(" | ");
        body.push(
          '    let multi_verdict = match object.get("composition") {',
          "        None => true,",
          "        Some(comp_raw) => match Object::parse(comp_raw) {",
          '            Ok(comp) => match comp.get("profile") {',
          "                None => true,",
          "                Some(prof_raw) => String::decode(prof_raw).is_ok_and(|p| {",
          "                    matches!(",
          "                        p.as_str(),",
          `                        ${profiles}`,
          "                    )",
          "                }),",
          "            },",
          "            Err(_) => false,",
          "        },",
          "    };",
          '    if multi_verdict && !object.contains_key("verdicts") {',
          "        errors.push(ValidationError {",
          '            pointer: child_pointer(path, "verdicts"),',
          '            code: "required",',
          "        });",
          "    }",
          '    let null_provider = match object.get("identity_provider") {',
          "        None => true,",
          '        Some(val) => val.get() == "null",',
          "    };",
          "    if null_provider {",
          '        for key in ["input_identity", "enforced_identity"] {',
          "            if let Some(val) = object.get(key) {",
          '                if val.get() != "null" {',
          "                    errors.push(ValidationError {",
          "                        pointer: child_pointer(path, key),",
          '                        code: "const",',
          "                    });",
          "                }",
          "            }",
          "        }",
          "    }",
        );
      }
      if (model.fields.length === 0 && model.prohibitedKeys.length === 0 && model.additional?.kind === "json") {
        body.push("    let _ = object;");
      }
      body.push("}");
      validatorFns.push(body.join("\n"));
    }

    for (const union of unions) {
      const fnName = this.#validateFnName(union.name);
      const tagKeyLit = rustString(union.tag.wireName);
      const defaultBranch = union.tag.values.find((v) => v.optional);
      const body: string[] = [
        fnHeader(fnName, ["raw: &RawValue", "path: &str", "errors: &mut Vec<ValidationError>"]),
        "    let Ok(object) = Object::parse(raw) else {",
        "        errors.push(ValidationError {",
        "            pointer: path.to_owned(),",
        '            code: "type",',
        "        });",
        "        return;",
        "    };",
        `    match object.get(${tagKeyLit}) {`,
      ];
      if (defaultBranch) {
        body.push(`        None => ${this.#validateFnName(defaultBranch.variant)}(raw, path, errors),`);
      } else {
        body.push(
          "        None => errors.push(ValidationError {",
          `            pointer: child_pointer(path, ${tagKeyLit}),`,
          '            code: "required",',
          "        }),",
        );
      }
      const isBoolTag = union.tag.values.every((v) => typeof v.value === "boolean");
      if (isBoolTag) {
        body.push("        Some(tag_raw) => match tag_raw.get() {");
        for (const v of union.tag.values) {
          body.push(
            `            ${rustString(String(v.value))} => ${this.#validateFnName(v.variant)}(raw, path, errors),`,
          );
        }
        body.push(
          "            _ => errors.push(ValidationError {",
          `                pointer: child_pointer(path, ${tagKeyLit}),`,
          '                code: "type",',
          "            }),",
          "        },",
        );
      } else {
        body.push("        Some(tag_raw) => match String::decode(tag_raw) {");
        body.push("            Ok(tag) => match tag.as_str() {");
        for (const v of union.tag.values) {
          body.push(
            matchArm("                ", rustString(String(v.value)), `${this.#validateFnName(v.variant)}(raw, path, errors)`),
          );
        }
        body.push(
          "                _ => errors.push(ValidationError {",
          `                    pointer: child_pointer(path, ${tagKeyLit}),`,
          '                    code: "const",',
          "                }),",
          "            },",
          "            Err(_) => errors.push(ValidationError {",
          `                pointer: child_pointer(path, ${tagKeyLit}),`,
          '                code: "type",',
          "            }),",
          "        },",
        );
      }
      body.push("    }", "}");
      validatorFns.push(body.join("\n"));
    }

    // Emit pattern functions sorted by index.
    const patternFns: string[] = [];
    for (const [pattern, fnName] of this.#patterns.entries()) {
      const fnCode = emitRustPatternFn(fnName, compilePattern(pattern));
      patternFns.push(this.#sharedPatterns.has(pattern) ? `pub(super) ${fnCode}` : fnCode);
    }

    // Build schema-directed graph for sanitize_pointer.
    const arrayNodes = new Map<string, { variant: string; elemNode: string }>();
    const nodeForType = (type: WireType): string => {
      if (type.kind === "nullable") return nodeForType(type.value);
      if (type.kind === "ref") {
        const decl = this.#get(type.name).type;
        if (decl.kind === "model" || decl.kind === "union") {
          return this.#schemaNodeName(decl.name);
        }
        if (decl.kind === "alias") {
          return nodeForType(decl.type);
        }
        return "Leaf";
      }
      if (type.kind === "array") {
        const elemNode = nodeForType(type.value);
        const key = `ArrayOf${elemNode}`;
        let entry = arrayNodes.get(key);
        if (!entry) {
          entry = { variant: this.#schemaNodeName(key), elemNode };
          arrayNodes.set(key, entry);
        }
        return entry.variant;
      }
      // Opaque maps (`record`), `json` (`unknown`), and primitives stop traversal!
      return "Leaf";
    };

    const modelPropArms: string[] = [];
    for (const model of models) {
      const nodeVariant = this.#schemaNodeName(model.name);
      for (const field of model.fields) {
        const targetNode = nodeForType(field.type);
        modelPropArms.push(
          matchArm(
            "        ",
            `(SchemaNode::${nodeVariant}, ${rustString(field.wireName)})`,
            `Some(SchemaNode::${targetNode})`,
          ),
        );
      }
      for (const prohibited of ordered(model.prohibitedKeys, (k) => k)) {
        modelPropArms.push(
          matchArm(
            "        ",
            `(SchemaNode::${nodeVariant}, ${rustString(prohibited)})`,
            "Some(SchemaNode::Leaf)",
          ),
        );
      }
    }

    const unionExpandArms: string[] = [];
    for (const union of unions) {
      const nodeVariant = this.#schemaNodeName(union.name);
      const targets = union.variants.map((v) => {
        if (v.kind !== "ref") fail("expected model ref in union");
        return `SchemaNode::${this.#schemaNodeName(v.name)}`;
      });
      unionExpandArms.push(
        `        SchemaNode::${nodeVariant} => {`,
        ...targets.map((t) => `            expand_node(${t}, out);`),
        "        }",
      );
    }

    const arrayStepArms = [...arrayNodes.values()]
      .sort((a, b) => (a.variant < b.variant ? -1 : a.variant > b.variant ? 1 : 0))
      .map((entry) => `        SchemaNode::${entry.variant} => Some(SchemaNode::${entry.elemNode}),`);

    const schemaNodeVariants = [
      "Leaf",
      ...ordered([...models.map((m) => this.#schemaNodeName(m.name)), ...unions.map((u) => this.#schemaNodeName(u.name)), ...[...arrayNodes.values()].map((a) => a.variant)], (s) => s),
    ];

    const rootVariants = roots.map((r) => typeName(r));

    const rootDispatchLines = roots.map((r) => {
      const rustRoot = typeName(r);
      const decl = this.#get(r).type;
      if (decl.kind === "enum") {
        return [
          `        SchemaRoot::${rustRoot} => {`,
          "            if let Ok(text) = String::decode(&raw) {",
          `                if ${this.#get(r).name}::from_wire(&text).is_none() {`,
          "                    errors.push(ValidationError {",
          "                        pointer: String::new(),",
          '                        code: "enum",',
          "                    });",
          "                }",
          "            } else {",
          "                errors.push(ValidationError {",
          "                    pointer: String::new(),",
          '                    code: "type",',
          "                });",
          "            }",
          "        }",
        ].join("\n");
      }
      return matchArm(
        "        ",
        `SchemaRoot::${rustRoot}`,
        `${this.#validateFnName(r)}(&raw, "", &mut errors)`,
      );
    });

    const rootNodeLines = roots.map((r) => {
      const rustRoot = typeName(r);
      const decl = this.#get(r).type;
      const target = decl.kind === "model" || decl.kind === "union" ? this.#schemaNodeName(r) : "Leaf";
      return `        SchemaRoot::${rustRoot} => SchemaNode::${target},`;
    });

    const validateWireImpls = roots.map((r) => {
      const rustRoot = typeName(r);
      const rustType = this.#get(r).name;
      return [
        `impl ValidateWire for ${rustType} {`,
        `    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::${rustRoot};`,
        "}",
      ].join("\n");
    });

    const hasUniqueItems = validatorFns.some((f) => f.includes("HashSet::new()"));
    const hasOrdering = validatorFns.some((f) => f.includes("Ordering::"));
    const hasCompare = validatorFns.some((f) => f.includes("compare_json_numbers"));
    const hasDateTime = validatorFns.some((f) => f.includes("is_valid_rfc3339_datetime"));
    const hasIntCheck = validatorFns.some((f) => f.includes("is_json_integer"));
    const hasNumberCheck = validatorFns.some((f) => f.includes("is_json_number("));

    const wireImports = ["check_json_detailed", "Object", "Wire", "WireError", "MAX_JSON_DEPTH"];
    if (hasCompare) wireImports.push("compare_json_numbers");
    if (hasNumberCheck) wireImports.push("is_json_number");
    if (hasIntCheck) wireImports.push("is_json_integer");
    if (hasDateTime) wireImports.push("is_valid_rfc3339_datetime");
    wireImports.sort();

    const usesEnums = roots.some((r) => this.#get(r).type.kind === "enum")
      || validatorFns.some((f) => f.includes("::from_wire("));
    const usesModels = roots.some((r) => {
      const k = this.#get(r).type.kind;
      return k === "model" || k === "union";
    });

    const importLines: string[] = [
      rustUseList("use super::super::wire::", wireImports),
    ];
    if (usesEnums) importLines.push("use super::enums::*;");
    if (usesModels) importLines.push("use super::models::*;");
    importLines.push("use serde::de::DeserializeOwned;");
    importLines.push("use serde::Serialize;");
    importLines.push("use serde_json::value::RawValue;");
    if (hasOrdering) importLines.push("use std::cmp::Ordering;");
    if (hasUniqueItems) importLines.push("use std::collections::HashSet;");
    importLines.push("use std::fmt;");

    const publicTypes = [
      "/// A payload-free schema validation finding.",
      "#[derive(Clone, Debug, Eq, PartialEq)]",
      "pub struct ValidationError {",
      "    pub pointer: String,",
      "    pub code: &'static str,",
      "}",
      "",
      "impl fmt::Display for ValidationError {",
      "    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {",
      '        write!(formatter, "{}: {}", self.pointer, self.code)',
      "    }",
      "}",
      "",
      "impl std::error::Error for ValidationError {}",
      "",
      "/// Error returned by checked `ValidateWire::from_wire_json` and `ValidateWire::to_wire_json`.",
      "#[derive(Clone, Debug, Eq, PartialEq)]",
      "pub enum WireJsonError {",
      "    InvalidWire(Vec<ValidationError>),",
      "    Codec(WireError),",
      "}",
      "",
      "impl fmt::Display for WireJsonError {",
      "    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {",
      "        match self {",
      "            Self::InvalidWire(errors) => {",
      "                for (idx, err) in errors.iter().enumerate() {",
      "                    if idx > 0 {",
      '                        formatter.write_str("; ")?;',
      "                    }",
      '                    write!(formatter, "{err}")?;',
      "                }",
      "                Ok(())",
      "            }",
      "            Self::Codec(err) => fmt::Display::fmt(err, formatter),",
      "        }",
      "    }",
      "}",
      "",
      "impl std::error::Error for WireJsonError {}",
      "",
      "/// Public JSON Schema root identifiers for wire validation and pointer sanitization.",
      "#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]",
      "pub enum SchemaRoot {",
      ...rootVariants.map((v) => `    ${v},`),
      "}",
      "",
      "impl SchemaRoot {",
      "    pub const ALL: &'static [Self] = &[",
      ...rootVariants.map((v) => `        Self::${v},`),
      "    ];",
      "",
      "    pub const fn as_str(&self) -> &'static str {",
      "        match self {",
      ...roots.map((r) => `            Self::${typeName(r)} => ${rustString(r)},`),
      "        }",
      "    }",
      "",
      "    pub fn from_name(name: &str) -> Option<Self> {",
      "        match name {",
      ...roots.map((r) => `            ${rustString(r)} => Some(Self::${typeName(r)}),`),
      "            _ => None,",
      "        }",
      "    }",
      "}",
      "",
      "/// Associates a generated schema-root contract type with full wire validation",
      "/// and checked JSON parsing and serialization.",
      "pub trait ValidateWire: Sized + Serialize + DeserializeOwned {",
      "    const SCHEMA_ROOT: SchemaRoot;",
      "",
      "    fn validate_wire(raw_json: &str) -> Result<(), Vec<ValidationError>> {",
      "        validate_wire_json(Self::SCHEMA_ROOT, raw_json)",
      "    }",
      "",
      "    /// Validates `raw_json` against the full TypeSpec schema before decoding.",
      "    fn from_wire_json(raw_json: &str) -> Result<Self, WireJsonError> {",
      "        Self::validate_wire(raw_json).map_err(WireJsonError::InvalidWire)?;",
      "        serde_json::from_str(raw_json)",
      '            .map_err(|_| WireJsonError::Codec(WireError("invalid wire contract JSON")))',
      "    }",
      "",
      "    /// Serializes `self` and validates the emitted JSON against the full TypeSpec schema.",
      "    fn to_wire_json(&self) -> Result<String, WireJsonError> {",
      "        let json = serde_json::to_string(self)",
      '            .map_err(|_| WireJsonError::Codec(WireError("invalid wire contract value")))?;',
      "        Self::validate_wire(&json).map_err(WireJsonError::InvalidWire)?;",
      "        Ok(json)",
      "    }",
      "}",
    ].join("\n");

    const entryPoint = [
      "/// Validates raw wire JSON against the full TypeSpec schema for `root`.",
      "pub fn validate_wire_json(root: SchemaRoot, raw_json: &str) -> Result<(), Vec<ValidationError>> {",
      "    let raw: Box<RawValue> = match serde_json::from_str(raw_json) {",
      "        Ok(raw) => raw,",
      "        Err(_) => {",
      "            return Err(vec![ValidationError {",
      "                pointer: String::new(),",
      '                code: "json_syntax",',
      "            }]);",
      "        }",
      "    };",
      "    if let Err(code) = check_json_detailed(raw.get(), MAX_JSON_DEPTH) {",
      "        return Err(vec![ValidationError {",
      "            pointer: String::new(),",
      "            code,",
      "        }]);",
      "    }",
      "    let mut errors = Vec::new();",
      "    match root {",
      ...rootDispatchLines,
      "    }",
      "    if errors.is_empty() {",
      "        Ok(())",
      "    } else {",
      "        for error in &mut errors {",
      "            error.pointer = sanitize_pointer(root, &error.pointer);",
      "        }",
      "        Err(errors)",
      "    }",
      "}",
    ].join("\n");

    const pointerHelpers = [
      "fn escape_pointer_segment(segment: &str) -> String {",
      '    if !segment.contains(\'~\') && !segment.contains(\'/\') {',
      "        return segment.to_owned();",
      "    }",
      "    let mut out = String::with_capacity(segment.len());",
      "    for ch in segment.chars() {",
      "        match ch {",
      '            \'~\' => out.push_str("~0"),',
      '            \'/\' => out.push_str("~1"),',
      "            other => out.push(other),",
      "        }",
      "    }",
      "    out",
      "}",
      "",
      "fn unescape_pointer_segment(segment: &str) -> Option<String> {",
      "    let mut out = String::with_capacity(segment.len());",
      "    let mut chars = segment.chars();",
      "    while let Some(ch) = chars.next() {",
      "        if ch == '~' {",
      "            match chars.next() {",
      "                Some('0') => out.push('~'),",
      "                Some('1') => out.push('/'),",
      "                _ => return None,",
      "            }",
      "        } else {",
      "            out.push(ch);",
      "        }",
      "    }",
      "    Some(out)",
      "}",
      "",
      "fn child_pointer(parent: &str, key: &str) -> String {",
      '    format!("{parent}/{}", escape_pointer_segment(key))',
      "}",
      "",
      "fn is_rfc6901_index(segment: &str) -> bool {",
      '    segment == "0"',
      "        || (!segment.is_empty()",
      "            && segment.as_bytes()[0] != b'0'",
      "            && segment.bytes().all(|b| b.is_ascii_digit()))",
      "}",
    ].join("\n");

    const sanitizeBlock = [
      "#[derive(Clone, Copy, Eq, PartialEq)]",
      "enum SchemaNode {",
      ...schemaNodeVariants.map((v) => `    ${v},`),
      "}",
      "",
      "fn root_schema_node(root: SchemaRoot) -> SchemaNode {",
      "    match root {",
      ...rootNodeLines,
      "    }",
      "}",
      "",
      "fn expand_node(node: SchemaNode, out: &mut Vec<SchemaNode>) {",
      "    match node {",
      ...unionExpandArms,
      "        other => {",
      "            if !out.contains(&other) {",
      "                out.push(other);",
      "            }",
      "        }",
      "    }",
      "}",
      "",
      "fn step_property(node: SchemaNode, key: &str) -> Option<SchemaNode> {",
      "    match (node, key) {",
      ...modelPropArms,
      "        _ => None,",
      "    }",
      "}",
      "",
      "fn step_array(node: SchemaNode) -> Option<SchemaNode> {",
      "    match node {",
      ...arrayStepArms,
      "        _ => None,",
      "    }",
      "}",
      "",
      "/// Restricts a JSON Pointer to schema-declared property names and array",
      "/// indices along the TypeSpec schema graph for `root`, stopping at the first",
      "/// opaque map, `unknown` value, primitive, or undeclared key.",
      "pub fn sanitize_pointer(root: SchemaRoot, pointer: &str) -> String {",
      "    let Some(rest) = pointer.strip_prefix('/') else {",
      "        return String::new();",
      "    };",
      "    let mut current = Vec::new();",
      "    expand_node(root_schema_node(root), &mut current);",
      "    let mut sanitized = String::new();",
      "    for raw_segment in rest.split('/') {",
      "        let Some(segment) = unescape_pointer_segment(raw_segment) else {",
      "            break;",
      "        };",
      "        let mut next = Vec::new();",
      "        for &node in &current {",
      "            if let Some(child) = step_property(node, &segment) {",
      "                expand_node(child, &mut next);",
      "            }",
      "        }",
      "        if !next.is_empty() {",
      "            sanitized.push('/');",
      "            sanitized.push_str(&escape_pointer_segment(&segment));",
      "            current = next;",
      "            continue;",
      "        }",
      "        if is_rfc6901_index(&segment) {",
      "            for &node in &current {",
      "                if let Some(elem) = step_array(node) {",
      "                    expand_node(elem, &mut next);",
      "                }",
      "            }",
      "            if !next.is_empty() {",
      "                sanitized.push('/');",
      "                sanitized.push_str(&segment);",
      "                current = next;",
      "                continue;",
      "            }",
      "        }",
      "        break;",
      "    }",
      "    sanitized",
      "}",
    ].join("\n");

    return sections(
      this.#fileHeader(),
      importLines.join("\n"),
      publicTypes,
      ...validateWireImpls,
      entryPoint,
      pointerHelpers,
      ...patternFns,
      ...validatorFns,
      sanitizeBlock,
    );
  }

  renderAll(): RenderedFiles {
    checkValueCycles(this.#graph.declarations);
    const modContent = this.#renderModFile();
    const enumsContent = this.#renderEnumsFile();
    const modelsContent = this.#renderModelsFile();
    const responsesContent = this.#renderResponsesFile();
    const hooksContent = this.#renderHooksFile();
    const pointsContent = this.#renderPointsFile();
    const validateContent = this.#renderValidateFile();

    const output = (
      <Output namePolicy={namePolicy}>
        <CrateDirectory name="agent_hooks_generated" srcDir={null} includeCargoToml={false}>
          <SourceFile path="mod.rs">{modContent}</SourceFile>
          <SourceFile path="enums.rs">{enumsContent}</SourceFile>
          <SourceFile path="models.rs">{modelsContent}</SourceFile>
          <SourceFile path="responses.rs">{responsesContent}</SourceFile>
          <SourceFile path="hooks.rs">{hooksContent}</SourceFile>
          <SourceFile path="points.rs">{pointsContent}</SourceFile>
          <SourceFile path="validate.rs">{validateContent}</SourceFile>
        </CrateDirectory>
      </Output>
    );

    const { contents } = render(output, { tabWidth: 4, printWidth: 100 });
    const [directory] = contents;
    if (contents.length !== 1 || directory?.kind !== "directory") {
      fail("expected exactly one Alloy crate directory");
    }
    const files: Record<string, string> = {};
    for (const entry of directory.contents) {
      if (entry.kind !== "file" || !("contents" in entry)) {
        fail("expected Alloy to render flat Rust source files");
      }
      files[entry.path] = entry.contents;
    }
    return files;
  }
}

export function renderContracts(graph: ContractGraph): RenderedFiles {
  return new Renderer(graph).renderAll();
}
