// Copyright (c) Microsoft. All rights reserved.

import { join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { docsLoader } from "@astrojs/starlight/loaders";
import { docsSchema } from "@astrojs/starlight/schema";
import type { Loader, LoaderContext } from "astro/loaders";
import { defineCollection } from "astro:content";
import { versioningPage, type RepositoryPage } from "./repository-pages.ts";
import { specPages } from "./spec.ts";

const repositoryRoot = resolve(fileURLToPath(new URL("../../", import.meta.url)));
const specDir = join(repositoryRoot, "spec") + sep;
const versioningPath = join(repositoryRoot, "VERSIONING.md");
const docsDir = new URL("./content/docs/", import.meta.url);

function repositoryDocsLoader(): Loader {
  const docs = docsLoader();
  const loadPages = async (
    { store, parseData, renderMarkdown }: LoaderContext,
    pages: RepositoryPage[],
  ) => {
    for (const { id, title, body } of pages) {
      store.set({
        id,
        body,
        data: await parseData({ id, data: { title } }),
        // Render as if the page lived in docs/, so Starlight's heading links apply.
        rendered: await renderMarkdown(body, { fileURL: new URL(`${id}.md`, docsDir) }),
      });
    }
  };
  return {
    name: "agent-hooks-docs",
    async load(context) {
      await docs.load(context);
      await loadPages(context, [...specPages(repositoryRoot), versioningPage(repositoryRoot)]);
      context.watcher?.add([specDir, versioningPath]);
      context.watcher?.on("change", async (path) => {
        const file = resolve(path);
        try {
          if (file === versioningPath) {
            await loadPages(context, [versioningPage(repositoryRoot)]);
          } else if (file.startsWith(specDir) && file.endsWith(".md")) {
            await loadPages(context, specPages(repositoryRoot));
          }
        } catch (error) {
          context.logger.error(String(error));
        }
      });
    },
  };
}

export const collections = {
  docs: defineCollection({ loader: repositoryDocsLoader(), schema: docsSchema() }),
};
