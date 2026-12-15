// Copyright (c) Microsoft. All rights reserved.

import { For, List, type Children } from "@alloy-js/core";
import {
  AccessExpression,
  AssociatedType,
  EnumDeclaration,
  EnumVariant,
  Field as RustField,
  ForExpression,
  FunctionCallExpression,
  FunctionDeclaration,
  IfExpression,
  ImplBlock,
  LetStatement,
  MatchArm,
  StructDeclaration,
  TypeAlias,
} from "@alloy-js/rust";
import { CallExpression, EmptyStruct } from "./alloy-gaps.js";
import { ConversionImpl, DisplayImpl, JsonSerde, Match, ReturnErr, StructLiteral, WireImpl } from "./common.js";
import type { Field, WireLiteral } from "./contract.js";
import {
  fieldBoundCheck,
  formatRustFloat,
  numericBoundCheck,
  type AliasDecl,
  type BoundCheck,
  type ModelDecl,
  type RustContracts,
  type UnionDecl,
} from "./context.js";
import {
  claim,
  constName,
  doc,
  fail,
  fieldName,
  isElidedLiteral,
  ordered,
  rustString,
  rustUseList,
  typeName,
} from "./rust-syntax.js";

/** `object.<method>(<args>)?`, breaking before `.<method>` when the line is too long. */
function ObjectCall(props: { method: string; args: Children[] }): Children {
  return (
    <AccessExpression>
      <AccessExpression.Part id="object" />
      <AccessExpression.Part id={props.method} args={props.args} try />
    </AccessExpression>
  );
}

const KEY_PATTERN_ERROR = '"property name does not match required pattern"';

/** `pub struct <name>(<field>);` */
function TupleStruct(props: { name: string; doc?: string; derives: string[]; field: string }): Children {
  return (
    <StructDeclaration
      name={props.name}
      doc={doc(props.doc)}
      pub
      derives={props.derives}
      kind="tuple"
      tuple={[props.field]}
    />
  );
}

/** `impl Deref for <type> { type Target = <target>; ... }`. */
function DerefImpl(props: { type: string; target: string; children: Children }): Children {
  return (
    <ImplBlock type={props.type} trait="Deref">
      <List doubleHardline>
        <AssociatedType name="Target">{props.target}</AssociatedType>
        <FunctionDeclaration name="deref" receiver="&self" returnType="&Self::Target">
          {props.children}
        </FunctionDeclaration>
      </List>
    </ImplBlock>
  );
}

/** `if <check.cond> { return Err(...); }` for a numeric bound. */
function BoundGuard(props: { check: BoundCheck; error: "WireError" | "S::Error::custom" }): Children {
  return (
    <IfExpression condition={props.check.cond}>
      <ReturnErr error={props.error} message={rustString(props.check.errMsg)} />
    </IfExpression>
  );
}

function recordNewtype(contracts: RustContracts, declaration: AliasDecl, name: string, valueType: string): Children {
  const mapTy = `BTreeMap<String, ${valueType}>`;
  const derives = contracts.declHasFloat(declaration.name)
    ? ["Clone", "Debug", "Default", "PartialEq"]
    : ["Clone", "Debug", "Default", "Eq", "PartialEq"];
  const keyPattern = declaration.keyPattern;
  const patFn = keyPattern !== undefined ? contracts.patternFn(keyPattern, true) : undefined;
  const rejectInvalidKeys = (keys: string, error: Children): Children => (
    <IfExpression condition={`${keys}.any(|key| !Self::is_valid_key(key))`}>{error}</IfExpression>
  );
  const wireKeyError = <ReturnErr error="WireError" message={KEY_PATTERN_ERROR} />;

  const methods: Children[] = [
    <FunctionDeclaration pub name="new" returnType="Self">
      Self(BTreeMap::new())
    </FunctionDeclaration>,
    <FunctionDeclaration pub name="as_map" receiver="&self" returnType={`&${mapTy}`}>
      &self.0
    </FunctionDeclaration>,
  ];
  if (!patFn) {
    methods.push(
      <FunctionDeclaration pub name="as_map_mut" receiver="&mut self" returnType={`&mut ${mapTy}`}>
        &mut self.0
      </FunctionDeclaration>,
    );
  }
  methods.push(
    <FunctionDeclaration pub name="into_inner" receiver="self" returnType={mapTy}>
      self.0
    </FunctionDeclaration>,
  );
  if (patFn) {
    methods.push(
      <FunctionDeclaration pub name="is_valid_key" parameters={[{ name: "key", type: "&str" }]} returnType="bool">
        {`super::validate::${patFn}(key)`}
      </FunctionDeclaration>,
      <FunctionDeclaration
        pub
        name="insert"
        receiver="&mut self"
        parameters={[
          { name: "key", type: "impl Into<String>" },
          { name: "value", type: valueType },
        ]}
        returnType={`Result<Option<${valueType}>, WireError>`}
      >
        <List hardline>
          {"let key = key.into();"}
          <IfExpression condition="!Self::is_valid_key(&key)">{wireKeyError}</IfExpression>
          {"Ok(self.0.insert(key, value))"}
        </List>
      </FunctionDeclaration>,
      <FunctionDeclaration
        pub
        name="remove"
        receiver="&mut self"
        parameters={[{ name: "key", type: "&str" }]}
        returnType={`Option<${valueType}>`}
      >
        self.0.remove(key)
      </FunctionDeclaration>,
      <FunctionDeclaration pub name="clear" receiver="&mut self">
        self.0.clear();
      </FunctionDeclaration>,
    );
  }

  const conversions: Children[] = [];
  if (!patFn) {
    conversions.push(
      <ImplBlock type={name} trait="DerefMut">
        <List doubleHardline>
          <FunctionDeclaration name="deref_mut" receiver="&mut self" returnType="&mut Self::Target">
            &mut self.0
          </FunctionDeclaration>
        </List>
      </ImplBlock>,
      <ConversionImpl type={name} trait={`From<${mapTy}>`} method="from" parameter={mapTy} returnType="Self">
        Self(value)
      </ConversionImpl>,
      <ImplBlock type={name} trait={`FromIterator<(String, ${valueType})>`}>
        <List doubleHardline>
          <FunctionDeclaration
            name="from_iter"
            typeParameters={[{ name: "I", bounds: [`IntoIterator<Item = (String, ${valueType})>`] }]}
            parameters={[{ name: "iter", type: "I" }]}
            returnType="Self"
          >
            Self(BTreeMap::from_iter(iter))
          </FunctionDeclaration>
        </List>
      </ImplBlock>,
    );
  } else {
    conversions.push(
      <ConversionImpl
        type={name}
        trait={`TryFrom<${mapTy}>`}
        method="try_from"
        parameter={mapTy}
        returnType="Result<Self, Self::Error>"
        error={{ name: "Error", type: "WireError" }}
      >
        <List hardline>
          {rejectInvalidKeys("value.keys()", wireKeyError)}
          {"Ok(Self(value))"}
        </List>
      </ConversionImpl>,
    );
  }

  const iterator = (target: string, item: string, iter: string, method: string, lifetime: boolean) => (
    <ImplBlock type={target} trait="IntoIterator" typeParameters={lifetime ? [{ lifetime: "a" }] : undefined}>
      <List doubleHardline>
        <List hardline>
          <AssociatedType name="Item">{item}</AssociatedType>
          <AssociatedType name="IntoIter">{`std::collections::btree_map::${iter}`}</AssociatedType>
        </List>
        <FunctionDeclaration name="into_iter" receiver="self" returnType="Self::IntoIter">
          {`self.0.${method}()`}
        </FunctionDeclaration>
      </List>
    </ImplBlock>
  );
  const iterators: Children[] = [
    iterator(name, `(String, ${valueType})`, `IntoIter<String, ${valueType}>`, "into_iter", false),
    iterator(`&'a ${name}`, `(&'a String, &'a ${valueType})`, `Iter<'a, String, ${valueType}>`, "iter", true),
  ];
  if (!patFn) {
    iterators.push(
      iterator(
        `&'a mut ${name}`,
        `(&'a String, &'a mut ${valueType})`,
        `IterMut<'a, String, ${valueType}>`,
        "iter_mut",
        true,
      ),
    );
  }

  return (
    <List doubleHardline>
      <TupleStruct name={name} doc={declaration.doc} derives={derives} field={mapTy} />
      <ImplBlock type={name}>
        <List doubleHardline>{methods}</List>
      </ImplBlock>
      <DerefImpl type={name} target={mapTy}>
        &self.0
      </DerefImpl>
      <For each={conversions} doubleHardline>
        {(item) => item}
      </For>
      <ConversionImpl type={mapTy} trait={`From<${name}>`} method="from" parameter={name} returnType="Self">
        value.0
      </ConversionImpl>
      <For each={iterators} doubleHardline>
        {(item) => item}
      </For>
      <WireImpl
        type={name}
        budget="budget"
        decode={
          patFn ? (
            <List hardline>
              {`let map: ${mapTy} = Object::parse(raw)?.additional()?;`}
              {rejectInvalidKeys("map.keys()", wireKeyError)}
              {"Ok(Self(map))"}
            </List>
          ) : (
            "Object::parse(raw)?.additional().map(Self)"
          )
        }
        encode={
          <List hardline>
            {patFn &&
              rejectInvalidKeys("self.0.keys()", <ReturnErr error="S::Error::custom" message={KEY_PATTERN_ERROR} />)}
            {"self.0.encode(serializer, budget)"}
          </List>
        }
      />
      <JsonSerde type={name} />
    </List>
  );
}

function numericNewtype(declaration: AliasDecl, name: string, prim: "u64" | "i64" | "f64"): Children {
  const isFloat = prim === "f64";
  const c = declaration.constraints;
  const checkNew = numericBoundCheck(prim, c, "value");
  const checkEncode = numericBoundCheck(prim, c, "self.0");
  const canDefault =
    !isFloat && (c?.minValue === undefined || c.minValue <= 0) && (c?.maxValue === undefined || c.maxValue >= 0);
  const derives = isFloat
    ? ["Clone", "Copy", "Debug", "PartialEq", "PartialOrd"]
    : ["Clone", "Copy", ...(canDefault ? ["Default"] : []), "Debug", "Eq", "Hash", "Ord", "PartialEq", "PartialOrd"];
  derives.sort();

  const bound = (value: number) => (isFloat ? formatRustFloat(value) : String(value));
  const consts: string[] = [];
  if (c?.minValue !== undefined) consts.push(`pub const MIN: ${prim} = ${bound(c.minValue)};`);
  if (c?.maxValue !== undefined) consts.push(`pub const MAX: ${prim} = ${bound(c.maxValue)};`);

  return (
    <List doubleHardline>
      <TupleStruct name={name} doc={declaration.doc} derives={derives} field={prim} />
      <ImplBlock type={name}>
        <List doubleHardline>
          {consts.length > 0 && <List hardline>{consts}</List>}
          <FunctionDeclaration
            pub
            name="new"
            parameters={[{ name: "value", type: prim }]}
            returnType="Result<Self, WireError>"
          >
            <List hardline>
              {isFloat && (
                <IfExpression condition="!value.is_finite()">
                  <ReturnErr error="WireError" message='"nonfinite contract float"' />
                </IfExpression>
              )}
              {checkNew && <BoundGuard check={checkNew} error="WireError" />}
              {"Ok(Self(value))"}
            </List>
          </FunctionDeclaration>
          <FunctionDeclaration pub const name="get" receiver="self" returnType={prim}>
            self.0
          </FunctionDeclaration>
          <FunctionDeclaration pub const name="into_inner" receiver="self" returnType={prim}>
            self.0
          </FunctionDeclaration>
        </List>
      </ImplBlock>
      <DisplayImpl type={name}>{'write!(formatter, "{}", self.0)'}</DisplayImpl>
      <ConversionImpl
        type={name}
        trait={`TryFrom<${prim}>`}
        method="try_from"
        parameter={prim}
        returnType="Result<Self, Self::Error>"
        error={{ name: "Error", type: "WireError" }}
      >
        Self::new(value)
      </ConversionImpl>
      <ConversionImpl type={prim} trait={`From<${name}>`} method="from" parameter={name} returnType="Self">
        value.0
      </ConversionImpl>
      <ImplBlock type={name} trait={`PartialEq<${prim}>`}>
        <List doubleHardline>
          <FunctionDeclaration
            name="eq"
            receiver="&self"
            parameters={[{ name: "other", type: `&${prim}` }]}
            returnType="bool"
          >
            self.0 == *other
          </FunctionDeclaration>
        </List>
      </ImplBlock>
      <WireImpl
        type={name}
        budget="budget"
        decode={`Self::new(${prim}::decode(raw)?)`}
        encode={
          <List hardline>
            {checkEncode && <BoundGuard check={checkEncode} error="S::Error::custom" />}
            {"self.0.encode(serializer, budget)"}
          </List>
        }
      />
      <JsonSerde type={name} />
    </List>
  );
}

function stringNewtype(contracts: RustContracts, declaration: AliasDecl, name: string): Children {
  const c = declaration.constraints;
  const patFn = c?.pattern !== undefined ? contracts.patternFn(c.pattern, true) : undefined;
  const checks = (value: string, error: "WireError" | "S::Error::custom"): Children[] => {
    const fail = (message: string) => <ReturnErr error={error} message={rustString(message)} />;
    const result: Children[] = [];
    if (c?.dateTime) {
      result.push(
        <IfExpression condition={`!is_valid_rfc3339_datetime(${value})`}>
          {fail("expected an RFC 3339 date-time string")}
        </IfExpression>,
      );
    }
    if (c?.minLength !== undefined || c?.maxLength !== undefined) {
      result.push(`let char_len = ${value}.chars().count();`);
      if (c.minLength !== undefined) {
        result.push(
          <IfExpression condition={`char_len < ${c.minLength}`}>
            {fail("contract string shorter than minimum length")}
          </IfExpression>,
        );
      }
      if (c.maxLength !== undefined) {
        result.push(
          <IfExpression condition={`char_len > ${c.maxLength}`}>
            {fail("contract string longer than maximum length")}
          </IfExpression>,
        );
      }
    }
    if (patFn) {
      result.push(
        <IfExpression condition={`!super::validate::${patFn}(${value})`}>
          {fail("contract string does not match required pattern")}
        </IfExpression>,
      );
    }
    return result;
  };
  const strEq = (other: string, body: string) => (
    <ImplBlock type={name} trait={`PartialEq<${other}>`}>
      <List doubleHardline>
        <FunctionDeclaration
          name="eq"
          receiver="&self"
          parameters={[{ name: "other", type: `&${other}` }]}
          returnType="bool"
        >
          {body}
        </FunctionDeclaration>
      </List>
    </ImplBlock>
  );
  const fromText = (trait: string, parameter: string) => (
    <ConversionImpl
      type={name}
      trait={trait}
      method={trait === "FromStr" ? "from_str" : "try_from"}
      parameter={parameter}
      returnType={trait === "FromStr" ? "Result<Self, Self::Err>" : "Result<Self, Self::Error>"}
      error={{ name: trait === "FromStr" ? "Err" : "Error", type: "WireError" }}
    >
      Self::new(value)
    </ConversionImpl>
  );

  return (
    <List doubleHardline>
      <TupleStruct
        name={name}
        doc={declaration.doc}
        derives={["Clone", "Debug", "Eq", "Hash", "Ord", "PartialEq", "PartialOrd"]}
        field="String"
      />
      <ImplBlock type={name}>
        <List doubleHardline>
          <FunctionDeclaration
            pub
            name="new"
            parameters={[{ name: "value", type: "impl Into<String>" }]}
            returnType="Result<Self, WireError>"
          >
            <List hardline>
              {"let text = value.into();"}
              {checks("&text", "WireError")}
              {"Ok(Self(text))"}
            </List>
          </FunctionDeclaration>
          <FunctionDeclaration pub name="as_str" receiver="&self" returnType="&str">
            self.0.as_str()
          </FunctionDeclaration>
          <FunctionDeclaration pub name="into_inner" receiver="self" returnType="String">
            self.0
          </FunctionDeclaration>
        </List>
      </ImplBlock>
      <DerefImpl type={name} target="str">
        self.as_str()
      </DerefImpl>
      <ImplBlock type={name} trait="AsRef<str>">
        <List doubleHardline>
          <FunctionDeclaration name="as_ref" receiver="&self" returnType="&str">
            self.as_str()
          </FunctionDeclaration>
        </List>
      </ImplBlock>
      <DisplayImpl type={name}>formatter.write_str(self.as_str())</DisplayImpl>
      {fromText("FromStr", "&str")}
      {fromText("TryFrom<String>", "String")}
      {fromText("TryFrom<&str>", "&str")}
      <ConversionImpl type="String" trait={`From<${name}>`} method="from" parameter={name} returnType="Self">
        value.0
      </ConversionImpl>
      {strEq("str", "self.as_str() == other")}
      {strEq("&str", "self.as_str() == *other")}
      {strEq("String", "self.as_str() == other.as_str()")}
      <WireImpl
        type={name}
        budget="_budget"
        decode="Self::new(String::decode(raw)?)"
        encode={
          <List hardline>
            {checks("self.as_str()", "S::Error::custom")}
            {"serializer.serialize_str(self.as_str())"}
          </List>
        }
      />
      <JsonSerde type={name} />
    </List>
  );
}

function aliasDeclaration(contracts: RustContracts, declaration: AliasDecl): Children {
  const name = contracts.get(declaration.name).name;
  if (!contracts.aliasIsNewtype(declaration)) {
    return (
      <TypeAlias pub name={name} doc={doc(declaration.doc)}>
        {contracts.rustType(declaration.type)}
      </TypeAlias>
    );
  }

  const t = declaration.type;
  if (t.kind === "record") return recordNewtype(contracts, declaration, name, contracts.rustType(t.value));
  if (t.kind === "integer") return numericNewtype(declaration, name, t.unsigned ? "u64" : "i64");
  if (t.kind === "float") return numericNewtype(declaration, name, "f64");
  if (t.kind === "string") return stringNewtype(contracts, declaration, name);

  // Generic Wire newtype (an array, or a nullable wrapping a non-strict type).
  const base = contracts.rustType(t);
  const derives = contracts.declHasFloat(declaration.name)
    ? ["Clone", "Debug", "PartialEq"]
    : ["Clone", "Debug", "Eq", "PartialEq"];
  return (
    <List doubleHardline>
      <TupleStruct name={name} doc={declaration.doc} derives={derives} field={`pub ${base}`} />
      <WireImpl
        type={name}
        budget="budget"
        decode={`<${base} as Wire>::decode(raw).map(Self)`}
        encode="self.0.encode(serializer, budget)"
      />
      <JsonSerde type={name} />
    </List>
  );
}

/** The associated const standing in for a required fixed-literal member. */
function elidedConst(contracts: RustContracts, field: Field): string {
  if (field.type.kind !== "literal") fail("expected literal field");
  if (field.wireName === "spec") {
    return "pub const SPEC_VERSION: &'static str = SPEC_VERSION;";
  }
  const name = constName(field.wireName);
  if (field.type.enumRef) {
    const enumRust = contracts.get(field.type.enumRef.enumName).name;
    const memberRust = typeName(field.type.enumRef.memberName);
    return `pub const ${name}: ${enumRust} = ${enumRust}::${memberRust};`;
  }
  if (typeof field.type.value === "boolean") {
    return `pub const ${name}: bool = ${field.type.value};`;
  }
  return `pub const ${name}: &'static str = ${rustString(field.type.value)};`;
}

/** A field bound check, nested under `if let Some(...)` when the value is optional or nullable. */
function FieldBoundGuard(props: { field: Field; target: string; error: "WireError" | "S::Error::custom" }): Children {
  const bound = fieldBoundCheck(props.field, props.target) ?? fail("expected a bounded numeric field");
  const guard = <BoundGuard check={bound.check} error={props.error} />;
  return bound.somePattern === null ? (
    guard
  ) : (
    <IfExpression condition={`let ${bound.somePattern} = ${props.target}`}>{guard}</IfExpression>
  );
}

function modelDeclaration(contracts: RustContracts, model: ModelDecl): Children {
  const name = contracts.get(model.name).name;
  const locals = new Set<string>(model.additional === null ? [] : ["additional"]);
  const keys = new Set<string>();
  const elidedFields: Field[] = [];
  const structFields: { id: string; key: string; type: string; field: Field }[] = [];

  for (const field of model.fields) {
    claim(keys, field.wireName, "duplicate model wire key");
    if (isElidedLiteral(field)) {
      elidedFields.push(field);
    } else {
      const id = claim(locals, fieldName(field.wireName), "colliding Rust field identifier");
      structFields.push({ id, key: rustString(field.wireName), type: contracts.rustType(field.type), field });
    }
  }

  const prohibited = ordered(model.prohibitedKeys, (key) => key).map((key) =>
    rustString(claim(keys, key, "duplicate or declared prohibited model wire key")),
  );
  const additional = model.additional === null ? null : contracts.rustType(model.additional);

  const derives: string[] = ["Clone", "Debug"];
  if (contracts.modelCanDefault(model.name)) derives.push("Default");
  if (!contracts.declHasFloat(model.name)) derives.push("Eq");
  derives.push("PartialEq");

  const members = structFields.map(({ id, type, field }) => (
    <RustField name={id} type={field.optional ? `Option<${type}>` : type} pub doc={doc(field.doc)} />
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

  const declaration =
    members.length > 0 ? (
      <StructDeclaration name={name} doc={doc(model.doc)} kind="struct" pub derives={derives}>
        <List comma hardline enderPunctuation>
          {members}
        </List>
      </StructDeclaration>
    ) : (
      <EmptyStruct name={name} doc={doc(model.doc)} derives={derives} />
    );

  // from_object: check fixed literals and prohibited keys, then decode the declared members.
  const decode: Children[] = [];
  if (prohibited.length !== 0) {
    decode.push(
      <>
        <FunctionCallExpression
          target="object.check_additional"
          args={[<CallExpression target="Some" args={[prohibited]} />]}
        />
        ?;
      </>,
    );
  }
  for (const elided of elidedFields) {
    if (elided.type.kind !== "literal") fail("expected literal");
    const key = rustString(elided.wireName);
    if (typeof elided.type.value === "boolean") {
      decode.push(`object.required_literal_bool(${key}, ${elided.type.value})?;`);
    } else if (elided.wireName === "spec") {
      decode.push(`object.required_literal_str(${key}, SPEC_VERSION)?;`);
    } else {
      decode.push(`object.required_literal_str(${key}, ${rustString(elided.type.value)})?;`);
    }
  }
  const guarded = structFields.filter(({ field }) => fieldBoundCheck(field, "value") !== null);
  const bindValue = additional === null || guarded.length > 0;
  if (additional === null && structFields.length === 0) {
    decode.push("object.check_additional(None)?;", "Ok(Self {})");
  } else {
    const inits = structFields.map(({ id, key, field }) => {
      const [method, args] =
        field.optional && field.type.kind === "literal"
          ? typeof field.type.value === "boolean"
            ? ["optional_literal_bool", [key, String(field.type.value)]]
            : ["optional_literal_str", [key, rustString(field.type.value)]]
          : [field.optional ? "optional" : "required", [key]];
      return [id, <ObjectCall method={method} args={args} />] as [string, Children];
    });
    if (additional !== null) inits.push(["additional", <ObjectCall method="additional" args={[]} />]);
    const literal = <StructLiteral type="Self" fields={inits} />;
    decode.push(
      bindValue ? (
        <LetStatement name="value" initializer={literal} />
      ) : (
        <FunctionCallExpression target="Ok" args={[literal]} />
      ),
    );
    if (bindValue) {
      if (additional === null) decode.push("object.check_additional(None)?;");
      decode.push(
        ...guarded.map(({ id, field }) => <FieldBoundGuard field={field} target={`value.${id}`} error="WireError" />),
        "Ok(value)",
      );
    }
  }

  // encode: reject collisions and invalid values, then serialize every member in declaration order.
  const encode: Children[] = [];
  const reservedKeys = [...model.fields.map((f) => rustString(f.wireName)), ...prohibited];
  if (additional !== null && reservedKeys.length !== 0) {
    encode.push(
      <>
        <CallExpression target="reject_collisions" args={["&self.additional", reservedKeys]} />
        ?;
      </>,
    );
  }
  encode.push(
    ...guarded.map(({ id, field }) => <FieldBoundGuard field={field} target={`self.${id}`} error="S::Error::custom" />),
  );
  for (const { id, field } of structFields) {
    if (field.optional && field.type.kind === "literal") {
      const error = (
        <ReturnErr error="S::Error::custom" message={rustString(`invalid fixed literal value for ${field.wireName}`)} />
      );
      const condition =
        typeof field.type.value === "boolean"
          ? `self.${id} == Some(${!field.type.value})`
          : `self.${id}.as_deref().is_some_and(|v| v != ${rustString(field.type.value)})`;
      encode.push(<IfExpression condition={condition}>{error}</IfExpression>);
    }
  }
  const hasEntries = model.fields.length !== 0 || additional !== null;
  const needsBudget = structFields.length !== 0 || additional !== null;
  encode.push(
    `${needsBudget ? "let budget = " : ""}enter_container::<S::Error>(budget)?;`,
    `let ${hasEntries ? "mut " : ""}map = serializer.serialize_map(None)?;`,
  );
  const entry = (key: string, value: string) => (
    <>
      <CallExpression target="map.serialize_entry" args={[key, value]} />
      ?;
    </>
  );
  const structFieldByWire = new Map(structFields.map((sf) => [sf.field.wireName, sf]));
  for (const field of model.fields) {
    const key = rustString(field.wireName);
    if (isElidedLiteral(field) && field.type.kind === "literal") {
      const value =
        typeof field.type.value === "boolean"
          ? `&${field.type.value}`
          : field.wireName === "spec"
            ? "SPEC_VERSION"
            : rustString(field.type.value);
      encode.push(entry(key, value));
    } else {
      const { id } = structFieldByWire.get(field.wireName)!;
      encode.push(
        field.optional ? (
          <IfExpression condition={`let Some(value) = &self.${id}`}>
            {entry(key, "&Checked(value, budget)")}
          </IfExpression>
        ) : (
          entry(key, `&Checked(&self.${id}, budget)`)
        ),
      );
    }
  }
  if (additional !== null) {
    encode.push(
      <ForExpression pattern="(key, value)" iterator="&self.additional">
        {entry("key", "&Checked(value, budget)")}
      </ForExpression>,
    );
  }
  encode.push("map.end()");

  const needsMut = elidedFields.length > 0 || structFields.length > 0;
  return (
    <List doubleHardline>
      {declaration}
      <ImplBlock type={name}>
        <List doubleHardline>
          {elidedFields.length > 0 && (
            <For each={elidedFields} hardline>
              {(field) => elidedConst(contracts, field)}
            </For>
          )}
          <FunctionDeclaration
            pub="super"
            name="from_object"
            parameters={[{ name: "object", type: "Object", mutable: needsMut }]}
            returnType="WireResult<Self>"
          >
            <List hardline>{decode}</List>
          </FunctionDeclaration>
        </List>
      </ImplBlock>
      <WireImpl
        type={name}
        budget="budget"
        decode="Self::from_object(Object::parse(raw)?)"
        encode={<List hardline>{encode}</List>}
      />
      <JsonSerde type={name} />
    </List>
  );
}

function unionDeclaration(contracts: RustContracts, union: UnionDecl): Children {
  const name = contracts.get(union.name).name;
  const branchNames = new Set<string>();
  const variantNames = new Set<string>();
  // Preserve TypeSpec variant declaration order (§3 lifecycle order for AgentContext, Allow/Deny/Transform, etc.).
  const variants = union.variants.map((reference) => {
    if (reference.kind !== "ref") fail("tagged union variant must reference a model");
    const resolved = contracts.get(reference.name);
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

  const branches = variants.map(({ variantId, modelRust, model, tag }) => {
    const field = model.fields.find((item) => item.wireName === union.tag.wireName);
    if (field?.type.kind !== "literal" || tag.value !== field.type.value || tag.optional !== field.optional) {
      fail("tagged union discriminator does not match model");
    }
    const pattern =
      typeof tag.value === "boolean"
        ? `Tag::Boolean(${tag.value})`
        : `Tag::Text(value) if value == ${rustString(tag.value)}`;
    const patterns = tag.optional ? ["Tag::Missing", pattern] : [pattern];
    return { variantId, modelRust, patterns };
  });

  const derives = contracts.declHasFloat(union.name)
    ? ["Clone", "Debug", "PartialEq"]
    : ["Clone", "Debug", "Eq", "PartialEq"];
  const decodeArms = branches.flatMap(({ modelRust, patterns }) =>
    patterns.map((pattern): [string, string] => [pattern, `${modelRust}::from_object(object).map(Self::from)`]),
  );
  const encodeArms = branches.map(
    ({ variantId }) => [`Self::${variantId}(value)`, "value.encode(serializer, budget)"] as [string, string],
  );
  const fromImpls = branches.map(({ variantId, modelRust }) => (
    <ConversionImpl type={name} trait={`From<${modelRust}>`} method="from" parameter={modelRust} returnType="Self">
      {`Self::${variantId}(Box::new(value))`}
    </ConversionImpl>
  ));

  return (
    <List doubleHardline>
      <EnumDeclaration name={name} doc={doc(union.doc)} pub derives={derives}>
        <For each={branches} comma hardline enderPunctuation>
          {({ variantId, modelRust }) => <EnumVariant name={variantId} tuple={[`Box<${modelRust}>`]} />}
        </For>
      </EnumDeclaration>
      <For each={fromImpls} doubleHardline>
        {(item) => item}
      </For>
      <WireImpl
        type={name}
        budget="budget"
        decode={
          <List hardline>
            {"let object = Object::parse(raw)?;"}
            <Match expression={`object.tag(${rustString(union.tag.wireName)})?`} arms={decodeArms}>
              <MatchArm pattern="_">Err(WireError("unknown contract tag"))</MatchArm>
            </Match>
          </List>
        }
        encode={<Match expression="self" arms={encodeArms} />}
      />
      <JsonSerde type={name} />
    </List>
  );
}

export function ModelsFile(props: { contracts: RustContracts }): Children {
  const { contracts } = props;
  const aliases = contracts.declarations("alias");
  const models = contracts.declarations("model");
  const unions = contracts.declarations("union");

  const newtypeAliases = aliases.filter((a) => contracts.aliasIsNewtype(a));
  const hasRecordNewtype = newtypeAliases.some((a) => a.type.kind === "record");
  const hasMutableRecordNewtype = newtypeAliases.some((a) => a.type.kind === "record" && a.keyPattern === undefined);
  const hasKeyPatternAlias = newtypeAliases.some((a) => a.type.kind === "record" && a.keyPattern !== undefined);
  const hasNumericNewtype = newtypeAliases.some((a) => a.type.kind === "integer" || a.type.kind === "float");
  const hasNumericBoundAlias = newtypeAliases.some(
    (a) =>
      (a.type.kind === "integer" || a.type.kind === "float") &&
      numericBoundCheck(a.type.kind === "integer" ? (a.type.unsigned ? "u64" : "i64") : "f64", a.constraints, "v") !==
        null,
  );
  const hasStringNewtype = newtypeAliases.some((a) => a.type.kind === "string");
  const hasStringDateTimeAlias = newtypeAliases.some(
    (a) => a.type.kind === "string" && Boolean(a.constraints?.dateTime),
  );
  const hasModelRangeCheck = models.some((m) => m.fields.some((f) => fieldBoundCheck(f, "v") !== null));

  const hasEnumRef =
    models.some((m) => m.fields.some((f) => f.type.kind === "literal" && f.type.enumRef)) ||
    models.some((m) => m.fields.some((f) => contracts.usesEnum(f.type)));
  const hasSpecConst = models.some((m) => m.fields.some((f) => isElidedLiteral(f) && f.wireName === "spec"));
  const hasTimestamp = models.some((m) => m.fields.some((f) => contracts.usesKind(f.type, "timestamp")));
  const hasJson =
    models.some((m) => m.additional !== null || m.fields.some((f) => contracts.usesKind(f.type, "json"))) ||
    aliases.some((a) => contracts.usesKind(a.type, "json"));
  const hasBTreeMap =
    models.some((m) => m.additional !== null || m.fields.some((f) => contracts.usesKind(f.type, "record"))) ||
    aliases.some((a) => contracts.usesKind(a.type, "record"));
  const hasOptionalLiteral = models.some((m) => m.fields.some((f) => f.optional && f.type.kind === "literal"));
  const hasAdditionalReserved = models.some(
    (m) => m.additional !== null && (m.fields.length > 0 || m.prohibitedKeys.length > 0),
  );
  const hasUnion = unions.length > 0;
  const hasChecked = models.some((m) => m.additional !== null || m.fields.some((f) => !isElidedLiteral(f)));
  const hasModelOrUnion = models.length > 0 || unions.length > 0;
  const usesObject = hasModelOrUnion || hasRecordNewtype;
  const usesWire = hasModelOrUnion || newtypeAliases.length > 0;
  const usesWireError = hasUnion || hasKeyPatternAlias || hasNumericNewtype || hasStringNewtype || hasModelRangeCheck;
  const usesSerError =
    hasOptionalLiteral || hasKeyPatternAlias || hasNumericBoundAlias || hasStringNewtype || hasModelRangeCheck;

  const wireImports: string[] = [];
  if (hasChecked) wireImports.push("Checked");
  if (models.length > 0) wireImports.push("enter_container");
  if (hasStringDateTimeAlias) wireImports.push("is_valid_rfc3339_datetime");
  if (hasJson) wireImports.push("Json");
  if (usesWire) wireImports.push("json_serde");
  if (usesObject) wireImports.push("Object");
  if (hasTimestamp) wireImports.push("PayloadTimestamp");
  if (hasAdditionalReserved) wireImports.push("reject_collisions");
  if (hasUnion) wireImports.push("Tag");
  if (usesWire) wireImports.push("Wire", "WireResult");
  if (usesWireError) wireImports.push("WireError");

  const imports: string[] = [];
  if (wireImports.length > 0) imports.push(rustUseList("use super::super::wire::", wireImports));
  if (hasEnumRef) imports.push("use super::enums::*;");
  if (hasSpecConst) imports.push("use super::SPEC_VERSION;");
  const serImports: string[] = [];
  if (usesSerError) serImports.push("Error as _");
  if (models.length > 0) serImports.push("SerializeMap");
  if (serImports.length === 1) {
    imports.push(`use serde::ser::${serImports[0]};`);
  } else if (serImports.length > 1) {
    imports.push(`use serde::ser::{${serImports.join(", ")}};`);
  }
  if (usesWire) imports.push("use serde::Serializer;", "use serde_json::value::RawValue;");
  if (hasBTreeMap) imports.push("use std::collections::BTreeMap;");
  if (hasNumericNewtype || hasStringNewtype) imports.push("use std::fmt;");
  if (hasRecordNewtype || hasStringNewtype) {
    imports.push(hasMutableRecordNewtype ? "use std::ops::{Deref, DerefMut};" : "use std::ops::Deref;");
  }
  if (hasStringNewtype) imports.push("use std::str::FromStr;");

  return (
    <List doubleHardline>
      {contracts.fileHeader()}
      {imports.length > 0 && imports.join("\n")}
      <For each={aliases} doubleHardline>
        {(decl) => aliasDeclaration(contracts, decl)}
      </For>
      <For each={models} doubleHardline>
        {(decl) => modelDeclaration(contracts, decl)}
      </For>
      <For each={unions} doubleHardline>
        {(decl) => unionDeclaration(contracts, decl)}
      </For>
    </List>
  );
}
