// Copyright (c) Microsoft. All rights reserved.

import {
  Block, code, Declaration, For, join, List, Name, namekey, refkey, Scope,
  type Children, type Refkey,
} from "@alloy-js/core";
import * as cs from "@alloy-js/csharp";
import type { Model, Operation, Type } from "@typespec/compiler";
import { useTsp } from "@typespec/emitter-framework";
import * as ef from "@typespec/emitter-framework/csharp";
import { OperationHandler } from "./operation-handler.js";
import type { PointMetadataEntry } from "./point-metadata.js";

export const HOOK_INTERFACE_NAME = "IHook";
export const HOOK_REQUEST_INTERFACE_NAME = "IHookRequest";

const HOOK_REQUEST_PROPERTIES = [
  "spec",
  "timestamp",
  "sequence",
  "agent",
  "session",
  "interception_point",
  "extensions",
] as const;

function unwrap(type: Type): Type {
  return type.kind === "ModelProperty" || type.kind === "UnionVariant" ? unwrap(type.type) : type;
}

function escapeXmlDoc(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * C# interface declaration with base interfaces (`@alloy-js/csharp`'s
 * `InterfaceDeclaration` does not yet accept `interfaceTypes`).
 */
function DerivedInterfaceDeclaration(props: {
  name: string;
  refkey?: Refkey;
  interfaceTypes: Children[];
  doc?: Children;
  children?: Children;
}): Children {
  const policy = cs.useCSharpNamePolicy();
  const symbol = cs.createNamedTypeSymbol(props.name, "interface", {
    refkeys: props.refkey,
    namePolicy: policy.for("interface"),
  });
  const scope = cs.createNamedTypeScope(symbol);
  const bases = props.interfaceTypes.length > 0
    ? code` : ${join(props.interfaceTypes, { joiner: ", " })}`
    : undefined;
  return (
    <Declaration symbol={symbol}>
      <cs.DocWhen doc={props.doc} />
      {code`public interface ${<Name />}${bases}`}
      <Scope value={scope}>
        {props.children ? <Block newline>{props.children}</Block> : ";"}
      </Scope>
    </Declaration>
  );
}

/** `preToolCall` -> `IPreToolCallHook`: one optional interface per interception point. */
export function hookInterfaceName(
  operation: Operation,
  policy: ReturnType<typeof cs.createCSharpNamePolicy> = cs.createCSharpNamePolicy(),
): string {
  return `I${policy.getName(operation.name, "class")}Hook`;
}

/** Common marker interface implemented by all per-point request contracts. */
export function HookRequestInterface(props: {
  requestModel: Model;
  refkey: Refkey;
}): Children {
  const { $ } = useTsp();
  const properties = HOOK_REQUEST_PROPERTIES.map((wireName) => {
    const property = props.requestModel.properties.get(wireName);
    if (!property) {
      throw new Error(`Request model ${props.requestModel.name} is missing required IHookRequest property "${wireName}".`);
    }
    const unwrapped = unwrap(property.type);
    const propertyType = unwrapped.kind === "EnumMember" ? unwrapped.enum : unwrapped;
    const rawDoc = $.type.getDoc(property);
    return {
      name: property.name,
      type: <ef.TypeExpression type={propertyType} />,
      nullable: property.optional,
      doc: rawDoc ? <cs.DocSummary><cs.DocFromMarkdown markdown={escapeXmlDoc(rawDoc)} /></cs.DocSummary> : undefined,
    };
  });

  return (
    <cs.InterfaceDeclaration
      public
      name={HOOK_REQUEST_INTERFACE_NAME}
      refkey={props.refkey}
      doc={
        <cs.DocSummary>
          Common contract implemented by every per-point hook request envelope.
        </cs.DocSummary>
      }
    >
      <For each={properties} doubleHardline>
        {(property) => (
          <cs.InterfaceProperty
            name={property.name}
            type={property.type}
            nullable={property.nullable}
            get
            doc={property.doc}
          />
        )}
      </For>
    </cs.InterfaceDeclaration>
  );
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
  const hookMarkerKey = refkey("hook-marker-interface");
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
  return (
    <List doubleHardline>
      <cs.InterfaceDeclaration
        public
        name={HOOK_INTERFACE_NAME}
        refkey={hookMarkerKey}
        doc={
          <cs.DocSummary>
            {code`Marker interface implemented by every typed per-point hook interface and <see cref="IInterceptor" />.`}
          </cs.DocSummary>
        }
      />
      <For each={hooks} doubleHardline>
        {(hook) => (
          <DerivedInterfaceDeclaration
            name={hook.name}
            refkey={hook.key}
            interfaceTypes={[hookMarkerKey]}
            doc={hook.doc}
          >
            <OperationHandler type={hook.operation} name={hook.method} />
          </DerivedInterfaceDeclaration>
        )}
      </For>
      <DerivedInterfaceDeclaration
        name={props.name}
        interfaceTypes={hooks.map((hook) => hook.key)}
        doc={
          <cs.DocSummary>
            Composite hook interface combining all per-point hook interfaces for interceptors that handle every interception point.
          </cs.DocSummary>
        }
      />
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

function optionalMetadataParams(
  verdict: Model,
  response: Model,
  options: { includeReason: boolean; includeMessage: boolean; includeResultLabels: boolean },
) {
  const parameters: cs.ParameterProps[] = [];
  const docs: Children[] = [];
  const verdictAssignments: Children[] = [];

  if (options.includeReason) {
    const key = refkey();
    parameters.push({ name: "reason", type: "string", optional: true, default: "null", refkey: key });
    docs.push(<cs.DocParam name="reason">Optional machine-readable reason identifier.</cs.DocParam>);
    verdictAssignments.push(code`Reason = ${key}`);
  }
  if (options.includeMessage) {
    const key = refkey();
    parameters.push({ name: "message", type: "string", optional: true, default: "null", refkey: key });
    docs.push(<cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>);
    verdictAssignments.push(code`Message = ${key}`);
  }

  const warningsProp = verdict.properties.get("warnings");
  if (warningsProp) {
    const key = refkey();
    parameters.push({
      name: "warnings",
      type: <ef.TypeExpression type={unwrap(warningsProp.type)} />,
      optional: true,
      default: "null",
      refkey: key,
    });
    docs.push(<cs.DocParam name="warnings">Optional recorded concerns that do not affect control flow (§5.1).</cs.DocParam>);
    verdictAssignments.push(code`Warnings = ${key}`);
  }

  const resultLabelsProp = options.includeResultLabels ? verdict.properties.get("result_labels") : undefined;
  if (resultLabelsProp) {
    const key = refkey();
    parameters.push({
      name: "resultLabels",
      type: <ef.TypeExpression type={unwrap(resultLabelsProp.type)} />,
      optional: true,
      default: "null",
      refkey: key,
    });
    docs.push(<cs.DocParam name="resultLabels">Optional labels to persist with the produced data (§5.4).</cs.DocParam>);
    verdictAssignments.push(code`ResultLabels = ${key}`);
  }

  const evidenceProp = verdict.properties.get("evidence");
  if (evidenceProp) {
    const key = refkey();
    parameters.push({
      name: "evidence",
      type: <ef.TypeExpression type={unwrap(evidenceProp.type)} />,
      optional: true,
      default: "null",
      refkey: key,
    });
    docs.push(<cs.DocParam name="evidence">Optional offline-verifiable evidence attached to the verdict (§14).</cs.DocParam>);
    verdictAssignments.push(code`Evidence = ${key}`);
  }

  const extensionsProp = response.properties.get("extensions");
  let extensionsKey: Refkey | undefined;
  if (extensionsProp) {
    extensionsKey = refkey();
    parameters.push({
      name: "extensions",
      type: <ef.TypeExpression type={unwrap(extensionsProp.type)} />,
      optional: true,
      default: "null",
      refkey: extensionsKey,
    });
    docs.push(<cs.DocParam name="extensions">Optional namespaced response extensions (§4.6).</cs.DocParam>);
  }

  return { parameters, docs, verdictAssignments, extensionsKey };
}

function responseInitializer(verdictExpr: Children, extensionsKey?: Refkey): Children {
  return extensionsKey
    ? code`new() { Verdict = ${verdictExpr}, Extensions = ${extensionsKey} }`
    : code`new() { Verdict = ${verdictExpr} }`;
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
    const meta = optionalMetadataParams(props.verdict, props.response, {
      includeReason: true,
      includeMessage: true,
      includeResultLabels: true,
    });
    const verdictExpr = code`new ${verdict} { ${join(meta.verdictAssignments, { joiner: ", " })} }`;
    return (
      <cs.Method
        public
        static
        name="Allow"
        returns={self}
        parameters={meta.parameters}
        expression
        doc={
          <List hardline>
            {[
              <cs.DocSummary>Creates a response that allows the action.</cs.DocSummary>,
              ...meta.docs,
              <cs.DocReturns>{code`A new <see cref="${props.responseName}" /> carrying an <see cref="AllowVerdict" />.`}</cs.DocReturns>,
            ]}
          </List>
        }
      >
        {responseInitializer(verdictExpr, meta.extensionsKey)}
      </cs.Method>
    );
  }

  if (props.kind === "deny") {
    const reasonKey = refkey();
    const messageKey = refkey();
    const denyMeta = optionalMetadataParams(props.verdict, props.response, {
      includeReason: false,
      includeMessage: false,
      includeResultLabels: false,
    });
    const denyVerdictProps = [
      code`Reason = ${reasonKey}`,
      code`Message = ${messageKey}`,
      ...denyMeta.verdictAssignments,
    ];
    const denyMethod = (
      <cs.Method
        public
        static
        name="Deny"
        returns={self}
        parameters={[
          { name: "reason", type: "string", refkey: reasonKey },
          { name: "message", type: "string", optional: true, default: "null", refkey: messageKey },
          ...denyMeta.parameters,
        ]}
        doc={
          <List hardline>
            {[
              <cs.DocSummary>Creates a response that denies the action.</cs.DocSummary>,
              <cs.DocParam name="reason">Machine-readable reason identifier.</cs.DocParam>,
              <cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>,
              ...denyMeta.docs,
              <cs.DocReturns>{code`A new <see cref="${props.responseName}" /> carrying a <see cref="DenyVerdict" />.`}</cs.DocReturns>,
              code`<exception cref="ArgumentNullException"><paramref name="reason" /> is <see langword="null" />.</exception>`,
            ]}
          </List>
        }
      >
        {code`
          ArgumentNullException.ThrowIfNull(${reasonKey});
          return ${responseInitializer(code`new ${verdict} { ${join(denyVerdictProps, { joiner: ", " })} }`, denyMeta.extensionsKey)};
        `}
      </cs.Method>
    );
    // §9: approval is never consulted at agent_shutdown, so omit Escalate there.
    const approvalProperty = props.verdict.properties.get("approval");
    if (props.wireName === "agent_shutdown" || !approvalProperty) {
      return denyMethod;
    }
    const approvalType = unwrap(approvalProperty.type);
    const approvalName = props.names.get(approvalType) ?? "JsonObject";
    const approvalRef = <ef.TypeExpression type={approvalType} />;
    const escalateReasonKey = refkey();
    const escalateMessageKey = refkey();
    const escalateApprovalKey = refkey();
    const escalateMeta = optionalMetadataParams(props.verdict, props.response, {
      includeReason: false,
      includeMessage: false,
      includeResultLabels: false,
    });
    const escalateVerdictProps = [
      code`Reason = ${escalateReasonKey}`,
      code`Message = ${escalateMessageKey}`,
      code`Approval = ${escalateApprovalKey} ?? new ${approvalRef}()`,
      ...escalateMeta.verdictAssignments,
    ];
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
            ...escalateMeta.parameters,
          ]}
          doc={
            <List hardline>
              {[
                <cs.DocSummary>Creates a response that denies the action as liftable by the approval seam (§9).</cs.DocSummary>,
                <cs.DocParam name="reason">Machine-readable reason identifier.</cs.DocParam>,
                <cs.DocParam name="message">Optional human-readable text for the caller.</cs.DocParam>,
                <cs.DocParam name="approval">{code`Optional approver-facing metadata; defaults to an empty <see cref="${approvalName}" /> when <see langword="null" />.`}</cs.DocParam>,
                ...escalateMeta.docs,
                <cs.DocReturns>{code`A new <see cref="${props.responseName}" /> carrying a liftable <see cref="DenyVerdict" />.`}</cs.DocReturns>,
                code`<exception cref="ArgumentNullException"><paramref name="reason" /> is <see langword="null" />.</exception>`,
              ]}
            </List>
          }
        >
          {code`
            ArgumentNullException.ThrowIfNull(${escalateReasonKey});
            return ${responseInitializer(code`new ${verdict} { ${join(escalateVerdictProps, { joiner: ", " })} }`, escalateMeta.extensionsKey)};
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
  const element = memberType.kind === "Intrinsic" && memberType.name === "unknown";
  const transformMeta = optionalMetadataParams(props.verdict, props.response, {
    includeReason: true,
    includeMessage: true,
    includeResultLabels: true,
  });
  const transformValue = element ? code`${paramKey}.Clone()` : paramKey;
  const transformVerdictProps = [
    code`Transform = new() { ${memberName} = ${transformValue} }`,
    ...transformMeta.verdictAssignments,
  ];
  const docItems: Children[] = [
    <cs.DocSummary>
      {code`Creates a response that proceeds with <paramref name="${paramName}" /> replacing the whole <c>${member.name}</c> target.`}
    </cs.DocSummary>,
    <cs.DocParam name={paramName}>{code`The replacement value for the <c>${member.name}</c> target.`}</cs.DocParam>,
    ...transformMeta.docs,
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
        ...transformMeta.parameters,
      ]}
      expression={element}
      doc={<List hardline>{docItems}</List>}
    >
      {element
        ? responseInitializer(code`new ${verdict} { ${join(transformVerdictProps, { joiner: ", " })} }`, transformMeta.extensionsKey)
        : code`
            ArgumentNullException.ThrowIfNull(${paramKey});
            return ${responseInitializer(code`new ${verdict} { ${join(transformVerdictProps, { joiner: ", " })} }`, transformMeta.extensionsKey)};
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

/** Typed read-only accessors over LiftableDeny.AdditionalProperties. */
export function LiftableDenyHelpers(props: {
  model: Model;
  names: ReadonlyMap<Type, string>;
}): Children {
  const policy = cs.useCSharpNamePolicy();
  const denyName = props.names.get(props.model) ?? policy.getName(props.model.name, "class");
  const jsonIgnore = [<cs.Attribute name="JsonIgnore" />];

  return (
    <cs.ClassDeclaration
      public
      sealed
      partial
      name={namekey(denyName, { ignoreNameConflict: true })}
    >
      <List doubleHardline>
        <cs.Property
          public
          name="Reason"
          type="string"
          nullable
          attributes={jsonIgnore}
          doc={<cs.DocSummary>{code`Gets the deny reason from <see cref="AdditionalProperties" />, or <see langword="null" /> when absent or not a JSON string.`}</cs.DocSummary>}
          get={code`return AdditionalProperties.TryGetValue("reason", out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;`}
        />
        <cs.Property
          public
          name="Message"
          type="string"
          nullable
          attributes={jsonIgnore}
          doc={<cs.DocSummary>{code`Gets the human-readable deny message from <see cref="AdditionalProperties" />, or <see langword="null" /> when absent or not a JSON string.`}</cs.DocSummary>}
          get={code`return AdditionalProperties.TryGetValue("message", out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;`}
        />
        <cs.Property
          public
          name="Approval"
          type="JsonElement"
          nullable
          attributes={jsonIgnore}
          doc={<cs.DocSummary>{code`Gets the approver-facing metadata payload from <see cref="AdditionalProperties" />, or <see langword="null" /> when absent.`}</cs.DocSummary>}
          get={code`return AdditionalProperties.TryGetValue("approval", out var value) ? value : null;`}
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
