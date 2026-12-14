// Copyright (c) Microsoft. All rights reserved.

import assert from "node:assert/strict";
import test from "node:test";
import {
  compilePattern,
  emitRustPatternFn,
  evaluateCompiledPattern,
} from "./pattern-compiler.js";

const SPEC_08_PATTERNS = [
  "^(?!host_error:).*",
  "^(?!host_error:|host_warning:).*",
  "^(jcs-sha256|(?!jcs)[a-z][a-z0-9_-]*)$",
  "^(jcs-sha256|(?!jcs)[a-z][a-z0-9_-]{0,63})$",
  "^[a-z0-9][a-z0-9._-]{0,63}$",
  "^[a-z0-9_-]{1,64}$",
  "^[a-z][a-z0-9_-]*(\\.[a-z][a-z0-9_-]*)+$",
  "^[a-z][a-z0-9_-]{0,63}$",
  "^[a-z][a-z0-9_]*$",
  "^sha256:[0-9a-f]{64}$",
] as const;

const EDGE_INPUTS: readonly string[] = [
  "",
  "a",
  "0",
  "A",
  "_",
  "-",
  ".",
  "\n",
  "\r",
  "\u2028",
  "\u2029",
  "a\n",
  "a\r",
  "a\u2028",
  "a\u2029",
  "a\nb",
  "\nhost_error:foo",
  "host_error:",
  "host_error:timeout",
  "host_error:timeout\nline2",
  "host_error",
  "xhost_error:foo",
  "host_warning:",
  "host_warning:control_failed",
  "host_warning:control_failed\nline2",
  "host_warning",
  "xhost_warning:foo",
  "custom:reason\nwith_newline",
  "jcs",
  "jc",
  "jcs-",
  "jcs_",
  "jcsfoo",
  "jcs-sha256",
  "jcs-sha256\n",
  "jcs-sha256x",
  "jcs-sha25",
  "hmac-sha256-k1",
  "a" + "b".repeat(62),
  "a" + "b".repeat(63),
  "a" + "b".repeat(64),
  "a" + "b".repeat(65),
  "0" + "a".repeat(63),
  "0" + "a".repeat(64),
  "a.b",
  "a.b.c",
  "a_1-2.b_3-4.c",
  "a..b",
  "a.",
  ".a",
  "a.0b",
  "a.b\n",
  "a.B",
  "com.example.egress",
  "com.example.egress-v2",
  "sha256:" + "0".repeat(63),
  "sha256:" + "0123456789abcdef".repeat(4),
  "sha256:" + "0".repeat(64) + "\n",
  "sha256:" + "0".repeat(65),
  "sha256:" + "A".repeat(64),
  "sha256:" + "g".repeat(64),
  "valid_ns",
  "valid_ns_1",
  "invalid-ns",
  "invalid.ns",
  "0invalid",
  "a\u00e9",
  "a\u{1F600}",
];

test("compiled spec/0.8 patterns match ECMA-262 RegExp on all edge cases", () => {
  for (const pattern of SPEC_08_PATTERNS) {
    const compiled = compilePattern(pattern);
    const re = new RegExp(pattern);
    for (const input of EDGE_INPUTS) {
      assert.equal(
        evaluateCompiledPattern(compiled, input),
        re.test(input),
        `Mismatch for pattern ${JSON.stringify(pattern)} on input ${JSON.stringify(input)}`,
      );
    }
    const rust = emitRustPatternFn("match_test", compiled);
    assert.ok(rust.startsWith("fn match_test(value: &str) -> bool {"));
  }
});

test("anchored dot-star rejects all ECMA-262 line terminators", () => {
  const pattern = "^(?!host_error:).*$";
  const compiled = compilePattern(pattern);
  const re = new RegExp(pattern);
  for (const input of ["", "ok", "host_error:x", "ok\n", "ok\r", "ok\u2028", "ok\u2029", "\n"]) {
    assert.equal(
      evaluateCompiledPattern(compiled, input),
      re.test(input),
      `Mismatch for ${pattern} on ${JSON.stringify(input)}`,
    );
  }
});

test("unsupported or backtracking regex constructs fail codegen loudly", () => {
  const unsupported = [
    "abc", // unanchored start
    "^abc", // unanchored end without trailing .*
    "^(a+)+$", // backtracking nested quantifier
    "^[a-z]+a$", // backtracking variable-to-overlapping literal
    "^foo\\d+$", // unsupported shorthand class
    "^[^a-z]+$", // negated char class
    "^(?=foo)foobar$", // positive lookahead
    "^(?<=foo)bar$", // lookbehind
    "^[a-z]+?$", // lazy quantifier
    "^(a|b)\\1$", // backreference
    "^[z-a]$", // inverted range
    "^a(b|c)+$", // alternation inside nested group
    "^(?!foo[0-9]).*", // non-literal in negative lookahead
    "^a(?!b)c$", // lookahead not at start of branch
    "^[a-z].*x$", // dot not trailing
    "^a|b$", // ungrouped top-level alternation (^a OR b$)
    "^(a)|(b)$", // ungrouped top-level alternation between groups
    "^a*b?a$", // ambiguous nullable continuation requires backtracking
    "^a+b*c?a$", // chained nullable continuations require backtracking
    "^a?a$", // optional atom overlapping follower
    "^(a+){2}$", // fixed-repeat group with overlapping variable tail
    "^(ab)?ab$", // optional group overlapping follower
    "^(a?b)+a$", // repeated group starting with nullable prefix overlapping follower
    "^a{0}$", // zero-maximum quantifier
    "^(a.*)b$", // dot-star inside group followed by another step requires backtracking
    "^(a.*)?b$", // optional group with dot-star followed by another step
    "^(a.*)+$", // repeated group containing dot-star requires backtracking
    "^(a.*){2}$", // fixed-repeat group containing dot-star requires backtracking
    "^(a.+)b$", // dot-plus inside group
    "^(a.)b$", // dot inside group
    "^((a.*)b|c)$", // dot-star inside group followed by step in alternation branch
  ];
  for (const pattern of unsupported) {
    assert.throws(
      () => compilePattern(pattern),
      /Unsupported ECMA-262 @pattern/,
      `Expected compilePattern to reject ${JSON.stringify(pattern)}`,
    );
  }
});
