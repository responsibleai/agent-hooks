// Copyright (c) Microsoft. All rights reserved.

import { List, type Children } from "@alloy-js/core";
import { ConstDeclaration } from "@alloy-js/rust";
import { ArrayExpression } from "./alloy-gaps.js";
import type { RustContracts } from "./context.js";
import { claim, ordered, rustString } from "./rust-syntax.js";

const MODULES = ["enums", "hooks", "models", "points", "responses", "validate"];
const REEXPORTED = ["enums", "hooks", "models", "points", "validate"];

/** `mod.rs`: the generated module tree, its public surface, and the spec version it covers. */
export function ModFile(props: { contracts: RustContracts }): Children {
  const { contracts } = props;
  const rootNames = new Set<string>();
  const roots = ordered(contracts.graph.roots, (root) => root).map((root) => {
    contracts.get(root);
    return rustString(claim(rootNames, root, "duplicate schema root"));
  });
  return (
    <List doubleHardline>
      {contracts.fileHeader()}
      {MODULES.map((name) => `mod ${name};`).join("\n")}
      {REEXPORTED.map((name) => `pub use ${name}::*;`).join("\n")}
      <ConstDeclaration
        pub
        name="SPEC_VERSION"
        type="&str"
        doc="The wire specification version string for these generated contracts."
      >
        {rustString(contracts.graph.specVersion)}
      </ConstDeclaration>
      <ConstDeclaration
        pub
        name="SCHEMA_ROOTS"
        type="&[&str]"
        doc="TypeSpec public JSON Schema roots covered by this module."
      >
        &<ArrayExpression items={roots} />
      </ConstDeclaration>
    </List>
  );
}
