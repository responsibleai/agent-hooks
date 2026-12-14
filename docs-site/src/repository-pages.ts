// Copyright (c) Microsoft. All rights reserved.

import { readFileSync } from "node:fs";
import { join } from "node:path";

export interface RepositoryPage {
  id: string;
  title: string;
  body: string;
}

export function markdownPage(id: string, text: string): RepositoryPage {
  const match = /^# ([^\r\n]+)\r?\n([\s\S]*)$/.exec(text);
  if (!match) throw new Error(`${id}: the Markdown text must start with an H1`);
  return { id, title: match[1], body: match[2] };
}

export function versioningPage(root: string): RepositoryPage {
  const text = readFileSync(join(root, "VERSIONING.md"), "utf8")
    .replace(/\]\(spec\/(\d+\.\d+)\/AGENT-HOOKS-\1\.md(#[\w-]+)?\)/g, "](../spec/$1/$2)")
    .replace(
      /\]\(([\w./-]+\.md)(#[\w-]+)?\)/g,
      "](https://github.com/responsibleai/agent-hooks/blob/main/$1$2)",
    );
  return markdownPage("versioning", text);
}
