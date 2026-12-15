// Copyright (c) Microsoft. All rights reserved.

import type { ContractGraph, Declaration, Field, WireConstraints, WireType } from "./contract.js";
import { compilePattern } from "./pattern-compiler.js";
import { claim, fail, isElidedLiteral, mergeConstraints, typeName } from "./rust-syntax.js";

export type ModelDecl = Extract<Declaration, { kind: "model" }>;
export type EnumDecl = Extract<Declaration, { kind: "enum" }>;
export type AliasDecl = Extract<Declaration, { kind: "alias" }>;
export type UnionDecl = Extract<Declaration, { kind: "union" }>;

type NumericKind = "u64" | "i64" | "f64";

/** A numeric bound violated by `value`, as a Rust condition and a payload-free error message. */
export interface BoundCheck {
  readonly cond: string;
  readonly errMsg: string;
}

/** Identifiers that generated declarations must not shadow. */
const RESERVED_NAMES =
  "WireError WireJsonError WireResult Wire Checked Json PayloadTimestamp Tag Object SCHEMA_ROOTS SPEC_VERSION SchemaRoot ValidationError ValidateWire TransformTarget JcsRequiredMember InterceptionPointMetadata RawValue Entry BTreeMap HashMap HashSet Box Vec Option Some None Result Ok Err String Deserialize DeserializeOwned Deserializer Serialize Serializer SerializeMap MapAccess Visitor FromStr Send Sync Sized Arc Deref DerefMut";

/** The contract graph with its Rust identifiers and the type facts every generated file shares. */
export class RustContracts {
  readonly graph: ContractGraph;
  readonly #names = new Set(RESERVED_NAMES.split(" "));
  readonly #declarations = new Map<string, { type: Declaration; name: string }>();
  readonly #hasFloatMemo = new Map<string, boolean>();
  readonly #canDefaultMemo = new Map<string, boolean>();
  readonly #patterns = new Map<string, string>();
  readonly #sharedPatterns = new Set<string>();

  constructor(graph: ContractGraph) {
    this.graph = graph;
    const sourceNames = new Set<string>();
    for (const type of graph.declarations) {
      claim(sourceNames, type.name, "duplicate graph declaration");
      this.#declarations.set(type.name, {
        type,
        name: claim(this.#names, typeName(type.name), "colliding Rust type identifier"),
      });
    }
  }

  get(name: string): { type: Declaration; name: string } {
    return this.#declarations.get(name) ?? fail(`unknown graph declaration reference: ${name}`);
  }

  has(name: string): boolean {
    return this.#declarations.has(name);
  }

  /** Reserves a generated identifier that is not a graph declaration (hook traits). */
  claimName(name: string, reason: string): string {
    return claim(this.#names, name, reason);
  }

  declarations<K extends Declaration["kind"]>(kind: K): Extract<Declaration, { kind: K }>[] {
    return this.graph.declarations
      .filter((d): d is Extract<Declaration, { kind: K }> => d.kind === kind)
      .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  }

  fileHeader(): string {
    return [
      "// Copyright (c) Microsoft. All rights reserved.",
      "",
      `// @generated from spec/${this.graph.edition} by @agent-hooks/emitter-rust. Do not edit.`,
    ].join("\n");
  }

  /** The `validate.rs` matcher for `pattern`; `shared` matchers are reachable from `models.rs`. */
  patternFn(pattern: string, shared = false): string {
    let fnName = this.#patterns.get(pattern);
    if (fnName === undefined) {
      compilePattern(pattern);
      fnName = `match_pattern_${this.#patterns.size}`;
      this.#patterns.set(pattern, fnName);
    }
    if (shared) this.#sharedPatterns.add(pattern);
    return fnName;
  }

  /** Every matcher requested so far, in request order. */
  patterns(): { pattern: string; fnName: string; shared: boolean }[] {
    return [...this.#patterns].map(([pattern, fnName]) => ({
      pattern,
      fnName,
      shared: this.#sharedPatterns.has(pattern),
    }));
  }

  #typeHasFloat(type: WireType, visiting: Set<string>): boolean {
    switch (type.kind) {
      case "float":
        return true;
      case "array":
      case "record":
      case "nullable":
        return this.#typeHasFloat(type.value, visiting);
      case "ref":
        return this.declHasFloat(type.name, visiting);
      default:
        return false;
    }
  }

  declHasFloat(name: string, visiting = new Set<string>()): boolean {
    const cached = this.#hasFloatMemo.get(name);
    if (cached !== undefined) return cached;
    if (visiting.has(name)) return false;
    visiting.add(name);
    const { type } = this.get(name);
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

  #fieldHasValidDefault(field: Field, visiting: Set<string>): boolean {
    if (field.optional) return true;
    return this.#typeHasValidDefault(field.type, field.constraints, visiting);
  }

  #typeHasValidDefault(
    type: WireType,
    constraints: WireConstraints | undefined,
    visiting: Set<string>,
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
        const { type: decl } = this.get(type.name);
        if (decl.kind === "alias") {
          return this.#typeHasValidDefault(
            decl.type,
            mergeConstraints(constraints, decl.constraints),
            visiting,
          );
        }
        if (decl.kind === "model") {
          return this.modelCanDefault(decl.name, visiting);
        }
        return false;
      }
      // Never fabricate empty strings, PayloadTimestamp, Json, enums, unions, or numbers.
      default:
        return false;
    }
  }

  modelCanDefault(name: string, visiting = new Set<string>()): boolean {
    const cached = this.#canDefaultMemo.get(name);
    if (cached !== undefined) return cached;
    if (visiting.has(name)) return false;
    visiting.add(name);
    const { type } = this.get(name);
    const result =
      type.kind === "model" &&
      type.fields
        .filter((f) => !isElidedLiteral(f))
        .every((f) => this.#fieldHasValidDefault(f, visiting));
    visiting.delete(name);
    this.#canDefaultMemo.set(name, result);
    return result;
  }

  rustType(type: WireType): string {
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
        return this.get(type.name).name;
      case "array":
        return `Vec<${this.rustType(type.value)}>`;
      case "record":
        return `BTreeMap<String, ${this.rustType(type.value)}>`;
      case "nullable":
        return `Option<${this.rustType(type.value)}>`;
      case "literal":
        if (typeof type.value === "boolean") return "bool";
        return "String";
      default:
        return fail("unsupported wire type");
    }
  }

  /** True when the alias is a checked newtype rather than a plain `pub type`. */
  aliasIsNewtype(declaration: AliasDecl): boolean {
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
        const inner = this.get(t.value.name).type;
        return inner.kind === "alias" ? !this.aliasIsNewtype(inner) : false;
      }
      return true;
    }
    return false;
  }

  usesKind(type: WireType, kind: WireType["kind"]): boolean {
    if (type.kind === kind) return true;
    if (type.kind === "array" || type.kind === "record" || type.kind === "nullable") {
      return this.usesKind(type.value, kind);
    }
    return false;
  }

  usesEnum(type: WireType): boolean {
    if (type.kind === "ref") {
      return this.#declarations.get(type.name)?.type.kind === "enum";
    }
    if (type.kind === "array" || type.kind === "record" || type.kind === "nullable") {
      return this.usesEnum(type.value);
    }
    return false;
  }
}

export function formatRustFloat(n: number): string {
  const text = String(n);
  return text.includes(".") || text.includes("e") || text.includes("E") ? text : `${text}.0`;
}

export function numericBoundCheck(
  kind: NumericKind,
  constraints: WireConstraints | undefined,
  valueExpr: string,
): BoundCheck | null {
  if (!constraints) return null;
  const isFloat = kind === "f64";
  const rawMin = constraints.minValue;
  const min = kind === "u64" ? (rawMin !== undefined && rawMin > 0 ? rawMin : undefined) : rawMin;
  const max = constraints.maxValue;
  if (min === undefined && max === undefined) return null;
  const fmtVal = (n: number): string => (isFloat ? formatRustFloat(n) : String(n));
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

/**
 * The bound check a model field at `target` needs. Optional or nullable values are checked as the
 * `value` bound by `if let Some(...)`, whose pattern is `Some(Some(value))` for an optional nullable.
 */
export function fieldBoundCheck(
  field: Field,
  target: string,
): { check: BoundCheck; somePattern: string | null } | null {
  if (isElidedLiteral(field) || !field.constraints) return null;
  let inner = field.type;
  let nullable = false;
  if (inner.kind === "nullable") {
    nullable = true;
    inner = inner.value;
  }
  let kind: NumericKind;
  if (inner.kind === "integer") {
    kind = inner.unsigned ? "u64" : "i64";
  } else if (inner.kind === "float") {
    kind = "f64";
  } else {
    return null;
  }
  const wrapped = field.optional || nullable;
  const check = numericBoundCheck(kind, field.constraints, wrapped ? "value" : target);
  if (!check) return null;
  const somePattern = !wrapped ? null : field.optional && nullable ? "Some(Some(value))" : "Some(value)";
  return { check, somePattern };
}
