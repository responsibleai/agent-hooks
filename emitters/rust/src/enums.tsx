// Copyright (c) Microsoft. All rights reserved.

import { For, List, type Children } from "@alloy-js/core";
import {
  ConstDeclaration,
  EnumDeclaration,
  EnumVariant,
  FunctionDeclaration,
  ImplBlock,
  MatchArm,
} from "@alloy-js/rust";
import { ArrayExpression } from "./alloy-gaps.js";
import { ConversionImpl, DisplayImpl, JsonSerde, Match, WireImpl } from "./common.js";
import type { EnumDecl, RustContracts } from "./context.js";
import { claim, doc, fail, rustString, typeName } from "./rust-syntax.js";

function enumDeclaration(contracts: RustContracts, declaration: EnumDecl): Children {
  const name = contracts.get(declaration.name).name;
  const names = new Set<string>(declaration.open ? ["Other"] : []);
  const values = new Set<string>();
  // Preserve TypeSpec declaration order (§3 lifecycle order, §7.2 table order, §7.7.6 pipeline order).
  const members = declaration.members.map((member) => ({
    ...member,
    id: claim(names, typeName(member.name), "colliding Rust enum member"),
    text: rustString(claim(values, member.value, "duplicate enum wire value")),
  }));
  if (members.length === 0) fail("empty enum");

  const traits = declaration.open
    ? ["Clone", "Debug", "Eq", "Hash", "PartialEq"]
    : ["Clone", "Copy", "Debug", "Eq", "Hash", "PartialEq"];
  const asStr = members.map((m): [string, string] => [`Self::${m.id}`, m.text]);
  const fromWire = members.map((m): [string, string] => [m.text, `Self::${m.id}`]);
  const baseRust = declaration.baseEnumName ? contracts.get(declaration.baseEnumName).name : undefined;

  return (
    <List doubleHardline>
      <EnumDeclaration name={name} doc={doc(declaration.doc)} pub derives={traits}>
        <List comma hardline enderPunctuation>
          <For each={members} comma hardline>
            {(member) => <EnumVariant name={member.id} doc={doc(member.doc)} />}
          </For>
          {declaration.open && <EnumVariant name="Other" tuple={["String"]} doc="An unrecognized wire value." />}
        </List>
      </EnumDeclaration>
      {declaration.open ? (
        <ImplBlock type={name}>
          <List doubleHardline>
            <FunctionDeclaration pub name="as_str" receiver="&self" returnType="&str">
              <Match expression="self" arms={asStr}>
                <MatchArm pattern="Self::Other(value)">value.as_str()</MatchArm>
              </Match>
            </FunctionDeclaration>
            <FunctionDeclaration pub name="from_wire" parameters={[{ name: "value", type: "&str" }]} returnType="Self">
              <Match expression="value" arms={fromWire}>
                <MatchArm pattern="_">Self::Other(value.to_owned())</MatchArm>
              </Match>
            </FunctionDeclaration>
            <FunctionDeclaration pub name="is_known" receiver="&self" returnType="bool">
              !matches!(self, Self::Other(_))
            </FunctionDeclaration>
            {baseRust && (
              <FunctionDeclaration pub name="as_known" receiver="&self" returnType={`Option<${baseRust}>`}>
                <Match
                  expression="self"
                  arms={members.map((m): [string, string] => [`Self::${m.id}`, `Some(${baseRust}::${m.id})`])}
                >
                  <MatchArm pattern="Self::Other(_)">None</MatchArm>
                </Match>
              </FunctionDeclaration>
            )}
          </List>
        </ImplBlock>
      ) : (
        <ImplBlock type={name}>
          <List doubleHardline>
            <ConstDeclaration pub name="ALL" type="&'static [Self]">
              &<ArrayExpression items={members.map((m) => `Self::${m.id}`)} />
            </ConstDeclaration>
            <FunctionDeclaration pub const name="as_str" receiver="&self" returnType="&'static str">
              <Match expression="self" arms={asStr} />
            </FunctionDeclaration>
            <FunctionDeclaration
              pub
              name="from_wire"
              parameters={[{ name: "value", type: "&str" }]}
              returnType="Option<Self>"
            >
              <Match expression="value" arms={members.map((m): [string, string] => [m.text, `Some(Self::${m.id})`])}>
                <MatchArm pattern="_">None</MatchArm>
              </Match>
            </FunctionDeclaration>
          </List>
        </ImplBlock>
      )}
      {!declaration.open && (
        <ConversionImpl
          type={name}
          trait="TryFrom<&str>"
          method="try_from"
          parameter="&str"
          returnType="Result<Self, Self::Error>"
          error={{ name: "Error", type: "WireError" }}
        >
          Self::from_wire(value).ok_or(WireError("unknown contract enum value"))
        </ConversionImpl>
      )}
      {baseRust && (
        <ConversionImpl type={name} trait={`From<${baseRust}>`} method="from" parameter={baseRust} returnType="Self">
          <Match
            expression="value"
            arms={members.map((m): [string, string] => [`${baseRust}::${m.id}`, `Self::${m.id}`])}
          />
        </ConversionImpl>
      )}
      {declaration.open && (
        <ConversionImpl type={name} trait="From<&str>" method="from" parameter="&str" returnType="Self">
          Self::from_wire(value)
        </ConversionImpl>
      )}
      {declaration.open && (
        <ConversionImpl type={name} trait="From<String>" method="from" parameter="String" returnType="Self">
          <Match expression="value.as_str()" arms={fromWire}>
            <MatchArm pattern="_">Self::Other(value)</MatchArm>
          </Match>
        </ConversionImpl>
      )}
      <DisplayImpl type={name}>formatter.write_str(self.as_str())</DisplayImpl>
      <WireImpl
        type={name}
        budget="_budget"
        decode={
          declaration.open
            ? "Ok(Self::from(String::decode(raw)?))"
            : 'Self::from_wire(&String::decode(raw)?).ok_or(WireError("unknown contract enum value"))'
        }
        encode="serializer.serialize_str(self.as_str())"
      />
      <JsonSerde type={name} />
    </List>
  );
}

export function EnumsFile(props: { contracts: RustContracts }): Children {
  const { contracts } = props;
  return (
    <List doubleHardline>
      {contracts.fileHeader()}
      {[
        "use super::super::wire::{json_serde, Wire, WireError, WireResult};",
        "use serde::Serializer;",
        "use serde_json::value::RawValue;",
        "use std::fmt;",
      ].join("\n")}
      <For each={contracts.declarations("enum")} doubleHardline>
        {(declaration) => enumDeclaration(contracts, declaration)}
      </For>
    </List>
  );
}
