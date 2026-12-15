// Copyright (c) Microsoft. All rights reserved.

// Item compositions every generated file uses: the wire codec impls and std conversion traits.

import { For, List, type Children } from "@alloy-js/core";
import { CallExpression, exceedsShortWidth, FittedMatchArm } from "./alloy-gaps.js";
import {
  AssociatedType,
  FunctionCallExpression,
  FunctionDeclaration,
  ImplBlock,
  MacroCall,
  MatchExpression,
  StructExpression,
  FieldInit,
} from "@alloy-js/rust";

/** `return Err(<error>(<message>));` */
export function ReturnErr(props: { error: string; message: string }): Children {
  // rustfmt measures `<error>(<message>)` as the argument of `Err(` and overflows the break into the inner call.
  const inner = (
    <CallExpression
      target={props.error}
      args={[props.message]}
      force={exceedsShortWidth(`${props.error}(${props.message})`)}
    />
  );
  return (
    <>
      return <FunctionCallExpression target="Err" args={[inner]} />;
    </>
  );
}

/** `json_serde!(<type>);`: derives serde through the wire codec. */
export function JsonSerde(props: { type: Children }): Children {
  return (
    <>
      <MacroCall name="json_serde" args={[props.type]} />;
    </>
  );
}

/** `impl Wire for <type>` with the given decode and encode bodies. */
export function WireImpl(props: {
  type: Children;
  decode: Children;
  encode: Children;
  budget: "budget" | "_budget";
}): Children {
  return (
    <ImplBlock type={props.type} trait="Wire">
      <List doubleHardline>
        <FunctionDeclaration
          name="decode"
          parameters={[{ name: "raw", type: "&RawValue" }]}
          returnType="WireResult<Self>"
        >
          {props.decode}
        </FunctionDeclaration>
        <FunctionDeclaration
          name="encode"
          typeParameters={[{ name: "S", bounds: ["Serializer"] }]}
          receiver="&self"
          parameters={[
            { name: "serializer", type: "S" },
            { name: props.budget, type: "usize" },
          ]}
          returnType="Result<S::Ok, S::Error>"
        >
          {props.encode}
        </FunctionDeclaration>
      </List>
    </ImplBlock>
  );
}

/** `impl fmt::Display for <type>` writing `body` to `formatter`. */
export function DisplayImpl(props: { type: Children; children: Children }): Children {
  return (
    <ImplBlock type={props.type} trait="fmt::Display">
      <FunctionDeclaration
        name="fmt"
        receiver="&self"
        parameters={[{ name: "formatter", type: "&mut fmt::Formatter<'_>" }]}
        returnType="fmt::Result"
      >
        {props.children}
      </FunctionDeclaration>
    </ImplBlock>
  );
}

/** A conversion trait impl (`From`, `TryFrom`, `FromStr`, ...) with a single method. */
export function ConversionImpl(props: {
  type: Children;
  trait: Children;
  method: string;
  parameter: string;
  returnType: string;
  error?: { name: "Error" | "Err"; type: string };
  children: Children;
}): Children {
  return (
    <ImplBlock type={props.type} trait={props.trait}>
      <List doubleHardline>
        {props.error && <AssociatedType name={props.error.name}>{props.error.type}</AssociatedType>}
        <FunctionDeclaration
          name={props.method}
          parameters={[{ name: "value", type: props.parameter }]}
          returnType={props.returnType}
        >
          {props.children}
        </FunctionDeclaration>
      </List>
    </ImplBlock>
  );
}

/** A `match` over `arms` (`[pattern, expression]` pairs) followed by the `children` arms. */
export function Match(props: { expression: Children; arms: [Children, Children][]; children?: Children }): Children {
  return (
    <MatchExpression expression={props.expression}>
      <List hardline>
        <For each={props.arms} hardline>
          {([pattern, body]) => <FittedMatchArm pattern={pattern}>{body}</FittedMatchArm>}
        </For>
        {props.children}
      </List>
    </MatchExpression>
  );
}

/** A struct literal of `[name, value]` fields (shorthand when `value` is omitted), optionally ending in `..spread`. */
export function StructLiteral(props: { type: Children; fields: [string, Children?][]; spread?: Children }): Children {
  return (
    <StructExpression type={props.type} spread={props.spread}>
      <For each={props.fields} comma hardline enderPunctuation>
        {([name, value]) =>
          value === undefined ? <FieldInit name={name} /> : <FieldInit name={name}>{value}</FieldInit>
        }
      </For>
    </StructExpression>
  );
}
