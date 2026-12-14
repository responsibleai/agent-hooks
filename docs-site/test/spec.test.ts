// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, beforeEach, describe, it } from "node:test";
import { versioningPage } from "../src/repository-pages.ts";
import { releasedVersions, schemaFiles, specPages } from "../src/spec.ts";

const ID_BASE = "https://responsibleai.github.io/agent-hooks/schema/";

describe("specification bundles", () => {
  let root: string;
  const write = (path: string, content: string) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), content);
  };
  const document = (id: string, marker = id) => JSON.stringify({ $id: ID_BASE + id, marker });
  /** A bundle whose schemas and inventory publish under <wire>. */
  const bundle = (name: string, wire: string, marker = name) => {
    const text = name === "draft" ? "DRAFT" : name;
    write(`spec/${name}/AGENT-HOOKS-${text}.md`, `# Spec ${name}\n\nBody ${name}.\n`);
    write(`spec/${name}/reserved-reasons.json`, document(`${wire}/reserved-reasons.json`, marker));
    write(
      `spec/${name}/schema/generated/verdict.schema.json`,
      document(`${wire}/verdict.schema.json`, marker),
    );
    write(`spec/${name}/schema/src/verdict.json`, document(`${wire}/source.json`, marker));
    write(
      `spec/${name}/schema/examples/Verdict/allow.json`,
      document(`${wire}/example.json`, marker),
    );
    write(
      name === "draft"
        ? "conformance/draft/schema/generated/vectors.schema.json"
        : `conformance/${name}/vectors.schema.json`,
      document(`${wire}/conformance/vectors.schema.json`, marker),
    );
  };
  const published = () =>
    Object.fromEntries(
      [...schemaFiles(root)].map(([path, file]) => [path, file.slice(root.length + 1)]),
    );

  beforeEach(() => {
    root = mkdtempSync(join(tmpdir(), "agent-hooks-spec-"));
    bundle("0.1", "v0.1");
    bundle("0.2", "v0.2");
    // 0.10 sorts after 0.2 numerically, not lexically.
    bundle("0.10", "v0.10");
    bundle("draft", "draft");
    write("spec/draft/REFERENCE.md", "# Schema reference\n\nTypeSpec declarations.\n");
  });
  afterEach(() => rmSync(root, { recursive: true, force: true }));

  it("publishes the canonical versioning text with site and GitHub links", () => {
    const table = "| C# SDK tag | NuGet package version | Compiled spec edition |\n"
      + "| --- | --- | --- |\n| `v-csharp-1.2.3-beta.1` | `1.2.3-beta.1` | `0.10` |\n";
    const latestText = ["AGENT-HOOKS", "0.10.md"].join("-");
    write("VERSIONING.md", "# Versioning\r\n\r\n"
      + `[0.10](spec/0.10/${latestText}#introduction)\r\n`
      + "[Release](RELEASING.md#release-the-c-sdk)\r\n"
      + "[NuGet](https://www.nuget.org/packages/ResponsibleAI.AgentHooks#versions-body-tab)\r\n"
      + "\r\n### C# SDK (NuGet track)\r\n\r\n"
      + table);
    const page = versioningPage(root);
    assert.equal(page.id, "versioning");
    assert.equal(page.title, "Versioning");
    assert.ok(!page.body.includes("# Versioning"));
    assert.ok(page.body.includes("[0.10](../spec/0.10/#introduction)"));
    assert.ok(page.body.includes(
      "[Release](https://github.com/responsibleai/agent-hooks/blob/main/RELEASING.md#release-the-c-sdk)",
    ));
    assert.ok(page.body.includes(
      "[NuGet](https://www.nuget.org/packages/ResponsibleAI.AgentHooks#versions-body-tab)",
    ));
    assert.ok(page.body.includes(table));
  });

  it("rejects a versioning document without a page title", () => {
    write("VERSIONING.md", "## Versioning\n");
    assert.throws(() => versioningPage(root), /versioning: .* must start with an H1/);
  });

  it("orders released versions numerically, newest first", () => {
    assert.deepEqual(releasedVersions(root), ["0.10", "0.2", "0.1"]);
  });

  it("publishes each version, the newest as the latest alias, and the draft", () => {
    // Built from parts so the repository's spec-reference check does not
    // treat this fixture link as a reference to a real spec/0.10/ file.
    const latestText = ["AGENT-HOOKS", "0.10.md"].join("-");
    write(
      "spec/draft/AGENT-HOOKS-DRAFT.md",
      `# Draft\n\nSee [0.10](../0.10/${latestText}) and [grammar](schema/path-grammar.abnf). [Reference](REFERENCE.md).\n`,
    );
    assert.deepEqual(specPages(root), [
      { id: "spec", title: "Spec 0.10", body: "\nBody 0.10.\n" },
      { id: "spec/0.10", title: "Spec 0.10", body: "\nBody 0.10.\n" },
      { id: "spec/0.2", title: "Spec 0.2", body: "\nBody 0.2.\n" },
      { id: "spec/0.1", title: "Spec 0.1", body: "\nBody 0.1.\n" },
      {
        id: "spec/draft",
        title: "Draft",
        body: "\nSee [0.10](../0.10/) and [grammar](../../schema/draft/path-grammar.abnf). [Reference](reference/).\n",
      },
      {
        id: "spec/draft/reference",
        title: "Schema reference",
        body: "\nTypeSpec declarations.\n",
      },
    ]);
  });

  it("resolves grammar links from the latest alias and each bundle to its own grammar", () => {
    for (const version of ["0.2", "0.10", "draft"]) {
      const label = version === "draft" ? "DRAFT" : version;
      write(
        `spec/${version}/AGENT-HOOKS-${label}.md`,
        "# Spec\n\n[grammar](schema/path-grammar.abnf)\n",
      );
      write(`spec/${version}/schema/path-grammar.abnf`, `path = "${version}"\n`);
    }
    const files = schemaFiles(root);
    for (const { id, body } of specPages(root)) {
      if (id === "spec/0.1") {
        assert.equal(body, "\nBody 0.1.\n");
        continue;
      }
      if (id === "spec/draft/reference") continue;
      const href = /\[grammar\]\(([^)]+)\)/.exec(body)?.[1];
      assert.ok(href, id);
      const url = new URL(href, `https://responsibleai.github.io/agent-hooks/${id}/`);
      assert.ok(url.href.startsWith(ID_BASE), url.href);
      const file = files.get(url.href.slice(ID_BASE.length));
      assert.ok(file, url.href);
      const version = id === "spec" ? "0.10" : id.split("/")[1];
      assert.equal(readFileSync(file, "utf8"), `path = "${version}"\n`);
    }
  });

  it("links the latest alias and numbered pages to their own released schema reference", () => {
    for (const version of ["0.2", "0.10"]) {
      write(
        `spec/${version}/AGENT-HOOKS-${version}.md`,
        "# Spec\n\n[Reference](REFERENCE.md)\n",
      );
      write(`spec/${version}/REFERENCE.md`, `# Reference ${version}\n\nSchemas.\n`);
    }

    const pages = new Map(specPages(root).map((page) => [page.id, page]));
    for (const [id, version] of [["spec", "0.10"], ["spec/0.10", "0.10"], ["spec/0.2", "0.2"]]) {
      const href = /\[Reference\]\(([^)]+)\)/.exec(pages.get(id)?.body ?? "")?.[1];
      assert.ok(href, id);
      const url = new URL(href, `https://responsibleai.github.io/agent-hooks/${id}/`);
      assert.equal(url.pathname, `/agent-hooks/spec/${version}/reference/`);
      assert.equal(pages.get(`spec/${version}/reference`)?.title, `Reference ${version}`);
    }
    assert.ok(!pages.has("spec/0.1/reference"));
  });

  it("publishes every bundle document at its $id path", () => {
    write("spec/draft/schema/path-grammar.abnf", 'path = "test"\n');
    assert.deepEqual(published(), {
      "v0.1/reserved-reasons.json": "spec/0.1/reserved-reasons.json",
      "v0.1/verdict.schema.json": "spec/0.1/schema/generated/verdict.schema.json",
      "v0.1/conformance/vectors.schema.json": "conformance/0.1/vectors.schema.json",
      "v0.2/reserved-reasons.json": "spec/0.2/reserved-reasons.json",
      "v0.2/verdict.schema.json": "spec/0.2/schema/generated/verdict.schema.json",
      "v0.2/conformance/vectors.schema.json": "conformance/0.2/vectors.schema.json",
      "v0.10/reserved-reasons.json": "spec/0.10/reserved-reasons.json",
      "v0.10/verdict.schema.json": "spec/0.10/schema/generated/verdict.schema.json",
      "v0.10/conformance/vectors.schema.json": "conformance/0.10/vectors.schema.json",
      "draft/reserved-reasons.json": "spec/draft/reserved-reasons.json",
      "draft/verdict.schema.json": "spec/draft/schema/generated/verdict.schema.json",
      "draft/path-grammar.abnf": "spec/draft/schema/path-grammar.abnf",
      "draft/conformance/vectors.schema.json": "conformance/draft/schema/generated/vectors.schema.json",
    });
  });

  it("skips the draft package's installed dependencies", () => {
    const before = published();
    write("spec/draft/package.json", JSON.stringify({ name: "@agent-hooks/spec-draft" }));
    write("spec/draft/node_modules/dependency/tsconfig.json", "{ // not JSON\n}\n");
    assert.deepEqual(published(), before);
  });

  it("lets bundles share a published path only with identical bytes", () => {
    bundle("0.3", "v0.2", "0.2");
    assert.ok(schemaFiles(root).has("v0.2/verdict.schema.json"));
    bundle("0.3", "v0.2", "changed");
    assert.throws(
      () => schemaFiles(root),
      /spec\/0\.3\/reserved-reasons\.json and spec\/0\.2\/reserved-reasons\.json both publish schema\/v0\.2\/reserved-reasons\.json.*@baseUri/,
    );
  });

  it("rejects a bundle that publishes under more than one path", () => {
    write("spec/0.2/reserved-reasons.json", document("draft/reserved-reasons.json"));
    assert.throws(() => schemaFiles(root), /spec\/0\.2 publishes under \["draft","v0\.2"\]/);
  });

  it("rejects an $id outside the published schema folder", () => {
    for (const id of [
      "https://example.invalid/schema/v0.1/x.json",
      `${ID_BASE}v0.1/../x.json`,
      `${ID_BASE}v0.1`,
      `${ID_BASE}v0.1/x.txt`,
      `${ID_BASE}v0.1/x.json\n::error::injected`,
    ]) {
      write("spec/0.1/reserved-reasons.json", JSON.stringify({ $id: id }));
      assert.throws(
        () => schemaFiles(root),
        (error: Error) =>
          error.message ===
          `spec/0.1/reserved-reasons.json: $id must name a .json file under ${ID_BASE}`,
        id,
      );
    }
  });
});
