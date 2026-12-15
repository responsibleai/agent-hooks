// Copyright (c) Microsoft. All rights reserved.

// Stopgaps for Rust syntax @alloy-js/rust does not cover yet. Remove each once alloy-rust ships the equivalent.

import { For, Indent, List, type Children } from "@alloy-js/core";
import { Declaration, DeriveAttribute, DocComment, Name } from "@alloy-js/rust";

// rustfmt's `fn_call_width` and `array_width`: argument lists and array literals wider than this break even when the
// line fits. alloy-rust only breaks at the print width (its doc IR has no way to cap a group's flat width).
const SHORT_WIDTH = 60;

/** Whether rustfmt breaks a list whose flat contents are `text`. */
export function exceedsShortWidth(text: string): boolean {
  return text.length > SHORT_WIDTH;
}

/** Breaks the enclosing group when `items` are all text wider than {@link SHORT_WIDTH} in total. */
function breakWhenWide(items: readonly Children[]): Children {
  if (!items.every((item) => typeof item === "string")) return undefined;
  return exceedsShortWidth(items.join(", ")) && <breakParent />;
}

/** An array literal `[a, b, c]`. alloy-rust has no array expression. */
export function ArrayExpression(props: { items: readonly Children[] }): Children {
  return (
    <group>
      [
      <Indent softline trailingBreak>
        <For each={props.items} comma line ender={<ifBreak>,</ifBreak>}>
          {(item) => item}
        </For>
      </Indent>
      ]{breakWhenWide(props.items)}
    </group>
  );
}

/** A slice reference `&[a, b, c]` of text items. */
const sliceText = (items: readonly string[]) => `&[${items.join(", ")}]`;

/**
 * A call whose only argument is a block-like expression (struct literal, array), which rustfmt overflows so the
 * delimiters hug it: `Err(vec![Foo {` ... `}])`. alloy-rust's `FunctionCallExpression` and `MacroCall` instead break the
 * argument onto its own line.
 */
export function HuggedCall(props: { target: Children; open?: string; close?: string; children: Children }): Children {
  return (
    <>
      {props.target}
      {props.open ?? "("}
      {props.children}
      {props.close ?? ")"}
    </>
  );
}

/**
 * A call whose arguments are text or `&[...]` slices (given as item arrays), breaking one argument per line when they
 * are wider than {@link SHORT_WIDTH}. A single slice argument hugs the parentheses, as rustfmt overflows it.
 */
export function CallExpression(props: {
  target: Children;
  args: readonly (string | readonly string[])[];
  /** Breaks the arguments regardless of width. */
  force?: boolean;
}): Children {
  const [only] = props.args;
  if (props.args.length === 1 && typeof only !== "string") {
    return (
      <HuggedCall target={props.target} open="(&" close=")">
        <ArrayExpression items={only} />
      </HuggedCall>
    );
  }
  const args = props.args.map((arg) =>
    typeof arg === "string" ? (
      arg
    ) : (
      <>
        &<ArrayExpression items={arg} />
      </>
    ),
  );
  return (
    <>
      {props.target}
      <group>
        (
        <Indent softline trailingBreak>
          <For each={args} comma line ender={<ifBreak>,</ifBreak>}>
            {(arg) => arg}
          </For>
        </Indent>
        )
        {props.force ? (
          <breakParent />
        ) : (
          breakWhenWide(props.args.map((arg) => (typeof arg === "string" ? arg : sliceText(arg))))
        )}
      </group>
    </>
  );
}

/**
 * `pub trait <name>: A + B + ... {}`. When the bounds break, rustfmt puts them on indented lines and the empty body on
 * its own lines; alloy-rust's `TraitDeclaration` keeps `{}` after the last bound.
 */
export function MarkerTrait(props: { name: string; doc?: string; supertraits: readonly string[] }): Children {
  return (
    <Declaration
      name={props.name}
      nameKind="trait"
      pub
      doc={props.doc ? <DocComment>{props.doc}</DocComment> : undefined}
    >
      <group>
        {"trait "}
        <Name />
        {":"}
        <indent>
          <br />
          <List
            joiner={
              <>
                <br />
                {"+ "}
              </>
            }
          >
            {[...props.supertraits]}
          </List>
        </indent>
        <br />
        {"{"}
        <sbr />
        {"}"}
      </group>
    </Declaration>
  );
}

/**
 * `impl<T> <trait> for T where T: A + B + ... + ?Sized {}`. alloy-rust's `whereClause` takes predicates as text, so it
 * cannot break a long bound list the way rustfmt does.
 */
export function BlanketImpl(props: { trait: string; bounds: readonly string[] }): Children {
  return (
    <group>
      {`impl<T> ${props.trait} for T where`}
      <indent>
        <br />
        {"T: "}
        <List
          joiner={
            <indent>
              <br />
              {"+ "}
            </indent>
          }
        >
          {[...props.bounds, "?Sized"]}
        </List>
      </indent>
      <br />
      {"{"}
      <sbr />
      {"}"}
    </group>
  );
}

/**
 * `pattern => expression,` when it fits, otherwise `pattern => { expression }` with the expression on its own line, as
 * rustfmt lays out arms. alloy-rust's `MatchArm` keeps the expression inline and lets it overflow.
 */
export function FittedMatchArm(props: { pattern: Children; children: Children }): Children {
  return (
    <group>
      {props.pattern}
      {" => "}
      <ifBreak flatContents={<>{props.children},</>}>
        {"{"}
        <indent>
          <line />
          {props.children}
        </indent>
        <line />
        {"}"}
      </ifBreak>
    </group>
  );
}

/**
 * `pub struct <name> {}`. alloy-core's `Block` breaks an empty body onto two lines (`{` and `}` with a blank line
 * between) once the declaration overflows the print width, where rustfmt keeps `{}`.
 */
export function EmptyStruct(props: { name: string; doc?: string; derives: readonly string[] }): Children {
  return (
    <Declaration
      name={props.name}
      nameKind="struct"
      pub
      doc={props.doc ? <DocComment>{props.doc}</DocComment> : undefined}
      attributes={[<DeriveAttribute traits={props.derives} />]}
    >
      {"struct "}
      <Name />
      {" {}"}
    </Declaration>
  );
}
