// Copyright (c) Microsoft. All rights reserved.

import { For, List, type Children } from "@alloy-js/core";
import { AssociatedType, FunctionDeclaration, ImplBlock, TraitDeclaration } from "@alloy-js/rust";
import { BlanketImpl, MarkerTrait } from "./alloy-gaps.js";
import type { Operation } from "./contract.js";
import type { RustContracts } from "./context.js";
import { claim, doc, fail, fieldName, ordered, typeName } from "./rust-syntax.js";

/** A single-method async hook trait plus forwarding impls for `Arc<T>` and `Box<T>`. */
function hookTrait(contracts: RustContracts, name: string, operation: Operation, comment?: string): Children {
  contracts.claimName(name, "colliding Rust trait identifier");
  const method = fieldName(operation.name);
  const signature = {
    name: method,
    async: true,
    receiver: "&self",
    parameters: [{ name: "request", type: contracts.rustType(operation.request) }],
    returnType: `Result<${contracts.rustType(operation.response)}, Self::Error>`,
  } as const;
  const forwarding = (wrapper: string) => (
    <ImplBlock
      attributes={["async_trait::async_trait"]}
      typeParameters={[{ name: "T", bounds: [name, "?Sized"] }]}
      trait={name}
      type={`${wrapper}<T>`}
    >
      <List doubleHardline>
        <AssociatedType name="Error">T::Error</AssociatedType>
        <FunctionDeclaration {...signature}>{`(**self).${method}(request).await`}</FunctionDeclaration>
      </List>
    </ImplBlock>
  );
  return (
    <List doubleHardline>
      <TraitDeclaration
        name={name}
        doc={doc(comment)}
        pub
        supertraits={["Send", "Sync"]}
        attributes={["async_trait::async_trait"]}
      >
        <List doubleHardline>
          <AssociatedType name="Error" bounds={["std::error::Error", "Send", "Sync"]} />
          <FunctionDeclaration {...signature} doc={doc(operation.doc)} />
        </List>
      </TraitDeclaration>
      {forwarding("Arc")}
      {forwarding("Box")}
    </List>
  );
}

/** `pub trait Interceptor: <hooks>` with a blanket impl for every type implementing all of them. */
function interceptor(contracts: RustContracts, operations: readonly Operation[], comment?: string): Children {
  contracts.claimName("Interceptor", "colliding Rust trait identifier");
  // Preserve TypeSpec declaration order (§3 lifecycle order!).
  const methods = new Set<string>();
  const hooks = operations.map((operation) => {
    claim(methods, fieldName(operation.name), "colliding Rust hook method");
    return { name: `${typeName(operation.name)}Hook`, operation };
  });
  const bounds = hooks.map((hook) => hook.name);
  return (
    <List doubleHardline>
      <For each={hooks} doubleHardline>
        {(hook) => hookTrait(contracts, hook.name, hook.operation)}
      </For>
      <MarkerTrait name="Interceptor" doc={doc(comment)} supertraits={bounds} />
      <BlanketImpl trait="Interceptor" bounds={bounds} />
    </List>
  );
}

/** `hooks.rs`: the hook traits handlers implement. */
export function HooksFile(props: { contracts: RustContracts }): Children {
  const { contracts } = props;
  const { interfaces } = contracts.graph;
  if (interfaces.length === 0) return contracts.fileHeader();

  const usesModels = interfaces.some((iface) =>
    iface.operations.some((op) => op.request.kind === "ref" || op.response.kind === "ref"),
  );
  const imports = [...(usesModels ? ["use super::models::*;"] : []), "use std::sync::Arc;"];
  return (
    <List doubleHardline>
      {contracts.fileHeader()}
      {imports.join("\n")}
      <For each={ordered(interfaces, (iface) => iface.name)} doubleHardline>
        {(spec) => {
          if (spec.name === "ApprovalResolver" && spec.operations.length === 1) {
            return hookTrait(contracts, "ApprovalResolver", spec.operations[0], spec.doc);
          }
          if (spec.name !== "Interceptor" || spec.operations.length === 0) fail("unsupported hook interface");
          return interceptor(contracts, spec.operations, spec.doc);
        }}
      </For>
    </List>
  );
}
