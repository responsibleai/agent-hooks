// Copyright (c) Microsoft. All rights reserved.

import { For, List, type Children } from "@alloy-js/core";
import {
  ConstDeclaration,
  ElseClause,
  EnumDeclaration,
  EnumVariant,
  Field,
  ForExpression,
  FunctionDeclaration,
  IfExpression,
  ImplBlock,
  LetStatement,
  MatchArm,
  MatchExpression,
  StructDeclaration,
  TraitDeclaration,
} from "@alloy-js/rust";
import { ArrayExpression, FittedMatchArm, HuggedCall } from "./alloy-gaps.js";
import { DisplayImpl, Match, StructLiteral } from "./common.js";
import type { WireType } from "./contract.js";
import type { ModelDecl, RustContracts, UnionDecl } from "./context.js";
import { compilePattern, emitRustPatternFn } from "./pattern-compiler.js";
import { fail, ordered, rustString, rustUseList, typeName } from "./rust-syntax.js";
import { modelValidator, unionValidator, validateFnName } from "./validators.js";

const POINTER_HELPERS = `fn escape_pointer_segment(segment: &str) -> String {
    if !segment.contains('~') && !segment.contains('/') {
        return segment.to_owned();
    }
    let mut out = String::with_capacity(segment.len());
    for ch in segment.chars() {
        match ch {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_pointer_segment(segment: &str) -> Option<String> {
    let mut out = String::with_capacity(segment.len());
    let mut chars = segment.chars();
    while let Some(ch) = chars.next() {
        if ch == '~' {
            match chars.next() {
                Some('0') => out.push('~'),
                Some('1') => out.push('/'),
                _ => return None,
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn child_pointer(parent: &str, key: &str) -> String {
    format!("{parent}/{}", escape_pointer_segment(key))
}

fn is_rfc6901_index(segment: &str) -> bool {
    segment == "0"
        || (!segment.is_empty()
            && segment.as_bytes()[0] != b'0'
            && segment.bytes().all(|b| b.is_ascii_digit()))
}`;

const SANITIZE_POINTER_BODY = `let Some(rest) = pointer.strip_prefix('/') else {
    return String::new();
};
let mut current = Vec::new();
expand_node(root_schema_node(root), &mut current);
let mut sanitized = String::new();
for raw_segment in rest.split('/') {
    let Some(segment) = unescape_pointer_segment(raw_segment) else {
        break;
    };
    let mut next = Vec::new();
    for &node in &current {
        if let Some(child) = step_property(node, &segment) {
            expand_node(child, &mut next);
        }
    }
    if !next.is_empty() {
        sanitized.push('/');
        sanitized.push_str(&escape_pointer_segment(&segment));
        current = next;
        continue;
    }
    if is_rfc6901_index(&segment) {
        for &node in &current {
            if let Some(elem) = step_array(node) {
                expand_node(elem, &mut next);
            }
        }
        if !next.is_empty() {
            sanitized.push('/');
            sanitized.push_str(&segment);
            current = next;
            continue;
        }
    }
    break;
}
sanitized`;

/** `ValidationError`, `WireJsonError`, `SchemaRoot`, and the `ValidateWire` trait. */
function publicTypes(roots: readonly string[]): Children {
  const formatter = { name: "formatter", type: "&mut fmt::Formatter<'_>" };
  const variant = (root: string) => `Self::${typeName(root)}`;
  return (
    <List doubleHardline>
      <StructDeclaration
        name="ValidationError"
        doc="A payload-free schema validation finding."
        kind="struct"
        pub
        derives={["Clone", "Debug", "Eq", "PartialEq"]}
      >
        <List comma hardline enderPunctuation>
          <Field name="pointer" type="String" pub />
          <Field name="code" type="&'static str" pub />
        </List>
      </StructDeclaration>
      <DisplayImpl type="ValidationError">{'write!(formatter, "{}: {}", self.pointer, self.code)'}</DisplayImpl>
      <ImplBlock type="ValidationError" trait="std::error::Error" />
      <EnumDeclaration
        name="WireJsonError"
        doc="Error returned by checked `ValidateWire::from_wire_json` and `ValidateWire::to_wire_json`."
        pub
        derives={["Clone", "Debug", "Eq", "PartialEq"]}
      >
        <List comma hardline enderPunctuation>
          <EnumVariant name="InvalidWire" tuple={["Vec<ValidationError>"]} />
          <EnumVariant name="Codec" tuple={["WireError"]} />
        </List>
      </EnumDeclaration>
      <ImplBlock type="WireJsonError" trait="fmt::Display">
        <FunctionDeclaration name="fmt" receiver="&self" parameters={[formatter]} returnType="fmt::Result">
          <MatchExpression expression="self">
            <List hardline>
              <MatchArm pattern="Self::InvalidWire(errors)">
                <List hardline>
                  <ForExpression pattern="(idx, err)" iterator="errors.iter().enumerate()">
                    <List hardline>
                      <IfExpression condition="idx > 0">{'formatter.write_str("; ")?;'}</IfExpression>
                      {'write!(formatter, "{err}")?;'}
                    </List>
                  </ForExpression>
                  {"Ok(())"}
                </List>
              </MatchArm>
              <MatchArm pattern="Self::Codec(err)">fmt::Display::fmt(err, formatter)</MatchArm>
            </List>
          </MatchExpression>
        </FunctionDeclaration>
      </ImplBlock>
      <ImplBlock type="WireJsonError" trait="std::error::Error" />
      <EnumDeclaration
        name="SchemaRoot"
        doc="Public JSON Schema root identifiers for wire validation and pointer sanitization."
        pub
        derives={["Clone", "Copy", "Debug", "Eq", "Hash", "PartialEq"]}
      >
        <For each={roots} comma hardline enderPunctuation>
          {(root) => <EnumVariant name={typeName(root)} />}
        </For>
      </EnumDeclaration>
      <ImplBlock type="SchemaRoot">
        <List doubleHardline>
          <ConstDeclaration pub name="ALL" type="&'static [Self]">
            &<ArrayExpression items={roots.map(variant)} />
          </ConstDeclaration>
          <FunctionDeclaration pub const name="as_str" receiver="&self" returnType="&'static str">
            <Match expression="self" arms={roots.map((root) => [variant(root), rustString(root)])} />
          </FunctionDeclaration>
          <FunctionDeclaration
            pub
            name="from_name"
            parameters={[{ name: "name", type: "&str" }]}
            returnType="Option<Self>"
          >
            <Match expression="name" arms={roots.map((root) => [rustString(root), `Some(${variant(root)})`])}>
              <MatchArm pattern="_">None</MatchArm>
            </Match>
          </FunctionDeclaration>
        </List>
      </ImplBlock>
      <TraitDeclaration
        name="ValidateWire"
        doc={
          "Associates a generated schema-root contract type with full wire validation\n" +
          "and checked JSON parsing and serialization."
        }
        pub
        supertraits={["Sized", "Serialize", "DeserializeOwned"]}
      >
        <List doubleHardline>
          <ConstDeclaration name="SCHEMA_ROOT" type="SchemaRoot" />
          <FunctionDeclaration
            name="validate_wire"
            parameters={[{ name: "raw_json", type: "&str" }]}
            returnType="Result<(), Vec<ValidationError>>"
          >
            validate_wire_json(Self::SCHEMA_ROOT, raw_json)
          </FunctionDeclaration>
          <FunctionDeclaration
            name="from_wire_json"
            doc="Validates `raw_json` against the full TypeSpec schema before decoding."
            parameters={[{ name: "raw_json", type: "&str" }]}
            returnType="Result<Self, WireJsonError>"
          >
            {[
              "Self::validate_wire(raw_json).map_err(WireJsonError::InvalidWire)?;",
              "serde_json::from_str(raw_json)",
              '    .map_err(|_| WireJsonError::Codec(WireError("invalid wire contract JSON")))',
            ].join("\n")}
          </FunctionDeclaration>
          <FunctionDeclaration
            name="to_wire_json"
            doc="Serializes `self` and validates the emitted JSON against the full TypeSpec schema."
            receiver="&self"
            returnType="Result<String, WireJsonError>"
          >
            {[
              "let json = serde_json::to_string(self)",
              '    .map_err(|_| WireJsonError::Codec(WireError("invalid wire contract value")))?;',
              "Self::validate_wire(&json).map_err(WireJsonError::InvalidWire)?;",
              "Ok(json)",
            ].join("\n")}
          </FunctionDeclaration>
        </List>
      </TraitDeclaration>
    </List>
  );
}

/** `ValidationError { pointer: <pointer>, code: <code> }` */
function ValidationErrorLiteral(props: { pointer: string; code: string }): Children {
  return (
    <StructLiteral
      type="ValidationError"
      fields={[["pointer", props.pointer], props.code === "code" ? ["code"] : ["code", props.code]]}
    />
  );
}

/** `errors.push(ValidationError { pointer: <pointer>, code: "<code>" });` */
function PushError(props: { pointer: string; code: string }): Children {
  return (
    <>
      <HuggedCall target="errors.push">
        <ValidationErrorLiteral pointer={props.pointer} code={rustString(props.code)} />
      </HuggedCall>
      ;
    </>
  );
}

/** `return Err(vec![ValidationError { pointer: String::new(), code }]);` */
function ReturnRootError(props: { code: string }): Children {
  return (
    <>
      {"return "}
      <HuggedCall target="Err(vec!" open="[" close="])">
        <ValidationErrorLiteral pointer="String::new()" code={props.code} />
      </HuggedCall>
      ;
    </>
  );
}

/** `pub fn validate_wire_json(root, raw_json)`: parses, depth-checks, and dispatches to the root validator. */
function entryPoint(contracts: RustContracts, roots: readonly string[]): Children {
  return (
    <FunctionDeclaration
      pub
      name="validate_wire_json"
      doc="Validates raw wire JSON against the full TypeSpec schema for `root`."
      parameters={[
        { name: "root", type: "SchemaRoot" },
        { name: "raw_json", type: "&str" },
      ]}
      returnType="Result<(), Vec<ValidationError>>"
    >
      <List hardline>
        <LetStatement
          name="raw"
          type="Box<RawValue>"
          initializer={
            <MatchExpression expression="serde_json::from_str(raw_json)">
              <List hardline>
                <MatchArm pattern="Ok(raw)">raw</MatchArm>
                <MatchArm pattern="Err(_)" block>
                  <ReturnRootError code={rustString("json_syntax")} />
                </MatchArm>
              </List>
            </MatchExpression>
          }
        />
        <IfExpression condition="let Err(code) = check_json_detailed(raw.get(), MAX_JSON_DEPTH)">
          <ReturnRootError code="code" />
        </IfExpression>
        {"let mut errors = Vec::new();"}
        <MatchExpression expression="root">
          <For each={roots} hardline>
            {(root) => {
              const entry = contracts.get(root);
              const pattern = `SchemaRoot::${typeName(root)}`;
              if (entry.type.kind !== "enum") {
                return (
                  <FittedMatchArm pattern={pattern}>{`${validateFnName(root)}(&raw, "", &mut errors)`}</FittedMatchArm>
                );
              }
              return (
                <MatchArm pattern={pattern} block>
                  <IfExpression condition="let Ok(text) = String::decode(&raw)">
                    <IfExpression condition={`${entry.name}::from_wire(&text).is_none()`}>
                      <PushError pointer="String::new()" code="enum" />
                    </IfExpression>
                  </IfExpression>
                  <ElseClause>
                    <PushError pointer="String::new()" code="type" />
                  </ElseClause>
                </MatchArm>
              );
            }}
          </For>
        </MatchExpression>
        <>
          <IfExpression condition="errors.is_empty()">Ok(())</IfExpression>
          <ElseClause>
            <List hardline>
              <ForExpression name="error" iterator="&mut errors">
                error.pointer = sanitize_pointer(root, &error.pointer);
              </ForExpression>
              {"Err(errors)"}
            </List>
          </ElseClause>
        </>
      </List>
    </FunctionDeclaration>
  );
}

/** The schema graph `sanitize_pointer` walks to keep only schema-declared pointer segments. */
function sanitizer(contracts: RustContracts, roots: readonly string[], models: ModelDecl[], unions: UnionDecl[]) {
  const arrayNodes = new Map<string, { variant: string; elemNode: string }>();
  const nodeForType = (type: WireType): string => {
    if (type.kind === "nullable") return nodeForType(type.value);
    if (type.kind === "ref") {
      const decl = contracts.get(type.name).type;
      if (decl.kind === "model" || decl.kind === "union") return typeName(decl.name);
      if (decl.kind === "alias") return nodeForType(decl.type);
      return "Leaf";
    }
    if (type.kind === "array") {
      const elemNode = nodeForType(type.value);
      const key = `ArrayOf${elemNode}`;
      let entry = arrayNodes.get(key);
      if (!entry) {
        entry = { variant: typeName(key), elemNode };
        arrayNodes.set(key, entry);
      }
      return entry.variant;
    }
    // Opaque maps (`record`), `json` (`unknown`), and primitives stop traversal!
    return "Leaf";
  };

  // Resolve every step target before rendering; resolving discovers the array nodes.
  const propertySteps = models.flatMap((model) => {
    const from = `SchemaNode::${typeName(model.name)}`;
    return [
      ...model.fields.map((field) => ({ from, key: field.wireName, to: nodeForType(field.type) })),
      ...ordered(model.prohibitedKeys, (key) => key).map((key) => ({ from, key, to: "Leaf" })),
    ];
  });
  const arrays = ordered([...arrayNodes.values()], (entry) => entry.variant);
  const nodes = [
    "Leaf",
    ...ordered(
      [...models.map((m) => typeName(m.name)), ...unions.map((u) => typeName(u.name)), ...arrays.map((a) => a.variant)],
      (name) => name,
    ),
  ];
  const node = { name: "node", type: "SchemaNode" };

  return (
    <List doubleHardline>
      <EnumDeclaration name="SchemaNode" derives={["Clone", "Copy", "Eq", "PartialEq"]}>
        <For each={nodes} comma hardline enderPunctuation>
          {(name) => <EnumVariant name={name} />}
        </For>
      </EnumDeclaration>
      <FunctionDeclaration
        name="root_schema_node"
        parameters={[{ name: "root", type: "SchemaRoot" }]}
        returnType="SchemaNode"
      >
        <Match
          expression="root"
          arms={roots.map((root) => {
            const kind = contracts.get(root).type.kind;
            const target = kind === "model" || kind === "union" ? typeName(root) : "Leaf";
            return [`SchemaRoot::${typeName(root)}`, `SchemaNode::${target}`];
          })}
        />
      </FunctionDeclaration>
      <FunctionDeclaration name="expand_node" parameters={[node, { name: "out", type: "&mut Vec<SchemaNode>" }]}>
        <MatchExpression expression="node">
          <List hardline>
            <For each={unions} hardline>
              {(union) => (
                <MatchArm pattern={`SchemaNode::${typeName(union.name)}`} block>
                  <For each={union.variants} hardline>
                    {(variant) => {
                      if (variant.kind !== "ref") fail("expected model ref in union");
                      return `expand_node(SchemaNode::${typeName(variant.name)}, out);`;
                    }}
                  </For>
                </MatchArm>
              )}
            </For>
            <MatchArm pattern="other" block>
              <IfExpression condition="!out.contains(&other)">out.push(other);</IfExpression>
            </MatchArm>
          </List>
        </MatchExpression>
      </FunctionDeclaration>
      <FunctionDeclaration
        name="step_property"
        parameters={[node, { name: "key", type: "&str" }]}
        returnType="Option<SchemaNode>"
      >
        <Match
          expression="(node, key)"
          arms={propertySteps.map((step) => [
            `(${step.from}, ${rustString(step.key)})`,
            `Some(SchemaNode::${step.to})`,
          ])}
        >
          <MatchArm pattern="_">None</MatchArm>
        </Match>
      </FunctionDeclaration>
      <FunctionDeclaration name="step_array" parameters={[node]} returnType="Option<SchemaNode>">
        <Match
          expression="node"
          arms={arrays.map((entry) => [`SchemaNode::${entry.variant}`, `Some(SchemaNode::${entry.elemNode})`])}
        >
          <MatchArm pattern="_">None</MatchArm>
        </Match>
      </FunctionDeclaration>
      <FunctionDeclaration
        pub
        name="sanitize_pointer"
        doc={
          "Restricts a JSON Pointer to schema-declared property names and array\n" +
          "indices along the TypeSpec schema graph for `root`, stopping at the first\n" +
          "opaque map, `unknown` value, primitive, or undeclared key."
        }
        parameters={[
          { name: "root", type: "SchemaRoot" },
          { name: "pointer", type: "&str" },
        ]}
        returnType="String"
      >
        {SANITIZE_POINTER_BODY}
      </FunctionDeclaration>
    </List>
  );
}

/** `validate.rs`: full JSON Schema validation and pointer sanitization for every schema root. */
export function ValidateFile(props: { contracts: RustContracts }): Children {
  const { contracts } = props;
  const roots = ordered(contracts.graph.roots, (root) => root);
  const models = contracts.declarations("model");
  const unions = contracts.declarations("union");

  // Build the validators first so every pattern they match is registered before the matchers are emitted.
  const validators = [
    ...models.map((model) => modelValidator(contracts, model)),
    ...unions.map((union) => unionValidator(union)),
  ];
  const patternFns = contracts.patterns().map(({ pattern, fnName, shared }) => {
    const code = emitRustPatternFn(fnName, compilePattern(pattern));
    return shared ? `pub(super) ${code}` : code;
  });

  const uses = (text: string) => validators.some((fn) => fn.includes(text));
  const wireImports = ["check_json_detailed", "Object", "Wire", "WireError", "MAX_JSON_DEPTH"];
  if (uses("compare_json_numbers")) wireImports.push("compare_json_numbers");
  if (uses("is_json_number(")) wireImports.push("is_json_number");
  if (uses("is_json_integer")) wireImports.push("is_json_integer");
  if (uses("is_valid_rfc3339_datetime")) wireImports.push("is_valid_rfc3339_datetime");
  const rootKinds = roots.map((root) => contracts.get(root).type.kind);
  const imports = [rustUseList("use super::super::wire::", wireImports)];
  if (rootKinds.includes("enum") || uses("::from_wire(")) imports.push("use super::enums::*;");
  if (rootKinds.includes("model") || rootKinds.includes("union")) imports.push("use super::models::*;");
  imports.push("use serde::de::DeserializeOwned;", "use serde::Serialize;", "use serde_json::value::RawValue;");
  if (uses("Ordering::")) imports.push("use std::cmp::Ordering;");
  if (uses("HashSet::new()")) imports.push("use std::collections::HashSet;");
  imports.push("use std::fmt;");

  return (
    <List doubleHardline>
      {contracts.fileHeader()}
      {imports.join("\n")}
      {publicTypes(roots)}
      <For each={roots} doubleHardline>
        {(root) => (
          <ImplBlock type={contracts.get(root).name} trait="ValidateWire">
            <ConstDeclaration name="SCHEMA_ROOT" type="SchemaRoot">{`SchemaRoot::${typeName(root)}`}</ConstDeclaration>
          </ImplBlock>
        )}
      </For>
      {entryPoint(contracts, roots)}
      {POINTER_HELPERS}
      <For each={[...patternFns, ...validators]} doubleHardline>
        {(code) => code}
      </For>
      {sanitizer(contracts, roots, models, unions)}
    </List>
  );
}
