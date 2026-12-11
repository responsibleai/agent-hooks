// Copyright (c) Microsoft. All rights reserved.

import { createTypeSpecLibrary, emitFile, resolvePath, type EmitContext } from "@typespec/compiler";
import { inspectDraftContracts } from "./inspect.js";
import { renderDraftContracts } from "./render.js";

export const $lib = createTypeSpecLibrary({
  name: "@agent-hooks/emitter-rust",
  diagnostics: {},
});

export async function $onEmit({ program, emitterOutputDir }: EmitContext): Promise<void> {
  if (program.hasError()) return;

  // The sibling wire.rs is handwritten. Only this module belongs to the emitter.
  await emitFile(program, {
    path: resolvePath(emitterOutputDir, "mod.rs"),
    content: renderDraftContracts(inspectDraftContracts(program)),
  });
}
