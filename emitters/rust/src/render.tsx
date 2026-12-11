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
  Field,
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
  type HookInterface,
  type Operation,
  type WireLiteral,
  type WireType,
} from "./inspect.js";

type Model = Extract<Declaration, { kind: "model" }>;
type Union = Extract<Declaration, { kind: "union" }>;

const derives = ["Clone", "Debug"];
// Declaration names must agree with the checked identifiers used by the wire codecs.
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
  throw new Error(`Rust draft emitter: ${reason}`);
}

function ordered<T>(items: readonly T[], key: (item: T) => string): T[] {
  return [...items].sort((a, b) => (key(a) < key(b) ? -1 : key(a) > key(b) ? 1 : 0));
}

function claim(names: Set<string>, name: string, reason: string): string {
  if (names.has(name)) fail(reason);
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
  return text?.trimEnd()
    .split(/\r\n|[\n\r\u0085\u2028\u2029]/)
    .map((line) => line.trimEnd().replace(
      /[\x00-\x08\x0b\x0c\x0e-\x1f\u202a-\u202e\u2066-\u2069]/g,
      (control) => `\\u{${control.charCodeAt(0).toString(16)}}`,
    ))
    .join("\n");
}

function literalName(value: WireLiteral): string {
  if (typeof value === "boolean") return value ? "LiteralTrue" : "LiteralFalse";
  if (typeof value !== "string") fail("unsupported wire literal");
  // Keep the draft's simple literal names readable. Use an injective fallback
  // for other spellings (including case variants of names like "allow").
  if (/^[a-z][a-z0-9]*(?:_[a-z][a-z0-9]*)*$/.test(value) &&
      !["true", "false", "self"].includes(value) && !value.startsWith("encoded")) {
    return `Literal${typeName(value)}`;
  }
  return `LiteralEncoded${[...value].map((c) => `X${c.codePointAt(0)!.toString(16)}`).join("")}Value`;
}

function list(prefix: string, items: readonly string[], suffix: string, width = 60): string {
  const contents = items.join(", ");
  const inline = prefix + contents + suffix;
  if (inline.length <= 100 && contents.length <= width) return inline;
  const indent = prefix.match(/^\s*/)?.[0] ?? "";
  return `${prefix}\n${items.map((item) => `${indent}    ${item},\n`).join("")}${indent}${suffix}`;
}

class Renderer {
  readonly #graph: ContractGraph;
  readonly #names = new Set(
    "WireError WireResult Wire Checked Json Integer Tag Object SCHEMA_ROOTS RawValue Entry BTreeMap HashMap HashSet Box Vec Option Some None Result Ok Err String Deserialize Deserializer Serialize Serializer SerializeMap MapAccess Visitor FromStr Send Sync Sized".split(" "),
  );
  readonly #declarations = new Map<string, { type: Declaration; name: string }>();
  readonly #literals = new Map<WireLiteral, string>();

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
    return this.#declarations.get(name) ?? fail("unknown graph declaration reference");
  }

  #type(type: WireType): string {
    switch (type.kind) {
      case "boolean": return "bool";
      case "string": return "String";
      case "integer": return "Integer";
      case "float": return "f64";
      case "json": return "Json";
      case "null": return "()";
      case "ref": return this.#get(type.name).name;
      case "array": return `Vec<${this.#type(type.value)}>`;
      case "record": return `BTreeMap<String, ${this.#type(type.value)}>`;
      case "nullable": return `Option<${this.#type(type.value)}>`;
      case "literal": {
        const existing = this.#literals.get(type.value);
        if (existing !== undefined) return existing;
        const name = claim(this.#names, literalName(type.value), "colliding Rust literal identifier");
        this.#literals.set(type.value, name);
        return name;
      }
      default: return fail("unsupported wire type");
    }
  }

  #model(model: Model, name: string): Children {
    const locals = new Set<string>(model.additional === null ? [] : ["additional"]);
    const keys = new Set<string>();
    const fields = ordered(model.fields, (field) => field.wireName).map((field) => {
      claim(keys, field.wireName, "duplicate model wire key");
      const id = claim(locals, fieldName(field.wireName), "colliding Rust field identifier");
      const key = rustString(field.wireName);
      const type = this.#type(field.type);
      return { id, key, type, optional: field.optional, doc: field.doc };
    });
    const prohibited = ordered(model.prohibitedKeys, (key) => key).map((key) =>
      rustString(claim(keys, key, "duplicate or declared prohibited model wire key")));
    const additional = model.additional === null ? null : this.#type(model.additional);
    const members = fields.map((field) => (
      <Field
        name={field.id}
        type={field.optional ? `Option<${field.type}>` : field.type}
        pub
        doc={doc(field.doc)}
      />
    ));
    if (additional !== null) {
      members.push(
        <Field
          name="additional"
          type={`BTreeMap<String, ${additional}>`}
          pub
          doc={prohibited.length === 0
            ? "Additional wire members, excluding the model's declared keys."
            : "Additional wire members, excluding the model's declared and prohibited keys."}
        />,
      );
    }
    const documentation = doc(model.doc);
    const declaration = members.length > 0
      ? <StructDeclaration name={name} doc={documentation} kind="struct" pub derives={derives}>
          {commaLines(members)}
        </StructDeclaration>
      // Preserve the braced form used by the codec even for long, empty models.
      : <RustDeclaration
          name={name}
          nameKind="struct"
          pub
          doc={documentation ? <DocComment>{documentation}</DocComment> : undefined}
          attributes={[<DeriveAttribute traits={derives} />]}
        >
          {"struct "}<Name />{" {}"}
        </RustDeclaration>;
    const object = fields.length === 0 ? "object" : "mut object";
    const result = [`impl ${name} {`, `    fn from_object(${object}: Object) -> WireResult<Self> {`];
    if (prohibited.length !== 0) {
      result.push(list("        object.check_additional(Some(&[", prohibited, "]))?;"));
    }
    if (additional === null) {
      if (fields.length === 0) {
        result.push("        object.check_additional(None)?;", "        Ok(Self {})");
      } else {
        result.push("        let value = Self {");
      }
    } else {
      result.push("        Ok(Self {");
    }
    for (const field of fields) {
      const method = field.optional ? "optional" : "required";
      const read = `            ${field.id}: object.${method}(${field.key})?,`;
      result.push(read.length <= 100 ? read :
        `            ${field.id}: object\n                .${method}(${field.key})?,`);
    }
    if (additional !== null) {
      result.push("            additional: object.additional()?,", "        })");
    } else if (fields.length !== 0) {
      result.push("        };", "        object.check_additional(None)?;", "        Ok(value)");
    }
    result.push(
      "    }", "}", "",
      `impl Wire for ${name} {`,
      "    fn decode(raw: &RawValue) -> WireResult<Self> {",
      "        Self::from_object(Object::parse(raw)?)",
      "    }", "",
      "    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {",
    );
    const reservedKeys = [...fields.map((field) => field.key), ...prohibited];
    if (additional !== null && reservedKeys.length !== 0) {
      const args = ["&self.additional", `&[${reservedKeys.join(", ")}]`];
      if (args.join(", ").length <= 60) {
        result.push(`        reject_collisions(${args.join(", ")})?;`);
      } else {
        result.push(
          "        reject_collisions(",
          "            &self.additional,",
          list("            &[", reservedKeys, "],"),
          "        )?;",
        );
      }
    }
    const hasEntries = fields.length !== 0 || additional !== null;
    result.push(
      `        ${hasEntries ? "let budget = " : ""}enter_container::<S::Error>(budget)?;`,
      `        let ${hasEntries ? "mut " : ""}map = serializer.serialize_map(None)?;`,
    );
    for (const field of fields) {
      if (field.optional) {
        result.push(
          `        if let Some(value) = &self.${field.id} {`,
          list("            map.serialize_entry(", [field.key, "&Checked(value, budget)"], ")?;"),
          "        }",
        );
      } else {
        result.push(
          list("        map.serialize_entry(", [field.key, `&Checked(&self.${field.id}, budget)`], ")?;"),
        );
      }
    }
    if (additional !== null) {
      result.push(
        "        for (key, value) in &self.additional {",
        "            map.serialize_entry(key, &Checked(value, budget))?;",
        "        }",
      );
    }
    result.push("        map.end()", "    }", "}", "", `json_serde!(${name});`);
    return sections(declaration, result.join("\n"));
  }

  #enum(declaration: Extract<Declaration, { kind: "enum" }>, name: string): Children {
    const names = new Set<string>(declaration.open ? ["Other"] : []);
    const values = new Set<string>();
    const members = ordered(declaration.members, (member) => member.name).map((member) => ({
      ...member,
      id: claim(names, typeName(member.name), "colliding Rust enum member"),
      text: rustString(claim(values, member.value, "duplicate enum wire value")),
    }));
    if (members.length === 0) fail("empty enum");
    const variants = members.map((member) => <EnumVariant name={member.id} doc={doc(member.doc)} />);
    if (declaration.open) {
      variants.push(<EnumVariant name="Other" tuple={["String"]} doc="An unrecognized wire value." />);
    }
    const traits = declaration.open ? ["Clone", "Debug", "Eq", "PartialEq"] : ["Clone", "Copy", "Debug", "Eq", "PartialEq"];
    const definition = (
      <EnumDeclaration name={name} doc={doc(declaration.doc)} pub derives={traits}>
        {commaLines(variants)}
      </EnumDeclaration>
    );
    return sections(definition, [
      `impl Wire for ${name} {`,
      "    fn decode(raw: &RawValue) -> WireResult<Self> {",
      ...(declaration.open
        ? ["        let value = String::decode(raw)?;", "        match value.as_str() {"]
        : ["        match String::decode(raw)?.as_str() {"]),
      ...members.map((member) => `            ${member.text} => Ok(Self::${member.id}),`),
      declaration.open
        ? "            _ => Ok(Self::Other(value)),"
        : '            _ => Err(WireError("unknown draft contract enum value")),',
      "        }",
      "    }", "",
      "    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {",
      "        serializer.serialize_str(match self {",
      ...members.map((member) => `            Self::${member.id} => ${member.text},`),
      ...(declaration.open ? ["            Self::Other(value) => value,"] : []),
      "        })",
      "    }", "}", "",
      `json_serde!(${name});`,
    ].join("\n"));
  }

  #alias(declaration: Extract<Declaration, { kind: "alias" }>, name: string): Children {
    const base = this.#type(declaration.type);
    const definition = (
      <StructDeclaration name={name} doc={doc(declaration.doc)} pub derives={derives} tuple={[{ type: base, pub: true }]} />
    );
    return sections(definition, [
      `impl Wire for ${name} {`,
      "    fn decode(raw: &RawValue) -> WireResult<Self> {",
      `        <${base}>::decode(raw).map(Self)`,
      "    }", "",
      "    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {",
      "        self.0.encode(serializer, budget)",
      "    }", "}", "",
      `json_serde!(${name});`,
    ].join("\n"));
  }

  #union(union: Union, name: string): Children {
    const branchNames = new Set<string>();
    const variants = ordered(union.variants.map((reference) => {
      if (reference.kind !== "ref") fail("tagged union variant must reference a model");
      const resolved = this.#get(reference.name);
      if (resolved.type.kind !== "model") fail("tagged union variant must reference a model");
      claim(branchNames, reference.name, "duplicate tagged union variant");
      return { name: resolved.name, model: resolved.type };
    }), (variant) => variant.name);
    if (variants.length === 0) fail("empty tagged union");

    // Validate the frozen mapping against the effective fields. A malformed
    // graph must not silently pick a candidate or reinterpret an optional tag.
    const tagCandidates = variants[0].model.fields.filter((candidate) => {
      if (candidate.type.kind !== "literal") return false;
      const values = new Set<WireLiteral>();
      let optional = false;
      for (const { model } of variants) {
        const field = model.fields.find((item) => item.wireName === candidate.wireName);
        if (field?.type.kind !== "literal" || values.has(field.type.value) ||
            (optional && field.optional)) return false;
        values.add(field.type.value);
        optional ||= field.optional;
      }
      return true;
    });
    if (tagCandidates.length !== 1 || tagCandidates[0].wireName !== union.tag.wireName ||
        union.tag.values.length !== variants.length) {
      fail("ambiguous or invalid tagged union discriminator");
    }
    const key = rustString(union.tag.wireName);
    const branches = variants.map(({ name: id, model }) => {
      const tag = union.tag.values.find((item) => item.variant === model.name);
      const field = model.fields.find((item) => item.wireName === union.tag.wireName);
      if (tag === undefined || field?.type.kind !== "literal" ||
          tag.value !== field.type.value || tag.optional !== field.optional) {
        fail("tagged union discriminator does not match model");
      }
      const pattern = typeof tag.value === "boolean"
        ? `Tag::Boolean(${tag.value})`
        : `Tag::Text(value) if value == ${rustString(tag.value)}`;
      const patterns = tag.optional ? ["Tag::Missing", pattern] : [pattern];
      return { id, patterns };
    });
    // Branches are boxed uniformly; large context and verdict variants do not
    // force unrelated branches to embed or move the largest payload.
    const definition = (
      <EnumDeclaration name={name} doc={doc(union.doc)} pub derives={derives}>
        {commaLines(branches.map(({ id }) => <EnumVariant name={id} tuple={[`Box<${id}>`]} />))}
      </EnumDeclaration>
    );
    return sections(definition, [
      ...branches.flatMap(({ id }) => [
        `impl From<${id}> for ${name} {`,
        `    fn from(value: ${id}) -> Self {`,
        `        Self::${id}(Box::new(value))`,
        "    }", "}", "",
      ]),
      `impl Wire for ${name} {`,
      "    fn decode(raw: &RawValue) -> WireResult<Self> {",
      "        let object = Object::parse(raw)?;",
      `        match object.tag(${key})? {`,
      ...branches.flatMap(({ id, patterns }) => patterns.flatMap((pattern) => {
        const target = `${id}::from_object(object).map(Self::from)`;
        const inline = `            ${pattern} => ${target},`;
        return inline.length <= 100 ? [inline] : [
          `            ${pattern} => {`, `                ${target}`, "            }",
        ];
      })),
      '            _ => Err(WireError("unknown draft contract tag")),',
      "        }",
      "    }", "",
      "    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {",
      "        match self {",
      ...branches.map(({ id }) => `            Self::${id}(value) => value.encode(serializer, budget),`),
      "        }",
      "    }", "}", "",
      `json_serde!(${name});`,
    ].join("\n"));
  }

  #declaration(declaration: Declaration): Children {
    const { name } = this.#get(declaration.name);
    switch (declaration.kind) {
      case "model": return this.#model(declaration, name);
      case "enum": return this.#enum(declaration, name);
      case "alias": return this.#alias(declaration, name);
      case "union": return this.#union(declaration, name);
      default: return fail("unsupported graph declaration");
    }
  }

  #trait(name: string, operation: Operation, comment?: string): Children {
    claim(this.#names, name, "colliding Rust trait identifier");
    const method = fieldName(operation.name);
    const request = this.#type(operation.request);
    const response = this.#type(operation.response);
    return (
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
  }

  #interface(spec: HookInterface): Children {
    if (spec.name === "ApprovalResolver" && spec.operations.length === 1) {
      return this.#trait("ApprovalResolver", spec.operations[0], spec.doc);
    }
    if (spec.name !== "Interceptor" || spec.operations.length === 0) {
      fail("unsupported draft hook interface");
    }
    claim(this.#names, "Interceptor", "colliding Rust trait identifier");
    const operations = ordered(spec.operations, (operation) => operation.name);
    const names = new Set<string>();
    const hooks = operations.map((operation) => {
      claim(names, fieldName(operation.name), "colliding Rust hook method");
      return [`${typeName(operation.name)}Hook`, operation] as const;
    });
    const traits = hooks.map(([name, operation]) => this.#trait(name, operation));
    const bounds = hooks.map(([name]) => name);
    const documentation = doc(spec.doc);
    // rustfmt breaks the empty braces together with the supertrait list.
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
    const implementation = blanket.length <= 100 ? blanket : [
      "impl<T> Interceptor for T where",
      `    T: ${bounds.join("\n        + ")}\n        + ?Sized`,
      "{",
      "}",
    ].join("\n");
    return sections(...traits, combined, implementation);
  }

  render(): string {
    checkValueCycles(this.#graph.declarations);
    const rootNames = new Set<string>();
    const roots = ordered(this.#graph.roots, (root) => root).map((root) => {
      this.#get(root);
      return rustString(claim(rootNames, root, "duplicate schema root"));
    });
    const declarations = ordered(this.#graph.declarations, (declaration) => declaration.name)
      .map((declaration) => this.#declaration(declaration));
    const interfaces = ordered(this.#graph.interfaces, (spec) => spec.name)
      .map((spec) => this.#interface(spec));
    const literals = ordered([...this.#literals], ([, name]) => name).map(([value, name]) =>
      list("wire_literal!(", typeof value === "boolean"
        ? [name, "bool", String(value)]
        : [name, "String", rustString(value)], ");"),
    );
    const header = [
      "// Copyright (c) Microsoft. All rights reserved.",
      "",
      "// @generated from spec/draft by emitters/rust with Alloy Rust. Do not edit.",
      "",
      "//! Standalone draft envelopes and callbacks for JSON wire interoperation.",
      "//! Enable `unstable-draft-contracts` to use this module. The draft can",
      "//! change without notice and is not covered by SDK SemVer.",
      "//!",
      "//! Use with serde_json; these codecs do not replace normative schema",
      "//! validation or grant any runtime policy authority.",
      "//!",
      "//! An optional field's outer `Option` represents presence. A nullable",
      "//! optional field uses `Some(None)` for an explicitly present JSON null.",
      "//! Parse integer and opaque JSON text into `Integer` and `Json` without",
      "//! converting those tokens to floating point or to `serde_json::Value`.",
    ].join("\n");
    const schemaRoots = [
      "/// TypeSpec public draft JSON Schema roots covered by this module.",
      list("pub const SCHEMA_ROOTS: &[&str] = &[", roots, "];"),
    ].join("\n");
    const output = (
      <Output namePolicy={namePolicy}>
        <CrateDirectory name="agent_hooks_draft" srcDir={null} includeCargoToml={false}>
          <SourceFile path="mod.rs">
            {sections(
              header, 'include!("wire.rs");', schemaRoots, ...(literals.length === 0 ? [] : [literals.join("\n")]),
              ...declarations, ...interfaces,
            )}
          </SourceFile>
        </CrateDirectory>
      </Output>
    );
    const { contents } = render(output, { tabWidth: 4, printWidth: 100 });
    const [directory] = contents;
    if (contents.length !== 1 || directory?.kind !== "directory" || directory.contents.length !== 1) {
      fail("expected exactly one Alloy crate with one Rust source file");
    }
    const [generated] = directory.contents;
    if (generated?.kind !== "file" || generated.path !== "mod.rs" || !("contents" in generated)) {
      fail("expected Alloy to render mod.rs");
    }
    return generated.contents;
  }
}

export function renderDraftContracts(graph: ContractGraph): string {
  return new Renderer(graph).render();
}
