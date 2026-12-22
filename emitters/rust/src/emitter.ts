// Copyright (c) Microsoft. All rights reserved.

import { lstatSync, readdirSync, readFileSync, realpathSync, unlinkSync } from "node:fs";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { createTypeSpecLibrary, emitFile, resolvePath, type EmitContext } from "@typespec/compiler";
import { inspectContracts } from "./inspect.js";
import { renderContracts } from "./render.js";

const EDITION_PATTERN = /^(draft|(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$/;
const GENERATED_HEADER_PREFIX =
  "// Copyright (c) Microsoft. All rights reserved.\n\n// @generated from spec/";
const GENERATED_HEADER_SUFFIX = " by @agent-hooks/emitter-rust. Do not edit.";
const DARWIN_SYSTEM_SYMLINKS = new Set(["/var", "/tmp", "/etc"]);

export const $lib = createTypeSpecLibrary({
  name: "@agent-hooks/emitter-rust",
  diagnostics: {},
});

export function releaseModuleForEdition(edition: string): string | null {
  if (edition === "draft") return null;
  if (!EDITION_PATTERN.test(edition)) {
    throw new Error(`Invalid spec edition '${edition}'; expected 'draft' or MAJOR.MINOR.`);
  }
  return `v${edition.replace(".", "")}`;
}

function detectReleaseModuleTarget(canonicalOutputDir: string): string | null {
  const normalized = canonicalOutputDir.replaceAll("\\", "/").replace(/\/+$/, "");
  const coreSrcMatch = /(?:^|\/)sdk\/rust\/core\/src\/(v\d+)(?:\/|$)/i.exec(normalized);
  if (coreSrcMatch) return coreSrcMatch[1].toLowerCase();
  const generatedMatch = /(?:^|\/)(v\d+)\/generated(?:\/|$)/i.exec(normalized);
  if (generatedMatch) return generatedMatch[1].toLowerCase();
  const trailingVersionMatch = /(?:^|\/)(v\d+)$/i.exec(normalized);
  if (trailingVersionMatch) return trailingVersionMatch[1].toLowerCase();
  return null;
}

function assertCanonicalEditionDestination(
  realOutputDir: string,
  outputDir: string,
  edition: string,
): void {
  const expectedModule = releaseModuleForEdition(edition);
  const targetModule = detectReleaseModuleTarget(realOutputDir);
  if (targetModule === null) return;
  if (expectedModule === null) {
    throw new Error(
      `Refusing to emit spec/draft into release module '${targetModule}' ('${outputDir}').`,
    );
  }
  if (targetModule !== expectedModule) {
    throw new Error(
      `Refusing to emit spec/${edition} into mismatched release module '${targetModule}' (expected '${expectedModule}', target '${outputDir}').`,
    );
  }
}

export function assertEditionDestination(
  outputDir: string,
  edition: string,
  boundaryDir?: string,
): string {
  const { realOutputDir } = verifyCanonicalOutputDir(outputDir, boundaryDir);
  assertCanonicalEditionDestination(realOutputDir, outputDir, edition);
  return realOutputDir;
}

export function parseOwnedGeneratedEdition(content: string): string | null {
  const normalized = content.replaceAll("\r\n", "\n");
  if (!normalized.startsWith(GENERATED_HEADER_PREFIX)) return null;
  const thirdLine = normalized.split("\n", 3)[2] ?? "";
  if (!thirdLine.startsWith("// @generated from spec/") || !thirdLine.endsWith(GENERATED_HEADER_SUFFIX)) {
    return null;
  }
  const edition = thirdLine.slice("// @generated from spec/".length, -GENERATED_HEADER_SUFFIX.length);
  return edition.length > 0 ? edition : null;
}

export function isOwnedGeneratedRust(content: string, expectedEdition?: string): boolean {
  const edition = parseOwnedGeneratedEdition(content);
  if (edition === null) return false;
  return expectedEdition === undefined || edition === expectedEdition;
}

function verifyCanonicalOutputDir(
  outputDir: string,
  boundaryDir?: string,
): { exists: boolean; realOutputDir: string } {
  const target = resolve(outputDir);
  let existing = target;
  while (true) {
    try {
      lstatSync(existing);
      break;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
      const parent = dirname(existing);
      if (parent === existing) break;
      existing = parent;
    }
  }

  // Walk every existing ancestor upward to verify no directory on the path is a symlink.
  let cursor = existing;
  while (true) {
    const stat = lstatSync(cursor);
    if (stat.isSymbolicLink()) {
      if (!(process.platform === "darwin" && DARWIN_SYSTEM_SYMLINKS.has(cursor))) {
        throw new Error(`Refusing to emit through symlinked path '${cursor}' (target '${outputDir}').`);
      }
    } else if (!stat.isDirectory()) {
      throw new Error(`Refusing to emit into non-directory path '${cursor}' (target '${outputDir}').`);
    }
    const parent = dirname(cursor);
    if (parent === cursor) break;
    cursor = parent;
  }

  const realExisting = realpathSync(existing);
  const canonicalTarget = resolve(realExisting, relative(existing, target));

  if (boundaryDir !== undefined) {
    const realBoundary = realpathSync(resolve(boundaryDir));
    const rel = relative(realBoundary, canonicalTarget);
    if (rel.startsWith("..") || isAbsolute(rel)) {
      throw new Error(
        `Refusing to emit outside canonical boundary '${realBoundary}': '${outputDir}' resolves to '${canonicalTarget}'.`,
      );
    }
  }

  return { exists: existing === target, realOutputDir: canonicalTarget };
}

export function cleanOwnedGeneratedFiles(
  outputDir: string,
  expectedEdition?: string,
  boundaryDir?: string,
): void {
  const { exists, realOutputDir } = verifyCanonicalOutputDir(outputDir, boundaryDir);
  if (expectedEdition !== undefined) {
    assertCanonicalEditionDestination(realOutputDir, outputDir, expectedEdition);
  }
  if (!exists) return;

  const ownedFiles: string[] = [];
  for (const entry of readdirSync(realOutputDir)) {
    const fullPath = join(realOutputDir, entry);
    const entryStat = lstatSync(fullPath);
    if (entryStat.isSymbolicLink() || !entryStat.isFile() || !entry.endsWith(".rs")) {
      throw new Error(`Refusing to clear output directory '${outputDir}': unowned entry '${entry}'.`);
    }
    const realFile = realpathSync(fullPath);
    if (dirname(realFile) !== realOutputDir) {
      throw new Error(
        `Refusing to delete file '${fullPath}' outside canonical output directory '${realOutputDir}'.`,
      );
    }
    const content = readFileSync(realFile, "utf8");
    const fileEdition = parseOwnedGeneratedEdition(content);
    if (fileEdition === null) {
      throw new Error(`Refusing to overwrite non-generated file '${fullPath}'.`);
    }
    if (expectedEdition !== undefined && fileEdition !== expectedEdition) {
      throw new Error(
        `Refusing to overwrite spec/${fileEdition} generated file '${fullPath}' with spec/${expectedEdition}.`,
      );
    }
    ownedFiles.push(realFile);
  }
  for (const file of ownedFiles) {
    unlinkSync(file);
  }
}

export async function $onEmit({ program, emitterOutputDir }: EmitContext): Promise<void> {
  if (program.hasError()) return;

  const graph = inspectContracts(program);
  assertEditionDestination(emitterOutputDir, graph.edition);
  const files = renderContracts(graph);
  cleanOwnedGeneratedFiles(emitterOutputDir, graph.edition);
  for (const [fileName, content] of Object.entries(files)) {
    await emitFile(program, {
      path: resolvePath(emitterOutputDir, fileName),
      content,
    });
  }
}
