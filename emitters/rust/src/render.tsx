// Copyright (c) Microsoft. All rights reserved.

import { createNamePolicy, Output, render } from "@alloy-js/core";
import { CrateDirectory, SourceFile } from "@alloy-js/rust";
import { RustContracts } from "./context.js";
import { EnumsFile } from "./enums.js";
import { HooksFile } from "./hooks.js";
import { checkValueCycles, type ContractGraph } from "./inspect.js";
import { ModFile } from "./mod.js";
import { ModelsFile } from "./models.js";
import { PointsFile } from "./points.js";
import { ResponsesFile } from "./responses.js";
import { fail } from "./rust-syntax.js";
import { ValidateFile } from "./validate.js";

export type RenderedFiles = Readonly<Record<string, string>>;

const namePolicy = createNamePolicy((name) => name);

export function renderContracts(graph: ContractGraph): RenderedFiles {
  checkValueCycles(graph.declarations);
  const contracts = new RustContracts(graph);

  // `validate.rs` renders last: it emits the pattern matchers the other files register.
  const output = (
    <Output namePolicy={namePolicy}>
      <CrateDirectory name="agent_hooks_generated" srcDir={null} includeCargoToml={false}>
        <SourceFile path="mod.rs">
          <ModFile contracts={contracts} />
        </SourceFile>
        <SourceFile path="enums.rs">
          <EnumsFile contracts={contracts} />
        </SourceFile>
        <SourceFile path="models.rs">
          <ModelsFile contracts={contracts} />
        </SourceFile>
        <SourceFile path="responses.rs">
          <ResponsesFile contracts={contracts} />
        </SourceFile>
        <SourceFile path="hooks.rs">
          <HooksFile contracts={contracts} />
        </SourceFile>
        <SourceFile path="points.rs">
          <PointsFile contracts={contracts} />
        </SourceFile>
        <SourceFile path="validate.rs">
          <ValidateFile contracts={contracts} />
        </SourceFile>
      </CrateDirectory>
    </Output>
  );

  const { contents } = render(output, { tabWidth: 4, printWidth: 100 });
  const [directory] = contents;
  if (contents.length !== 1 || directory?.kind !== "directory") {
    fail("expected exactly one Alloy crate directory");
  }
  const files: Record<string, string> = {};
  for (const entry of directory.contents) {
    if (entry.kind !== "file" || !("contents" in entry)) {
      fail("expected Alloy to render flat Rust source files");
    }
    files[entry.path] = entry.contents;
  }
  return files;
}
