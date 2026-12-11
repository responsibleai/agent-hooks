// Copyright (c) Microsoft. All rights reserved.

import { inspectDraftContracts, writeDraftContract } from "@agent-hooks/draft-contract-model";
import { createTypeSpecLibrary, type EmitContext } from "@typespec/compiler";
import { renderGoContracts } from "./render.js";

export const $lib = createTypeSpecLibrary({
  name: "@agent-hooks/emitter-go",
  diagnostics: {},
});

export async function $onEmit(context: EmitContext): Promise<void> {
  if (context.program.hasError()) return;
  const graph = inspectDraftContracts(context.program);
  if (context.program.hasError()) return;
  const source = renderGoContracts(graph);
  await writeDraftContract(context, "go", "contracts.go", source);
}
