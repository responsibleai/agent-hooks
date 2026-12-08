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
// marker must name the first bundle that actually ships the vector, and every
// bundle's copy must name that same first release. A draft marker may stay on
// a vector that only one cut has copied: the cutter rewrites the marker only in
// the copy, which then names that bundle's own version. A second cut of a
// vector still marked draft would make the later copy claim its own version as
// the first release, so that is rejected; mark the draft source with the first
// release before the next cut.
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
    const first = shipped[0]?.[0];
    if (since === "draft") {
      if (shipped.length > 1) {
        errors.push(`${name}: marked draft but already ships in ${first}; mark it ${first} before cutting ${shipped[1][0]}`);
      }
    } else if (typeof since === "string" && releasedVersion.test(since)) {
      if (first !== since) {
        errors.push(`${name}: introduced_in ${since} but first ships in ${first ?? "no released bundle"}`);
        continue;
      }
    } else {
      continue;
    }
    // The 0.1 bundle predates the marker, so an absent copy marker is accepted.
    for (const [version, ids] of shipped) {
      const copy = ids.get(key);
      if (copy !== undefined && copy !== first) {
        errors.push(`${name}: ${version} ships it as introduced_in ${copy}, but it first ships in ${first}`);
      } else if (copy === undefined && since === "draft") {
        errors.push(`${name}: marked draft but ships in ${version} as introduced_in (absent)`);
      }
    }
  }
  return errors;
}
