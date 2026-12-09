// Copyright (c) Microsoft. All rights reserved.

import { code, For, List, type Children } from "@alloy-js/core";
import * as cs from "@alloy-js/csharp";
import {
  getFormat, getMaxItems, getMaxLength, getMaxValueAsNumeric, getMaxValueExclusiveAsNumeric,
  getMinItems, getMinLength, getMinValueAsNumeric, getMinValueExclusiveAsNumeric, getPattern,
  isArrayModelType, isNeverType, isTemplateDeclaration,
  type Model, type ModelProperty, type Program, type Type,
} from "@typespec/compiler";
import { useTsp } from "@typespec/emitter-framework";
import { getExtensions, getJsonSchema, getUniqueItems } from "@typespec/json-schema";

// C# verbatim strings preserve regex escapes and non-ASCII wire names.
const quote = (value: string) => `@"${value.replaceAll('"', '""')}"`;
const indent = (value: string) => value.split("\n").map((line) => `    ${line}`).join("\n");
const error = (keyword: string, message: string, path = "path") =>
  `errors.Add((${path}, ${quote(keyword)}, ${quote(message)}));`;

function regex(pattern: string): string {
  // Translate the anchor and dot semantics that differ between ECMA-262 and .NET.
  let result = "";
  let inClass = false;
  for (let i = 0; i < pattern.length; i++) {
    const character = pattern[i];
    if (character === "\\") result += character + pattern[++i];
    else if (character === "[") { inClass = true; result += character; }
    else if (character === "]") { inClass = false; result += character; }
    else if (!inClass && character === "$") result += "\\z";
    else if (!inClass && character === ".") result += "[^\\r\\n\\u2028\\u2029]";
    else result += character;
  }
  return quote(result);
}

function object(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new Error("Expected an object in a validation extension.");
  }
  return value as Record<string, unknown>;
}

/**
 * Lower the specification's raw cross-member constraints at generation time.
 * No JSON Schema objects or interpreter are shipped in the validator.
 */
function extensionCondition(value: unknown, instance: string, prefix = "if"): string {
  const conditions: string[] = [];
  for (const [key, constraint] of Object.entries(object(value))) {
    switch (key) {
      case "description": break;
      case "const":
        if (constraint !== null) throw new Error("Only null constants are supported in validation extensions.");
        conditions.push(`${instance}.ValueKind == JsonValueKind.Null`);
        break;
      case "enum":
        if (!Array.isArray(constraint) || !constraint.every((v) => typeof v === "string")) {
          throw new Error("Expected string enum values.");
        }
        conditions.push(`(${constraint.map((v) =>
          `(${instance}.ValueKind == JsonValueKind.String && ${instance}.GetString() == ${quote(v)})`).join(" || ")})`);
        break;
      case "type":
        if (constraint !== "object") throw new Error(`Unsupported extension type: ${constraint}`);
        conditions.push(`${instance}.ValueKind == JsonValueKind.Object`);
        break;
      case "required":
        if (!Array.isArray(constraint) || !constraint.every((v) => typeof v === "string")) {
          throw new Error("Expected required property names.");
        }
        conditions.push(`(${instance}.ValueKind != JsonValueKind.Object || (${constraint.map((v) =>
          `${instance}.TryGetProperty(${quote(v)}, out _)`).join(" && ")}))`);
        break;
      case "properties": {
        let index = 0;
        for (const [name, property] of Object.entries(object(constraint))) {
          const suffix = `${prefix}_${index++}`;
          const local = `condition_${suffix}`;
          conditions.push(`(${instance}.ValueKind != JsonValueKind.Object || !${instance}.TryGetProperty(${quote(name)}, out var ${local}) || (${extensionCondition(property, local, suffix)}))`);
        }
        break;
      }
      default: throw new Error(`Unsupported validation extension keyword: ${key}`);
    }
  }
  return conditions.join(" && ") || "true";
}

function constraints(program: Program, type: Type): string[] {
  const checks: string[] = [];
  const check = (condition: string, keyword: string, message: string) =>
    checks.push(`if (${condition}) ${error(keyword, message)}`);
  const pattern = getPattern(program, type);
  if (pattern !== undefined) {
    check(`value.ValueKind == JsonValueKind.String && !MatchesPattern(value.GetString()!, ${regex(pattern)})`,
      "pattern", "String does not match the required pattern.");
  }
  for (const [getter, operator, keyword] of [
    [getMinLength, "<", "minLength"], [getMaxLength, ">", "maxLength"],
  ] as const) {
    const limit = getter(program, type);
    if (limit !== undefined) check(`value.ValueKind == JsonValueKind.String && value.GetString()!.EnumerateRunes().Count() ${operator} ${limit}`,
      keyword, `String violates ${keyword} ${limit}.`);
  }
  for (const [getter, operator, keyword] of [
    [getMinItems, "<", "minItems"], [getMaxItems, ">", "maxItems"],
  ] as const) {
    const limit = getter(program, type);
    if (limit !== undefined) check(`value.ValueKind == JsonValueKind.Array && value.GetArrayLength() ${operator} ${limit}`,
      keyword, `Array violates ${keyword} ${limit}.`);
  }
  for (const [getter, operator, keyword] of [
    [getMinValueAsNumeric, "<", "minimum"], [getMaxValueAsNumeric, ">", "maximum"],
    [getMinValueExclusiveAsNumeric, "<=", "exclusiveMinimum"], [getMaxValueExclusiveAsNumeric, ">=", "exclusiveMaximum"],
  ] as const) {
    const limit = getter(program, type);
    if (limit !== undefined) check(`value.ValueKind == JsonValueKind.Number && CompareNumber(value, ${quote(String(limit))}) ${operator} 0`,
      keyword, `Number violates ${keyword} ${limit}.`);
  }
  if (getUniqueItems(program, type)) {
    check("value.ValueKind == JsonValueKind.Array && !HasUniqueItems(value)", "uniqueItems", "Array items must be unique.");
  }
  const format = getFormat(program, type);
  if (format && format !== "date-time") throw new Error(`Unsupported validation format: ${format}`);
  if (format === "date-time") {
    check("value.ValueKind == JsonValueKind.String && !IsDateTime(value.GetString()!)", "format", "Expected an RFC 3339 date-time.");
  }
  return checks;
}

function validators(program: Program) {
  const namespace = program.getGlobalNamespaceType().namespaces.get("AgentHooks");
  if (!namespace) throw new Error("Missing AgentHooks namespace.");
  const methods = new Map<Type, { name: string; body: string }>();
  const names = new Set<string>();
  function visit(type: Type, hint: string): string {
    if (type.kind === "UnionVariant") return visit(type.type, hint);
    if (type.kind === "ModelProperty" && constraints(program, type).length === 0 && getExtensions(program, type).length === 0) {
      return visit(type.type, "name" in type.type && typeof type.type.name === "string" && type.type.name ? type.type.name : hint);
    }
    const existing = methods.get(type);
    if (existing) return existing.name;
    const base = `Validate${hint.replace(/[^a-zA-Z0-9]/g, "")}`;
    let name = base;
    for (let i = 2; names.has(name); i++) name = `${base}${i}`;
    names.add(name);
    const method = { name, body: "" };
    methods.set(type, method);
    const lines: string[] = [];
    const call = (target: Type, targetHint: string, instance = "value", path = "path", errors = "errors") =>
      `${visit(target, targetHint)}(${instance}, ${path}, ${errors});`;
    const kind = (expected: string) =>
      lines.push(`if (value.ValueKind != JsonValueKind.${expected})\n{\n${indent(error("type", `Expected ${expected.toLowerCase()}.`) + "\nreturn;")}\n}`);
    switch (type.kind) {
      case "ModelProperty":
        lines.push(call(type.type, type.type.kind === "Model" && type.type.name ? type.type.name : hint + "Value"));
        break;
      case "Model":
        if (isArrayModelType(program, type)) {
          kind("Array");
          lines.push(`var index = 0;\nforeach (var item in value.EnumerateArray())\n{\n${indent(call(type.indexer!.value, hint + "Item", "item", 'path + "/" + index.ToString(System.Globalization.CultureInfo.InvariantCulture)') + "\nindex++;")}\n}`);
        } else {
          kind("Object");
          const properties = new Map<string, ModelProperty>();
          for (let model: Model | undefined = type; model; model = model.baseModel) {
            for (const [key, property] of model.properties) if (!properties.has(key)) properties.set(key, property);
          }
          let i = 0;
          if ([...properties.values()].some((property) => !property.optional)) {
            lines.push("var missing = new List<string>();");
          }
          for (const [key, property] of properties) {
            const local = `property${i++}`;
            lines.push(`if (value.TryGetProperty(${quote(key)}, out var ${local}))\n{\n${indent(call(property, hint + key, local, `path + ${quote("/" + key.replaceAll("~", "~0").replaceAll("/", "~1"))}`))}\n}` +
              (property.optional ? "" : `\nelse\n{\n${indent(`missing.Add(${quote(key)});`)}\n}`));
          }
          if ([...properties.values()].some((property) => !property.optional)) {
            lines.push('if (missing.Count > 0) errors.Add((path, "required", "Required properties missing: " + string.Join(", ", missing)));');
          }
          if (type.indexer) {
            const body = isNeverType(type.indexer.value)
              ? error("not", "Unexpected property.", "PropertyPath(path, property.Name)")
              : call(type.indexer.value, hint + "AdditionalValue", "property.Value", "PropertyPath(path, property.Name)");
            const known = [...properties.keys()].map((key) => `property.Name != ${quote(key)}`).join(" && ");
            lines.push(`foreach (var property in value.EnumerateObject())\n{\n${indent(known ? `if (${known})\n{\n${indent(body)}\n}` : body)}\n}`);
          }
        }
        break;
      case "Union": {
        const branches = [...type.variants.values()];
        lines.push("var branchErrors = new List<(string Pointer, string Keyword, string Message)>();");
        for (const [index, variant] of branches.entries()) {
          lines.push(`var branch${index} = new List<(string Pointer, string Keyword, string Message)>();\n${call(variant.type, hint + "Variant" + index, "value", "path", `branch${index}`)}\nif (branch${index}.Count == 0) return;\nbranchErrors.AddRange(branch${index});`);
        }
        lines.push(error("anyOf", "Value does not match any permitted variant."), "errors.AddRange(branchErrors);");
        break;
      }
      case "Enum":
        lines.push(`if (!(${[...type.members.values()].map((member) => {
          const value = member.value ?? member.name;
          if (typeof value !== "string") throw new Error("Unsupported numeric enum.");
          return `(value.ValueKind == JsonValueKind.String && value.GetString() == ${quote(value)})`;
        }).join(" || ")})) ${error("enum", "Value is not a permitted enum member.")}`);
        break;
      case "EnumMember":
      case "String":
      case "Boolean": {
        const value = type.kind === "EnumMember" ? type.value ?? type.name : type.value;
        const condition = typeof value === "string" ? `value.ValueKind == JsonValueKind.String && value.GetString() == ${quote(value)}`
          : typeof value === "boolean" ? `value.ValueKind == JsonValueKind.${value ? "True" : "False"}`
          : `value.ValueKind == JsonValueKind.Number && CompareNumber(value, ${quote(String(value))}) == 0`;
        lines.push(`if (!(${condition})) ${error("const", "Value does not match the required literal.")}`);
        break;
      }
      case "Number":
        lines.push(`if (value.ValueKind != JsonValueKind.Number || CompareNumber(value, ${quote(type.numericValue.toString())}) != 0) ${error("const", "Value does not match the required literal.")}`);
        break;
      case "Intrinsic":
        if (type.name === "null") kind("Null");
        else if (type.name !== "unknown") throw new Error(`Unsupported validation intrinsic: ${type.name}`);
        break;
      case "Scalar":
        if (type.baseScalar) {
          lines.push(call(type.baseScalar, type.baseScalar.name));
        } else {
          switch (type.name) {
            case "string": kind("String"); break;
            case "boolean":
              lines.push(`if (value.ValueKind is not (JsonValueKind.True or JsonValueKind.False)) ${error("type", "Expected boolean.")}`);
              break;
            case "numeric": kind("Number"); break;
            case "utcDateTime":
            case "offsetDateTime":
              kind("String");
              lines.push(`if (!IsDateTime(value.GetString()!)) ${error("format", "Expected an RFC 3339 date-time.")}`);
              break;
            default: throw new Error(`Unsupported validation scalar: ${type.name}`);
          }
        }
        if (type.name === "integer" && type.namespace?.name === "TypeSpec") {
          lines.push(`if (value.ValueKind == JsonValueKind.Number && !IsInteger(value)) ${error("type", "Expected integer.")}`);
        }
        break;
      default: throw new Error(`Unsupported validation type: ${type.kind}`);
    }
    lines.push(...constraints(program, type));
    for (const extension of getExtensions(program, type)) {
      if (extension.key === "propertyNames") {
        const constraint = object(extension.value);
        if (Object.keys(constraint).length !== 1 || typeof constraint.pattern !== "string") {
          throw new Error("Only propertyNames.pattern is supported.");
        }
        lines.push(`if (value.ValueKind == JsonValueKind.Object)\n{\n${indent(`foreach (var property in value.EnumerateObject())\n{\n${indent(`if (!MatchesPattern(property.Name, ${regex(constraint.pattern)})) ${error("propertyNames", "Property name does not match the required pattern.")}`)}\n}`)}\n}`);
      } else if (extension.key === "allOf" && Array.isArray(extension.value)) {
        for (const item of extension.value) {
          const constraint = object(item);
          if (!("if" in constraint) || !("then" in constraint) ||
            Object.keys(constraint).some((key) => !["if", "then", "description"].includes(key))) {
            throw new Error("Only allOf if/then validation extensions are supported.");
          }
          lines.push(`{\n${indent(`if ((${extensionCondition(constraint.if, "value")}) && !(${extensionCondition(constraint.then, "value", "then")})) ${error("allOf", "Cross-member constraint is not satisfied.")}`)}\n}`);
        }
      } else {
        throw new Error(`Unsupported validation extension: ${extension.key}`);
      }
    }
    method.body = lines.join("\n");
    return name;
  }
  const roots = [...namespace.models.values(), ...namespace.enums.values(), ...namespace.unions.values()]
    .filter((type) => getJsonSchema(program, type) && !isTemplateDeclaration(type))
    .map((type) => {
      if (!type.name) throw new Error("Missing validation root name.");
      return { name: type.name, method: visit(type, type.name) };
    });
  return { roots, methods: [...methods.values()] };
}

export function GeneratedValidation(): Children {
  const { program } = useTsp();
  const { roots, methods } = validators(program);
  return <cs.Namespace name="AgentHooks">
    <cs.SourceFile path="Validators.g.cs"
      header={"// Copyright (c) Microsoft. All rights reserved.\n\n// <auto-generated />\n// Generated from spec/draft/schema/src/. Do not edit by hand."}
      using={["System", "System.Collections.Generic", "System.Linq", "System.Text", "System.Text.Json"]}>
      {"#nullable enable"}<hbr /><hbr />
      <cs.ClassDeclaration internal static partial name="Schemas">
        <List doubleHardline>
          <cs.Method private static name="ValidateGenerated"
            parameters={[
              { name: "value", type: "JsonElement" }, { name: "schema", type: "string" },
              { name: "errors", type: "List<(string Pointer, string Keyword, string Message)>" },
            ]}>
            {code`switch (schema)
            {
                ${roots.map((root) => `case ${quote(root.name)}: ${root.method}(value, "", errors); break;`).join("\n")}
                default: throw new InvalidOperationException($"Missing generated validator: {schema}.");
            }`}
          </cs.Method>
          <For each={methods} doubleHardline>
            {(method) => <cs.Method private static name={method.name}
              parameters={[
                { name: "value", type: "JsonElement" }, { name: "path", type: "string" },
                { name: "errors", type: "List<(string Pointer, string Keyword, string Message)>" },
              ]}>{method.body}</cs.Method>}
          </For>
        </List>
      </cs.ClassDeclaration>
    </cs.SourceFile>
  </cs.Namespace>;
}
