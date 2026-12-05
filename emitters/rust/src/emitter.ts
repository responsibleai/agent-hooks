// Copyright (c) Microsoft. All rights reserved.

import {
  inspectDraftContracts,
  writeDraftContract,
  type ContractGraph,
} from "@agent-hooks/draft-contract-model";
import { createTypeSpecLibrary, type EmitContext } from "@typespec/compiler";
import { renderDraftContracts } from "./render.js";

export const $lib = createTypeSpecLibrary({
  name: "@agent-hooks/emitter-rust",
  diagnostics: {},
});

export async function emitDraftContracts(
  graph: ContractGraph,
  write: (fileName: "mod.rs", content: string) => Promise<void>,
): Promise<void> {
  const content = renderDraftContracts(graph);
  await write("mod.rs", content);
}

export async function $onEmit(context: EmitContext): Promise<void> {
  if (context.program.compilerOptions.noEmit || context.program.hasError()) {
    return;
  }
  const graph = inspectDraftContracts(context.program);
  if (context.program.hasError()) return;
  await emitDraftContracts(graph, (fileName, content) =>
    writeDraftContract(context, "rust", fileName, content),
  );
}
