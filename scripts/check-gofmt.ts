// Copyright (c) Microsoft. All rights reserved.

import { execFileSync } from "node:child_process";

const unformatted = execFileSync("gofmt", ["-l", "."], { encoding: "utf8" });
if (unformatted) {
  console.error(`gofmt violations:\n${unformatted}`);
  process.exitCode = 1;
}
