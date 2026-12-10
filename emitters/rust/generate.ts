// Copyright (c) Microsoft. All rights reserved.

import { join } from "node:path";
import { compile, formatDiagnostic, NodeHost } from "@typespec/compiler";
import { inspectDraftContracts } from "./inspect.js";
import { renderDraftContracts } from "./render.js";

export async function generateDraftContracts(root: string): Promise<string> {
  const program = await compile(NodeHost, join(root, "spec", "draft", "schema", "src", "main.tsp"), {
    noEmit: true,
    additionalImports: ["@typespec/json-schema"],
  });
  if (program.hasError()) {
    const diagnostics = program.diagnostics.map((diagnostic) => formatDiagnostic(diagnostic));
    throw new Error(`Cannot compile the Agent Hooks draft TypeSpec:\n${diagnostics.join("\n")}`);
  }
  return renderDraftContracts(inspectDraftContracts(program));
}
