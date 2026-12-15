// Copyright (c) Microsoft. All rights reserved.

import { For, List, type Children } from "@alloy-js/core";
import {
  FunctionCallExpression,
  FunctionDeclaration,
  IfExpression,
  ImplBlock,
  MatchArm,
  MatchExpression,
} from "@alloy-js/rust";
import { StructLiteral } from "./common.js";
import type { PointMetadata } from "./contract.js";
import type { ModelDecl, RustContracts } from "./context.js";
import { fail, fieldName, ordered } from "./rust-syntax.js";

/** Fluent builders that verdict models and every response model offer, with the update they apply to `verdict`. */
const BUILDERS = [
  {
    name: "with_message",
    parameter: { name: "message", type: "impl Into<String>" },
    update: (v: string) => `${v}.message = Some(message.into());`,
  },
  {
    name: "with_warning",
    parameter: { name: "warning", type: "Warning" },
    update: (v: string) => `${v}.warnings.get_or_insert_with(Vec::new).push(warning);`,
  },
  {
    name: "with_result_label",
    parameter: { name: "label", type: "impl Into<String>" },
    // rustfmt keeps `self.result_labels` together but starts a new line after the bare `verdict` receiver.
    update: (v: string) =>
      `${v === "self" ? "self.result_labels" : `${v}\n    .result_labels`}\n    .get_or_insert_with(Vec::new)\n    .push(label.into());`,
  },
  {
    name: "with_evidence",
    parameter: { name: "evidence", type: "Evidence" },
    update: (v: string) => `${v}.evidence = Some(evidence);`,
  },
];

/** A `pub fn <name>(mut self, <parameter>) -> Self` fluent builder. */
function Builder(props: { name: string; parameter: { name: string; type: string }; doc?: string; children: Children }) {
  return (
    <FunctionDeclaration
      pub
      name={props.name}
      doc={props.doc}
      receiver="mut self"
      parameters={[props.parameter]}
      returnType="Self"
    >
      {props.children}
    </FunctionDeclaration>
  );
}

/** Fluent helpers on a verdict model (`AllowVerdict`, `DenyVerdict`, `*TransformVerdict`). */
function verdictHelpers(contracts: RustContracts, model: ModelDecl): Children {
  return (
    <ImplBlock type={contracts.get(model.name).name}>
      <List doubleHardline>
        <For each={BUILDERS} doubleHardline>
          {(builder) => (
            <Builder {...builder}>
              <List hardline>
                {builder.update("self")}
                self
              </List>
            </Builder>
          )}
        </For>
        {model.fields.some((f) => f.wireName === "approval") && (
          <Builder name="with_approval" parameter={{ name: "approval", type: "JsonObject" }}>
            <List hardline>
              {"self.approval = Some(approval);"}
              {"self"}
            </List>
          </Builder>
        )}
      </List>
    </ImplBlock>
  );
}

/** `<verdict union>::<variant>(Box::new(<literal>))` */
function BoxedVerdict(props: { union: string; variant: string; children: Children }): Children {
  return (
    <FunctionCallExpression
      target={`${props.union}::${props.variant}`}
      args={[<FunctionCallExpression target="Box::new" args={[props.children]} />]}
    />
  );
}

/** `Self { verdict: <verdict>, extensions: None, additional: BTreeMap::new() }` */
function ResponseLiteral(props: { verdict: Children }): Children {
  return (
    <StructLiteral
      type="Self"
      fields={[
        ["verdict", props.verdict],
        ["extensions", "None"],
        ["additional", "BTreeMap::new()"],
      ]}
    />
  );
}

/** A `Deny` verdict with `reason`, the given extra fields, and defaults for the rest. */
function DenyVerdictLiteral(props: { union: string; fields?: [string, Children][] }): Children {
  return (
    <BoxedVerdict union={props.union} variant="Deny">
      <StructLiteral
        type="DenyVerdict"
        fields={[["reason", "Some(reason.into())"], ...(props.fields ?? [])]}
        spread="DenyVerdict::default()"
      />
    </BoxedVerdict>
  );
}

/** Factories and fluent builders on an interception point's response model. */
function responseHelpers(contracts: RustContracts, point: PointMetadata, extensionsHasKeyPattern: boolean): Children {
  const response = contracts.get(point.responseModel);
  if (response.type.kind !== "model") fail(`expected model for ${point.responseModel}`);
  const verdictField = response.type.fields.find((f) => f.wireName === "verdict");
  if (!verdictField || verdictField.type.kind !== "ref") {
    fail(`expected verdict union on ${point.responseModel}`);
  }
  const verdictUnion = contracts.get(verdictField.type.name);
  if (verdictUnion.type.kind !== "union") fail(`expected union for ${verdictField.type.name}`);
  const union = verdictUnion.name;
  const transformTag = verdictUnion.type.tag.values.find((v) => v.value === "transform");
  const variants = transformTag ? ["Allow", "Deny", "Transform"] : ["Allow", "Deny"];
  const reason = [{ name: "reason", type: "impl Into<String>" }];
  const extensionParameters = [
    { name: "key", type: "impl Into<String>" },
    { name: "value", type: "Json" },
  ];

  return (
    <ImplBlock type={response.name}>
      <List doubleHardline>
        <FunctionDeclaration pub name="allow" doc="Creates a response that allows the action." returnType="Self">
          <ResponseLiteral verdict={`${union}::Allow(Box::default())`} />
        </FunctionDeclaration>
        <FunctionDeclaration
          pub
          name="deny"
          doc="Creates a response that denies the action."
          parameters={reason}
          returnType="Self"
        >
          <ResponseLiteral verdict={<DenyVerdictLiteral union={union} />} />
        </FunctionDeclaration>
        {point.allowsEscalate && (
          <FunctionDeclaration
            pub
            name="escalate"
            doc="Creates a response that denies the action as liftable by the approval seam (§9)."
            parameters={reason}
            returnType="Self"
          >
            <ResponseLiteral
              verdict={<DenyVerdictLiteral union={union} fields={[["approval", "Some(JsonObject::new())"]]} />}
            />
          </FunctionDeclaration>
        )}
        {transformTag && transformFactory(contracts, union, transformTag.variant)}
        <For each={BUILDERS} doubleHardline>
          {(builder) => (
            <Builder {...builder}>
              <List hardline>
                <MatchExpression expression="&mut self.verdict">
                  <For each={variants} hardline>
                    {(variant) => (
                      <MatchArm pattern={`${union}::${variant}(verdict)`} block>
                        {builder.update("verdict")}
                      </MatchArm>
                    )}
                  </For>
                </MatchExpression>
                self
              </List>
            </Builder>
          )}
        </For>
        {point.allowsEscalate && (
          <Builder
            name="with_approval"
            doc={
              "Attaches approver-facing metadata when this response carries a `Deny` verdict;\n" +
              "leaves non-deny verdicts unchanged."
            }
            parameter={{ name: "approval", type: "JsonObject" }}
          >
            <List hardline>
              <IfExpression condition={`let ${union}::Deny(verdict) = &mut self.verdict`}>
                verdict.approval = Some(approval);
              </IfExpression>
              self
            </List>
          </Builder>
        )}
        {extensionsHasKeyPattern ? (
          <FunctionDeclaration
            pub
            name="with_extension"
            receiver="mut self"
            parameters={extensionParameters}
            returnType="Result<Self, WireError>"
          >
            <List hardline>
              {"self.extensions\n    .get_or_insert_with(Extensions::new)\n    .insert(key, value)?;"}
              Ok(self)
            </List>
          </FunctionDeclaration>
        ) : (
          <FunctionDeclaration
            pub
            name="with_extension"
            receiver="mut self"
            parameters={extensionParameters}
            returnType="Self"
          >
            <List hardline>
              {"self.extensions\n    .get_or_insert_with(Extensions::new)\n    .insert(key.into(), value);"}
              self
            </List>
          </FunctionDeclaration>
        )}
      </List>
    </ImplBlock>
  );
}

/** `transform_<target>(<target>)`: a response proceeding with a replacement transform target. */
function transformFactory(contracts: RustContracts, union: string, variant: string): Children {
  const transformVerdict = contracts.get(variant);
  if (transformVerdict.type.kind !== "model") fail(`expected model for ${variant}`);
  const transformField = transformVerdict.type.fields.find((f) => f.wireName === "transform");
  if (!transformField || transformField.type.kind !== "ref") {
    fail(`expected transform model field on ${transformVerdict.name}`);
  }
  const transformModel = contracts.get(transformField.type.name);
  if (transformModel.type.kind !== "model" || transformModel.type.fields.length !== 1) {
    fail(`expected single-property transform model ${transformModel.name}`);
  }
  const [target] = transformModel.type.fields;
  const parameter = fieldName(target.wireName);
  return (
    <FunctionDeclaration
      pub
      name={`transform_${parameter}`}
      doc={`Creates a response that proceeds with a replacement \`${target.wireName}\` target.`}
      parameters={[{ name: parameter, type: contracts.rustType(target.type) }]}
      returnType="Self"
    >
      <ResponseLiteral
        verdict={
          <BoxedVerdict union={union} variant="Transform">
            <StructLiteral
              type={transformVerdict.name}
              fields={[
                ["reason", "None"],
                ["message", "None"],
                ["warnings", "None"],
                ["evidence", "None"],
                ["result_labels", "None"],
                [
                  "transform",
                  <StructLiteral
                    type={transformModel.name}
                    fields={[[parameter], ["additional", "BTreeMap::new()"]]}
                  />,
                ],
                ["additional", "BTreeMap::new()"],
              ]}
            />
          </BoxedVerdict>
        }
      />
    </FunctionDeclaration>
  );
}

/** `ApprovalRequest` helpers that build resolutions echoing its `context_identity` (§9). */
function approvalRequestHelpers(): Children {
  const resolution = (variant: string, fields: [string, Children?][]) => (
    <BoxedVerdict union="ApprovalResolution" variant={variant}>
      <StructLiteral
        type={`${variant}Resolution`}
        fields={[["context_identity", "self.context_identity.clone()"], ...fields, ["additional", "BTreeMap::new()"]]}
      />
    </BoxedVerdict>
  );
  const helper = (props: {
    name: string;
    doc: string;
    parameter?: { name: string; type: string };
    children: Children;
  }) => (
    <FunctionDeclaration
      pub
      name={props.name}
      doc={props.doc}
      receiver="&self"
      parameters={props.parameter && [props.parameter]}
      returnType="ApprovalResolution"
    >
      {props.children}
    </FunctionDeclaration>
  );
  return (
    <ImplBlock type="ApprovalRequest">
      <List doubleHardline>
        {helper({
          name: "approve",
          doc: "Creates an approval resolution lifting the deny, echoing `context_identity` (§9).",
          children: "self.approve_with(AllowVerdict::default())",
        })}
        {helper({
          name: "approve_with",
          doc: "Creates an approval resolution with a custom `AllowVerdict`, echoing `context_identity` (§9).",
          parameter: { name: "verdict", type: "AllowVerdict" },
          children: resolution("Approve", [["verdict"]]),
        })}
        {helper({
          name: "reject",
          doc: "Creates a rejection resolution upholding the deny, echoing `context_identity` (§9).",
          parameter: { name: "reason", type: "impl Into<String>" },
          children: (
            <FunctionCallExpression
              target="self.reject_with"
              args={[
                <StructLiteral
                  type="DenyVerdict"
                  fields={[["reason", "Some(reason.into())"]]}
                  spread="DenyVerdict::default()"
                />,
              ]}
            />
          ),
        })}
        {helper({
          name: "reject_with",
          doc: "Creates a rejection resolution with a custom `DenyVerdict`, echoing `context_identity` (§9).",
          parameter: { name: "verdict", type: "DenyVerdict" },
          children: resolution("Reject", [["verdict"]]),
        })}
        {helper({
          name: "unresolved",
          doc: "Creates an unresolved resolution when no approval decision was reached, echoing `context_identity` (§9).",
          children: resolution("Unresolved", []),
        })}
      </List>
    </ImplBlock>
  );
}

/** `responses.rs`: verdict and response builders for handler code. */
export function ResponsesFile(props: { contracts: RustContracts }): Children {
  const { contracts } = props;
  const { graph } = contracts;
  if (graph.points.length === 0) return contracts.fileHeader();

  const extensions = contracts.has("Extensions") ? contracts.get("Extensions").type : undefined;
  const extensionsHasKeyPattern =
    extensions?.kind === "alias" && extensions.type.kind === "record" && extensions.keyPattern !== undefined;
  const verdictModels = graph.declarations.filter(
    (d): d is ModelDecl =>
      d.kind === "model" &&
      (d.name === "AllowVerdict" || d.name === "DenyVerdict" || d.name.endsWith("TransformVerdict")),
  );

  return (
    <List doubleHardline>
      {contracts.fileHeader()}
      {[
        extensionsHasKeyPattern ? "use super::super::wire::{Json, WireError};" : "use super::super::wire::Json;",
        "use super::models::*;",
        "use std::collections::BTreeMap;",
      ].join("\n")}
      <For each={ordered(verdictModels, (m) => m.name)} doubleHardline>
        {(model) => verdictHelpers(contracts, model)}
      </For>
      <For each={graph.points} doubleHardline>
        {(point) => responseHelpers(contracts, point, extensionsHasKeyPattern)}
      </For>
      {contracts.has("ApprovalRequest") && contracts.has("ApprovalResolution") && approvalRequestHelpers()}
    </List>
  );
}
