// Copyright (c) Microsoft. All rights reserved.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";

export const releasedVersion = /^(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

const order = (a, b) => {
  const [am, an] = a.split(".").map(Number), [bm, bn] = b.split(".").map(Number);
  return am - bm || an - bn;
};

function vectors(dir) {
  return readdirSync(dir).filter((n) => /^AH-CTK-.*\.json$/.test(n)).map((name) => {
    const v = JSON.parse(readFileSync(path.join(dir, name), "utf8"));
    return { name, key: v.id ?? name, since: v.introduced_in };
  });
}

// Checks each draft vector's introduced_in marker against the released bundles
// under `conformance` (conformance/<MAJOR.MINOR>/vectors) and returns the errors.
//
// A released-version harness runs every vector not marked draft, so a release
// marker must name the first bundle that actually ships the vector. A draft
// marker may stay on a vector that a cut has already copied into a bundle:
// the cutter rewrites the marker only in the copy, so it is accepted when the
// copy names that bundle's own version.
export function introducedInErrors(conformance) {
  const released = readdirSync(conformance, { withFileTypes: true })
    .filter((e) => e.isDirectory() && releasedVersion.test(e.name)
      && existsSync(path.join(conformance, e.name, "vectors")))
    .map((e) => e.name).sort(order)
    .map((version) => [version, new Map(vectors(path.join(conformance, version, "vectors"))
      .map((v) => [v.key, v.since]))]);
  const errors = [];
  for (const { name, key, since } of vectors(path.join(conformance, "draft", "vectors"))) {
    const shipped = released.filter(([, ids]) => ids.has(key));
    if (since === "draft") {
      for (const [version, ids] of shipped) {
        const copy = ids.get(key);
        if (copy !== version) {
          errors.push(`${name}: marked draft but ships in ${version} as introduced_in ${copy ?? "(absent)"}`);
        }
      }
    } else if (typeof since === "string" && releasedVersion.test(since)) {
      const [first, ids] = shipped[0] ?? [];
      if (first !== since) {
        errors.push(`${name}: introduced_in ${since} but first ships in ${first ?? "no released bundle"}`);
      } else if (ids.get(key) !== undefined && ids.get(key) !== since) {
        errors.push(`${name}: introduced_in ${since} but ${since} ships it as introduced_in ${ids.get(key)}`);
      }
    }
  }
  return errors;
}
