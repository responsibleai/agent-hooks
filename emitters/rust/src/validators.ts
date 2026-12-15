// Copyright (c) Microsoft. All rights reserved.

// The bodies of the generated `validate.rs` validators. They are deeply nested, statement-level Rust that
// mirrors the JSON Schema checks one to one, so they stay as indented text lines.

import type { WireConstraints, WireType } from "./contract.js";
import type { ModelDecl, RustContracts, UnionDecl } from "./context.js";
import { fail, fieldName, mergeConstraints, ordered, rustString } from "./rust-syntax.js";

export function validateFnName(declName: string): string {
  return `validate_${fieldName(declName)}`;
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

function checkType(
  contracts: RustContracts,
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
      ...checkType(contracts, type.value, constraints, rawVar, pathVar, `${indent}    `, depth + 1),
      `${indent}}`,
    );
    return lines;
  }

  if (type.kind === "ref") {
    const { type: decl } = contracts.get(type.name);
    if (decl.kind === "alias") {
      const merged = mergeConstraints(constraints, decl.constraints);
      if (decl.type.kind === "record" && decl.keyPattern) {
        const patFn = contracts.patternFn(decl.keyPattern);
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
                ...checkType(contracts, decl.type.value, undefined, "v", pathVar, `${indent}        `, depth + 1),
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
      return checkType(contracts, decl.type, merged, rawVar, pathVar, indent, depth);
    }
    if (decl.kind === "enum") {
      lines.push(
        `${indent}if let Ok(text) = String::decode(${rawVar}) {`,
        ...(!decl.open
          ? [
              `${indent}    if ${contracts.get(decl.name).name}::from_wire(&text).is_none() {`,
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
    lines.push(`${indent}${validateFnName(decl.name)}(${rawVar}, ${pathRef}, errors);`);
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
        const patFn = contracts.patternFn(constraints.pattern);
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
              ...checkType(contracts, type.value, undefined, "v", pathVar, `${indent}        `, depth + 1),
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
        ...checkType(contracts, type.value, undefined, "item", "item_path", `${indent}        `, depth + 1),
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

/** `fn validate_<model>(raw, path, errors)`: checks one model object against its schema. */
export function modelValidator(contracts: RustContracts, model: ModelDecl): string {
  const fnName = validateFnName(model.name);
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
    const checkLines = checkType(contracts, field.type, field.constraints, "val", "field_path", "        ", 0);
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
      ...checkType(contracts, model.additional, undefined, "val", "field_path", "            ", 0),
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
  return body.join("\n");
}

/** `fn validate_<union>(raw, path, errors)`: dispatches on the discriminator to the variant validator. */
export function unionValidator(union: UnionDecl): string {
  const fnName = validateFnName(union.name);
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
    body.push(`        None => ${validateFnName(defaultBranch.variant)}(raw, path, errors),`);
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
        `            ${rustString(String(v.value))} => ${validateFnName(v.variant)}(raw, path, errors),`,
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
        matchArm("                ", rustString(String(v.value)), `${validateFnName(v.variant)}(raw, path, errors)`),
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
  return body.join("\n");
}
