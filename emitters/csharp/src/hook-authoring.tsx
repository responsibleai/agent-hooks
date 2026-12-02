// Copyright (c) Microsoft. All rights reserved.

import { Block, code, Declaration, For, List, Name, namekey, refkey, type Children } from "@alloy-js/core";
import * as cs from "@alloy-js/csharp";
import type { Model, Operation, Type } from "@typespec/compiler";
import * as ef from "@typespec/emitter-framework/csharp";
import { OperationHandler } from "./operation-handler.js";
import type { PointMetadataEntry } from "./point-metadata.js";

function unwrap(type: Type): Type {
  return type.kind === "ModelProperty" || type.kind === "UnionVariant" ? unwrap(type.type) : type;
}

/** `preToolCall` -> `IPreToolCallHook`: one optional interface per interception point. */
export function hookInterfaceName(
  operation: Operation,
  policy: ReturnType<typeof cs.createCSharpNamePolicy> = cs.createCSharpNamePolicy(),
): string {
  return `I${policy.getName(operation.name, "class")}Hook`;
}

/**
 * Split an interceptor into one single-method interface per point so hook
 * authors implement only the points they care about; the full interceptor
 * composes them.
 */
export function PointHookInterfaces(props: {
  name: string;
  operations: [Operation, string][];
  points: readonly PointMetadataEntry[];
}): Children {
  const policy = cs.useCSharpNamePolicy();
  const pointByRequest = new Map(props.points.map((entry) => [entry.requestModel, entry]));
  const hooks = props.operations.map(([operation, method]) => {
    const [requestParam] = operation.parameters.properties.values();
    const requestModel = requestParam ? unwrap(requestParam.type) : undefined;
    const entry = requestModel?.kind === "Model" ? pointByRequest.get(requestModel) : undefined;
    const doc = entry
      ? <cs.DocSummary>
          {code`Typed hook interface for the <see cref="InterceptionPoint.${policy.getName(entry.member.name, "enum-member")}" /> (<c>${entry.wireName}</c>) interception point.`}
        </cs.DocSummary>
      : <cs.DocSummary>{code`Typed hook interface for the <c>${operation.name}</c> interception point.`}</cs.DocSummary>;
    return {
      operation,
      method,
      name: hookInterfaceName(operation, policy),
      key: refkey(operation, "hook-interface"),
      doc,
    };
  });
  const hookMarkerSymbol = cs.createNamedTypeSymbol("IHook", "interface", {
    namePolicy: policy.for("interface"),
  });
  const hookRequestSymbol = cs.createNamedTypeSymbol("IHookRequest", "interface", {
    namePolicy: policy.for("interface"),
  });
  const compositeSymbol = cs.createNamedTypeSymbol(props.name, "interface", {
    namePolicy: policy.for("interface"),
  });
  return (
    <List doubleHardline>
      <Declaration symbol={hookRequestSymbol}>
        <cs.DocComment>
          <cs.DocSummary>
            Common interface implemented by all typed per-point candidate requests.
          </cs.DocSummary>
        </cs.DocComment>
        <hbr />
        {code`public interface ${<Name />}`}
        <hbr />
        <Block>
          <List doubleHardline>
            <>{code`/// <summary>Gets the specification wire version string.</summary>`}<hbr />string Spec {"{ get; }"}</>
            <>{code`/// <summary>Gets the RFC 3339 timestamp string.</summary>`}<hbr />string Timestamp {"{ get; }"}</>
            <>{code`/// <summary>Gets the monotonic per-session sequence number.</summary>`}<hbr />long Sequence {"{ get; }"}</>
            <>{code`/// <summary>Gets the agent metadata.</summary>`}<hbr />ContextMetadataAgent Agent {"{ get; }"}</>
            <>{code`/// <summary>Gets the session metadata.</summary>`}<hbr />ContextMetadataSession Session {"{ get; }"}</>
            <>{code`/// <summary>Gets the interception point for this request.</summary>`}<hbr />InterceptionPoint InterceptionPoint {"{ get; }"}</>
            <>{code`/// <summary>Gets optional namespaced extensions.</summary>`}<hbr />Extensions? Extensions {"{ get; }"}</>
          </List>
        </Block>
      </Declaration>
      <Declaration symbol={hookMarkerSymbol}>
        <cs.DocComment>
          <cs.DocSummary>
            {code`Marker interface implemented by all typed per-point hook interfaces and <see cref="${props.name}" />.`}
          </cs.DocSummary>
        </cs.DocComment>
        <hbr />
        {code`public interface ${<Name />};`}
      </Declaration>
      <For each={hooks} doubleHardline>
        {(hook) => {
          const hookSymbol = cs.createNamedTypeSymbol(hook.name, "interface", {
            namePolicy: policy.for("interface"),
            refkeys: hook.key,
          });
          return (
            <Declaration symbol={hookSymbol}>
              <cs.DocComment>{hook.doc}</cs.DocComment>
              <hbr />
              {code`public interface ${<Name />} : IHook`}
              <hbr />
              <Block>
                <OperationHandler type={hook.operation} name={hook.method} />
              </Block>
            </Declaration>
          );
        }}
      </For>
      <Declaration symbol={compositeSymbol}>
        <cs.DocComment>
          <cs.DocSummary>
            Composite hook interface combining all per-point hook interfaces for interceptors that handle every interception point.
          </cs.DocSummary>
        </cs.DocComment>
        <hbr />
        {code`public interface ${<Name />} : ${<For each={hooks} joiner=", ">{(hook) => hook.key}</For>};`}
      </Declaration>
    </List>
  );
}

type VerdictKind = "allow" | "deny" | "transform";

function verdictVariants(response: Model): [VerdictKind, Model][] {
  const verdict = unwrap(response.properties.get("verdict")!.type);
  if (verdict.kind !== "Union") throw new Error(`${response.name}.verdict must be a union.`);
  return [...verdict.variants.values()].map((variant) => {
    const model = unwrap(variant.type);
    const decision = model.kind === "Model" ? unwrap(model.properties.get("decision")?.type ?? model) : model;
    const value = decision.kind === "String" ? decision.value
      : decision.kind === "EnumMember" ? decision.value ?? decision.name : undefined;
    if (model.kind !== "Model" || (value !== "allow" && value !== "deny" && value !== "transform")) {
      throw new Error(`Unsupported verdict variant in ${response.name}; add a response factory for it.`);
    }
    return [value, model];
  });
}

function ResponseFactoryMethod(props: {
  response: Model;
  responseName: string;
  wireName: string;
  kind: VerdictKind;
  verdict: Model;
  names: ReadonlyMap<Type, string>;
}): Children {
  const policy = cs.useCSharpNamePolicy();
  const self = <ef.TypeExpression type={props.response} />;
  const verdict = <ef.TypeExpression type={props.verdict} />;

  if (props.kind === "allow") {
    const reasonKey = refkey();
    const messageKey = refkey();
    const warningsKey = refkey();
    const resultLabelsKey = refkey();
    const evidenceKey = refkey();
    const extensionsKey = refkey();
    return (
      <cs.Method
        public
        static
        name="Allow"
        returns={self}
        parameters={[
          { name: "reason", type: "string", optional: true, default: "null", refkey: reasonKey },
          { name: "message", type: "string", optional: true, default: "null", refkey: messageKey },
          { name: "warnings", type: "Warning[]", optional: true, default: "null", refkey: warningsKey },
          { name: "resultLabels", type: "string[]", optional: true, default: "null", refkey: resultLabelsKey },
          { name: "evidence", type: "Evidence", optional: true, default: "null", refkey: evidenceKey },
          { name: "extensions", type: "Extensions", optional: true, default: "null", refkey: extensionsKey },
        ]}
        expression
        doc={
          <List hardline>
            <cs.DocSummary>Creates a response that allows the action.</cs.DocSummary>
            <cs.DocParam name="reason">Optional machine-readable reason identifier.</cs.DocParam>
            <cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>
            <cs.DocParam name="warnings">Optional warnings attached to the verdict.</cs.DocParam>
            <cs.DocParam name="resultLabels">Optional result labels attached to the verdict.</cs.DocParam>
            <cs.DocParam name="evidence">Optional offline-verifiable evidence attached to the verdict.</cs.DocParam>
            <cs.DocParam name="extensions">Optional namespaced response extensions.</cs.DocParam>
            <cs.DocReturns>{code`A new <see cref="${props.responseName}" /> carrying an <see cref="AllowVerdict" />.`}</cs.DocReturns>
          </List>
        }
      >
        {code`new() { Verdict = new ${verdict} { Reason = ${reasonKey}, Message = ${messageKey}, Warnings = ${warningsKey}, ResultLabels = ${resultLabelsKey}, Evidence = ${evidenceKey} }, Extensions = ${extensionsKey} }`}
      </cs.Method>
    );
  }

  if (props.kind === "deny") {
    const reasonKey = refkey();
    const messageKey = refkey();
    const warningsKey = refkey();
    const evidenceKey = refkey();
    const extensionsKey = refkey();
    const denyMethod = (
      <cs.Method
        public
        static
        name="Deny"
        returns={self}
        parameters={[
          { name: "reason", type: "string", refkey: reasonKey },
          { name: "message", type: "string", optional: true, default: "null", refkey: messageKey },
          { name: "warnings", type: "Warning[]", optional: true, default: "null", refkey: warningsKey },
          { name: "evidence", type: "Evidence", optional: true, default: "null", refkey: evidenceKey },
          { name: "extensions", type: "Extensions", optional: true, default: "null", refkey: extensionsKey },
        ]}
        doc={
          <List hardline>
            <cs.DocSummary>Creates a response that denies the action.</cs.DocSummary>
            <cs.DocParam name="reason">Machine-readable reason identifier.</cs.DocParam>
            <cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>
            <cs.DocParam name="warnings">Optional warnings attached to the verdict.</cs.DocParam>
            <cs.DocParam name="evidence">Optional offline-verifiable evidence attached to the verdict.</cs.DocParam>
            <cs.DocParam name="extensions">Optional namespaced response extensions.</cs.DocParam>
            <cs.DocReturns>{code`A new <see cref="${props.responseName}" /> carrying a <see cref="DenyVerdict" />.`}</cs.DocReturns>
            {code`<exception cref="ArgumentNullException"><paramref name="reason" /> is <see langword="null" />.</exception>`}
          </List>
        }
      >
        {code`
          ArgumentNullException.ThrowIfNull(${reasonKey});
          return new() { Verdict = new ${verdict} { Reason = ${reasonKey}, Message = ${messageKey}, Warnings = ${warningsKey}, Evidence = ${evidenceKey} }, Extensions = ${extensionsKey} };
        `}
      </cs.Method>
    );
    // §9: approval is never consulted at agent_shutdown, so omit Escalate there.
    const approvalProperty = props.verdict.properties.get("approval");
    if (props.wireName === "agent_shutdown" || !approvalProperty) {
      return denyMethod;
    }
    const approvalType = unwrap(approvalProperty.type);
    const approvalRef = <ef.TypeExpression type={approvalType} />;
    const approvalName = props.names.get(approvalType) ?? "JsonMap";
    const escalateReasonKey = refkey();
    const escalateMessageKey = refkey();
    const escalateApprovalKey = refkey();
    const escalateWarningsKey = refkey();
    const escalateEvidenceKey = refkey();
    const escalateExtensionsKey = refkey();
    return (
      <List doubleHardline>
        {denyMethod}
        <cs.Method
          public
          static
          name="Escalate"
          returns={self}
          parameters={[
            { name: "reason", type: "string", refkey: escalateReasonKey },
            { name: "message", type: "string", optional: true, default: "null", refkey: escalateMessageKey },
            { name: "approval", type: approvalRef, optional: true, default: "null", refkey: escalateApprovalKey },
            { name: "warnings", type: "Warning[]", optional: true, default: "null", refkey: escalateWarningsKey },
            { name: "evidence", type: "Evidence", optional: true, default: "null", refkey: escalateEvidenceKey },
            { name: "extensions", type: "Extensions", optional: true, default: "null", refkey: escalateExtensionsKey },
          ]}
          doc={
            <List hardline>
              <cs.DocSummary>Creates a response that denies the action as liftable by the approval seam (§9).</cs.DocSummary>
              <cs.DocParam name="reason">Machine-readable reason identifier.</cs.DocParam>
              <cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>
              <cs.DocParam name="approval">{code`Optional approver-facing metadata; defaults to an empty <see cref="${approvalName}" /> when <see langword="null" />.`}</cs.DocParam>
              <cs.DocParam name="warnings">Optional warnings attached to the verdict.</cs.DocParam>
              <cs.DocParam name="evidence">Optional offline-verifiable evidence attached to the verdict.</cs.DocParam>
              <cs.DocParam name="extensions">Optional namespaced response extensions.</cs.DocParam>
              <cs.DocReturns>{code`A new <see cref="${props.responseName}" /> carrying a liftable <see cref="DenyVerdict" />.`}</cs.DocReturns>
              {code`<exception cref="ArgumentNullException"><paramref name="reason" /> is <see langword="null" />.</exception>`}
            </List>
          }
        >
          {code`
            ArgumentNullException.ThrowIfNull(${escalateReasonKey});
            return new() { Verdict = new ${verdict} { Reason = ${escalateReasonKey}, Message = ${escalateMessageKey}, Approval = ${escalateApprovalKey} ?? new ${approvalRef}(), Warnings = ${escalateWarningsKey}, Evidence = ${escalateEvidenceKey} }, Extensions = ${escalateExtensionsKey} };
          `}
        </cs.Method>
      </List>
    );
  }

  const transform = unwrap(props.verdict.properties.get("transform")!.type) as Model;
  const [member] = transform.properties.values();
  const memberName = policy.getName(member.name, "class");
  const memberType = unwrap(member.type);
  const paramName = policy.getName(member.name, "parameter");
  const paramKey = refkey();
  const reasonKey = refkey();
  const messageKey = refkey();
  const warningsKey = refkey();
  const resultLabelsKey = refkey();
  const evidenceKey = refkey();
  const extensionsKey = refkey();
  const element = memberType.kind === "Intrinsic" && memberType.name === "unknown";
  const docItems: Children[] = [
    <cs.DocSummary>
      {code`Creates a response that proceeds with <paramref name="${paramName}" /> replacing the whole <c>${member.name}</c> target.`}
    </cs.DocSummary>,
    <cs.DocParam name={paramName}>{code`The replacement value for the <c>${member.name}</c> target.`}</cs.DocParam>,
    <cs.DocParam name="reason">Optional machine-readable reason identifier.</cs.DocParam>,
    <cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>,
    <cs.DocParam name="warnings">Optional warnings attached to the verdict.</cs.DocParam>,
    <cs.DocParam name="resultLabels">Optional result labels attached to the verdict.</cs.DocParam>,
    <cs.DocParam name="evidence">Optional offline-verifiable evidence attached to the verdict.</cs.DocParam>,
    <cs.DocParam name="extensions">Optional namespaced response extensions.</cs.DocParam>,
    <cs.DocReturns>{code`A new <see cref="${props.responseName}" /> carrying a transform verdict.`}</cs.DocReturns>,
  ];
  if (!element) {
    docItems.push(
      code`<exception cref="ArgumentNullException"><paramref name="${paramName}" /> is <see langword="null" />.</exception>`,
    );
  }
  return (
    <cs.Method
      public
      static
      name={`Transform${memberName}`}
      returns={self}
      parameters={[
        { name: member.name, type: <ef.TypeExpression type={memberType} />, refkey: paramKey },
        { name: "reason", type: "string", optional: true, default: "null", refkey: reasonKey },
        { name: "message", type: "string", optional: true, default: "null", refkey: messageKey },
        { name: "warnings", type: "Warning[]", optional: true, default: "null", refkey: warningsKey },
        { name: "resultLabels", type: "string[]", optional: true, default: "null", refkey: resultLabelsKey },
        { name: "evidence", type: "Evidence", optional: true, default: "null", refkey: evidenceKey },
        { name: "extensions", type: "Extensions", optional: true, default: "null", refkey: extensionsKey },
      ]}
      expression={element}
      doc={<List hardline>{docItems}</List>}
    >
      {element
        ? code`new() { Verdict = new ${verdict} { Transform = new() { ${memberName} = ${paramKey}.Clone() }, Reason = ${reasonKey}, Message = ${messageKey}, Warnings = ${warningsKey}, ResultLabels = ${resultLabelsKey}, Evidence = ${evidenceKey} }, Extensions = ${extensionsKey} }`
        : code`
            ArgumentNullException.ThrowIfNull(${paramKey});
            return new() { Verdict = new ${verdict} { Transform = new() { ${memberName} = ${paramKey} }, Reason = ${reasonKey}, Message = ${messageKey}, Warnings = ${warningsKey}, ResultLabels = ${resultLabelsKey}, Evidence = ${evidenceKey} }, Extensions = ${extensionsKey} };
          `}
    </cs.Method>
  );
}

/** Static Allow/Deny/Escalate/Transform{Member} factories on each point's generated response type. */
export function ResponseFactories(props: {
  entries: readonly PointMetadataEntry[];
  names: ReadonlyMap<Type, string>;
}): Children {
  const policy = cs.useCSharpNamePolicy();
  return (
    <For each={props.entries} doubleHardline>
      {(entry) => {
        const responseName = props.names.get(entry.responseModel) ?? policy.getName(entry.responseModel.name, "class");
        return (
          <cs.ClassDeclaration
            public
            sealed
            partial
            name={namekey(responseName, { ignoreNameConflict: true })}
          >
            <For each={verdictVariants(entry.responseModel)} doubleHardline>
              {([kind, verdict]) => (
                <ResponseFactoryMethod
                  response={entry.responseModel}
                  responseName={responseName}
                  wireName={entry.wireName}
                  kind={kind}
                  verdict={verdict}
                  names={props.names}
                />
              )}
            </For>
          </cs.ClassDeclaration>
        );
      }}
    </For>
  );
}

/** Typed convenience accessors on LiftableDeny over AdditionalProperties (§9). */
export function LiftableDenyHelpers(props: {
  model: Model;
  names: ReadonlyMap<Type, string>;
}): Children {
  const policy = cs.useCSharpNamePolicy();
  const name = props.names.get(props.model) ?? policy.getName(props.model.name, "class");
  return (
    <cs.ClassDeclaration
      public
      sealed
      partial
      name={namekey(name, { ignoreNameConflict: true })}
    >
      <List doubleHardline>
        <cs.Property
          public
          name="Reason"
          type="string?"
          get={code`return AdditionalProperties.TryGetValue("reason", out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;`}
          attributes={[<cs.Attribute name="JsonIgnore" />]}
          doc={<cs.DocSummary>Gets the machine-readable deny reason when present.</cs.DocSummary>}
        />
        <cs.Property
          public
          name="Message"
          type="string?"
          get={code`return AdditionalProperties.TryGetValue("message", out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;`}
          attributes={[<cs.Attribute name="JsonIgnore" />]}
          doc={<cs.DocSummary>Gets the human-readable deny message when present.</cs.DocSummary>}
        />
        <cs.Property
          public
          name="Approval"
          type="JsonElement?"
          get={code`return AdditionalProperties.TryGetValue("approval", out var value) && value.ValueKind == JsonValueKind.Object ? value : null;`}
          attributes={[<cs.Attribute name="JsonIgnore" />]}
          doc={<cs.DocSummary>Gets the approver-facing metadata JSON object when present.</cs.DocSummary>}
        />
      </List>
    </cs.ClassDeclaration>
  );
}

/** Approve/Reject/Unresolved helpers on ApprovalRequest that echo ContextIdentity automatically (§9). */
export function ApprovalRequestHelpers(props: {
  operation: Operation;
  names: ReadonlyMap<Type, string>;
}): Children {
  const policy = cs.useCSharpNamePolicy();
  const [requestParam] = props.operation.parameters.properties.values();
  const requestModel = requestParam ? unwrap(requestParam.type) : undefined;
  const resolutionUnion = unwrap(props.operation.returnType);
  if (requestModel?.kind !== "Model" || resolutionUnion.kind !== "Union") {
    throw new Error("Approval resolver operation must map ApprovalRequest to ApprovalResolution.");
  }

  const variants = new Map<string, Model>();
  for (const variant of resolutionUnion.variants.values()) {
    const model = unwrap(variant.type);
    if (model.kind !== "Model") continue;
    const outcome = model.properties.get("outcome") ? unwrap(model.properties.get("outcome")!.type) : undefined;
    const value = outcome?.kind === "String" ? outcome.value
      : outcome?.kind === "EnumMember" ? outcome.value ?? outcome.name : undefined;
    if (typeof value === "string") variants.set(value, model);
  }

  const approveModel = variants.get("approve");
  const rejectModel = variants.get("reject");
  const unresolvedModel = variants.get("unresolved");
  if (!approveModel || !rejectModel || !unresolvedModel) {
    throw new Error("ApprovalResolution must define approve, reject, and unresolved variants.");
  }

  const approveVerdict = unwrap(approveModel.properties.get("verdict")!.type);
  const rejectVerdict = unwrap(rejectModel.properties.get("verdict")!.type);
  const requestName = props.names.get(requestModel) ?? policy.getName(requestModel.name, "class");
  const resolutionRef = <ef.TypeExpression type={resolutionUnion} />;
  const approveReasonKey = refkey();
  const approveMessageKey = refkey();
  const rejectReasonKey = refkey();
  const rejectMessageKey = refkey();

  return (
    <cs.ClassDeclaration
      public
      sealed
      partial
      name={namekey(requestName, { ignoreNameConflict: true })}
    >
      <List doubleHardline>
        <cs.Method
          public
          name="Approve"
          returns={resolutionRef}
          expression
          parameters={[
            { name: "reason", type: "string", optional: true, default: "null", refkey: approveReasonKey },
            { name: "message", type: "string", optional: true, default: "null", refkey: approveMessageKey },
          ]}
          doc={
            <List hardline>
              <cs.DocSummary>{code`Creates an approval resolution that lifts the deny, echoing <see cref="ContextIdentity" /> (§9).`}</cs.DocSummary>
              <cs.DocParam name="reason">Optional machine-readable reason identifier.</cs.DocParam>
              <cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>
              <cs.DocReturns>{code`A new <see cref="${props.names.get(approveModel) ?? "ApproveResolution"}" /> carrying an <see cref="${props.names.get(approveVerdict) ?? "AllowVerdict"}" />.`}</cs.DocReturns>
            </List>
          }
        >
          {code`new ${<ef.TypeExpression type={approveModel} />} { ContextIdentity = ContextIdentity, Verdict = new ${<ef.TypeExpression type={approveVerdict} />} { Reason = ${approveReasonKey}, Message = ${approveMessageKey} } }`}
        </cs.Method>
        <cs.Method
          public
          name="Reject"
          returns={resolutionRef}
          parameters={[
            { name: "reason", type: "string", refkey: rejectReasonKey },
            { name: "message", type: "string", optional: true, default: "null", refkey: rejectMessageKey },
          ]}
          doc={
            <List hardline>
              <cs.DocSummary>{code`Creates a rejection resolution that upholds the deny, echoing <see cref="ContextIdentity" /> (§9).`}</cs.DocSummary>
              <cs.DocParam name="reason">Machine-readable reason identifier.</cs.DocParam>
              <cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>
              <cs.DocReturns>{code`A new <see cref="${props.names.get(rejectModel) ?? "RejectResolution"}" /> carrying a <see cref="${props.names.get(rejectVerdict) ?? "DenyVerdict"}" />.`}</cs.DocReturns>
              {code`<exception cref="ArgumentNullException"><paramref name="reason" /> is <see langword="null" />.</exception>`}
            </List>
          }
        >
          {code`
            ArgumentNullException.ThrowIfNull(${rejectReasonKey});
            return new ${<ef.TypeExpression type={rejectModel} />} { ContextIdentity = ContextIdentity, Verdict = new ${<ef.TypeExpression type={rejectVerdict} />} { Reason = ${rejectReasonKey}, Message = ${rejectMessageKey} } };
          `}
        </cs.Method>
        <cs.Method
          public
          name="Unresolved"
          returns={resolutionRef}
          expression
          doc={
            <List hardline>
              <cs.DocSummary>{code`Creates an unresolved resolution when no approval decision was reached, echoing <see cref="ContextIdentity" /> (§9).`}</cs.DocSummary>
              <cs.DocReturns>{code`A new <see cref="${props.names.get(unresolvedModel) ?? "UnresolvedResolution"}" />.`}</cs.DocReturns>
            </List>
          }
        >
          {code`new ${<ef.TypeExpression type={unresolvedModel} />} { ContextIdentity = ContextIdentity }`}
        </cs.Method>
      </List>
    </cs.ClassDeclaration>
  );
}
