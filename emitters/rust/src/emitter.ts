// Copyright (c) Microsoft. All rights reserved.

import { createTypeSpecLibrary, emitFile, resolvePath, type EmitContext } from "@typespec/compiler";
import { inspectDraftContracts } from "./inspect.js";
import { renderDraftContracts } from "./render.js";

const GENERATED_HEADER_PREFIX = "// @generated";

export const $lib = createTypeSpecLibrary({
  name: "@agent-hooks/emitter-rust",
  diagnostics: {},
});

export function hasGeneratedHeader(text: string): boolean {
  const lines = text.replace(/^\uFEFF/, "").split(/\r?\n/);
  for (const raw of lines) {
    const line = raw.trim();
    if (line === "" || line.startsWith("// Copyright")) continue;
    return line.startsWith(GENERATED_HEADER_PREFIX);
  }
  return false;
}

export async function assertOwnedTarget(
  host: EmitContext["program"]["host"],
  targetPath: string,
): Promise<void> {
  try {
    const existing = await host.readFile(targetPath);
    if (!hasGeneratedHeader(existing.text)) {
      throw new Error(
        `Refusing to overwrite ${targetPath}: missing '${GENERATED_HEADER_PREFIX}' header`,
      );
    }
  } catch (error) {
    if ((error as NodeJS.ErrnoException | undefined)?.code === "ENOENT") {
      return;
    }
    throw error;
  }
}

export async function $onEmit({ program, emitterOutputDir }: EmitContext): Promise<void> {
  if (program.hasError()) return;

  // The sibling wire.rs is handwritten. Only this module belongs to the emitter.
  const targetPath = resolvePath(emitterOutputDir, "mod.rs");
  await assertOwnedTarget(program.host, targetPath);
  await emitFile(program, {
    path: targetPath,
    content: renderDraftContracts(inspectDraftContracts(program)),
  });
}
