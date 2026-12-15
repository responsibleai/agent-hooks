// Copyright (c) Microsoft. All rights reserved.

import { For, List, type Children } from "@alloy-js/core";
import {
  ConstDeclaration,
  Field,
  FunctionCallExpression,
  FunctionDeclaration,
  ImplBlock,
  MatchArm,
  StructDeclaration,
} from "@alloy-js/rust";
import { ArrayExpression } from "./alloy-gaps.js";
import { Match, StructLiteral } from "./common.js";
import type { PointMetadata } from "./contract.js";
import type { RustContracts } from "./context.js";
import { constName, rustString, typeName } from "./rust-syntax.js";

const DERIVES = ["Clone", "Copy", "Debug", "Eq", "PartialEq"];

/** A `pub struct` of `pub` fields deriving {@link DERIVES}. */
function MetadataStruct(props: { name: string; doc: string; fields: [name: string, type: string][] }): Children {
  return (
    <StructDeclaration name={props.name} doc={props.doc} kind="struct" pub derives={DERIVES}>
      <For each={props.fields} comma hardline enderPunctuation>
        {([name, type]) => <Field name={name} type={type} pub />}
      </For>
    </StructDeclaration>
  );
}

function metadataConst(point: PointMetadata): string {
  return `${constName(point.enumMemberName)}_METADATA`;
}

const strings = (values: readonly string[]) => (
  <>
    &<ArrayExpression items={values.map(rustString)} />
  </>
);

/** `const <POINT>_METADATA: InterceptionPointMetadata = ...;` */
function MetadataConst(props: { point: PointMetadata }): Children {
  const { point } = props;
  const target = point.transformTarget;
  return (
    <ConstDeclaration name={metadataConst(point)} type="InterceptionPointMetadata">
      <StructLiteral
        type="InterceptionPointMetadata"
        fields={[
          ["point", `InterceptionPoint::${typeName(point.enumMemberName)}`],
          ["wire_name", rustString(point.wireName)],
          ["schema_root", `SchemaRoot::${typeName(point.requestModel)}`],
          ["response_schema_root", `SchemaRoot::${typeName(point.responseModel)}`],
          [
            "transform_target",
            target === null ? (
              "None"
            ) : (
              <FunctionCallExpression
                target="Some"
                args={[
                  <StructLiteral
                    type="TransformTarget"
                    fields={[
                      ["member", rustString(target.member)],
                      ["path", strings(target.path)],
                    ]}
                  />,
                ]}
              />
            ),
          ],
          ["allows_escalate", String(point.allowsEscalate)],
          [
            "jcs_required_members",
            <>
              &
              <ArrayExpression
                items={point.jcsRequiredMembers.map((member) => (
                  <StructLiteral
                    type="JcsRequiredMember"
                    fields={[
                      ["key", rustString(member.key)],
                      [
                        "subfields",
                        member.subfields === null ? (
                          "None"
                        ) : (
                          <FunctionCallExpression target="Some" args={[strings(member.subfields)]} />
                        ),
                      ],
                    ]}
                  />
                ))}
              />
            </>,
          ],
        ]}
      />
    </ConstDeclaration>
  );
}

/** `points.rs`: per-point metadata the runtime looks up by `InterceptionPoint` or wire name. */
export function PointsFile(props: { contracts: RustContracts }): Children {
  const { contracts } = props;
  const { points } = contracts.graph;
  if (points.length === 0) return contracts.fileHeader();

  const metadataRef = "&'static InterceptionPointMetadata";
  return (
    <List doubleHardline>
      {contracts.fileHeader()}
      {"use super::enums::InterceptionPoint;\nuse super::validate::SchemaRoot;"}
      <MetadataStruct
        name="TransformTarget"
        doc="The hook transform property name and the request JSON path it replaces (§5)."
        fields={[
          ["member", "&'static str"],
          ["path", "&'static [&'static str]"],
        ]}
      />
      <MetadataStruct
        name="JcsRequiredMember"
        doc={
          "A required top-level member in the §10.2 `jcs-sha256` identity preimage.\n" +
          "When `subfields` is `Some`, only those required subfields of the object are\n" +
          "retained; when `None`, the member value is included whole."
        }
        fields={[
          ["key", "&'static str"],
          ["subfields", "Option<&'static [&'static str]>"],
        ]}
      />
      <MetadataStruct
        name="InterceptionPointMetadata"
        doc={
          "Metadata describing an interception point's wire name, schemas, transform\n" +
          "target, escalation eligibility, and §10.2 identity projection."
        }
        fields={[
          ["point", "InterceptionPoint"],
          ["wire_name", "&'static str"],
          ["schema_root", "SchemaRoot"],
          ["response_schema_root", "SchemaRoot"],
          ["transform_target", "Option<TransformTarget>"],
          ["allows_escalate", "bool"],
          ["jcs_required_members", "&'static [JcsRequiredMember]"],
        ]}
      />
      <For each={points} doubleHardline>
        {(point) => <MetadataConst point={point} />}
      </For>
      <ImplBlock type="InterceptionPointMetadata">
        <List doubleHardline>
          <ConstDeclaration
            pub
            name="ALL"
            type="&'static [InterceptionPointMetadata]"
            doc="Metadata for every interception point in §3 lifecycle order."
          >
            &<ArrayExpression items={points.map(metadataConst)} />
          </ConstDeclaration>
          <FunctionDeclaration
            pub
            const
            name="get"
            parameters={[{ name: "point", type: "InterceptionPoint" }]}
            returnType={metadataRef}
          >
            <Match
              expression="point"
              arms={points.map((point) => [
                `InterceptionPoint::${typeName(point.enumMemberName)}`,
                `&${metadataConst(point)}`,
              ])}
            />
          </FunctionDeclaration>
          <FunctionDeclaration
            pub
            name="from_wire_name"
            parameters={[{ name: "wire_name", type: "&str" }]}
            returnType={`Option<${metadataRef}>`}
          >
            <Match
              expression="wire_name"
              arms={points.map((point) => [rustString(point.wireName), `Some(&${metadataConst(point)})`])}
            >
              <MatchArm pattern="_">None</MatchArm>
            </Match>
          </FunctionDeclaration>
        </List>
      </ImplBlock>
      <ImplBlock type="InterceptionPoint">
        <FunctionDeclaration pub const name="metadata" receiver="self" returnType={metadataRef}>
          InterceptionPointMetadata::get(self)
        </FunctionDeclaration>
      </ImplBlock>
    </List>
  );
}
