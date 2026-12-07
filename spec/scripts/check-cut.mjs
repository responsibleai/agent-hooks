// Copyright (c) Microsoft. All rights reserved.

import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";

const [version, root = "."] = process.argv.slice(2);
const project = "https://responsibleai.github.io/agent-hooks/schema/";
const base = `${project}v${version}/`;
const read = (file) => JSON.parse(readFileSync(file, "utf8"));
const ajv = new Ajv2020();
addFormats(ajv);

// AJV compiles reachable schemas. Check refs in unused definitions too, but
// don't treat a literal "$ref" in a const, default or example as a schema.
function resolve(value, parent) {
  const uri = new URL(value, parent).href;
  if (uri.startsWith(project) && !uri.startsWith(base)) {
    throw new Error(`expected a reference or identifier under ${base}, got ${uri}`);
  }
  return uri;
}

function checkRefs(schema, parent) {
  const uri = schema.$id === undefined ? parent : resolve(schema.$id, parent);
  for (const key of ["$ref", "$dynamicRef", "$recursiveRef"]) {
    if (typeof schema[key] !== "string") continue;
    const ref = resolve(schema[key], uri);
    if (!ajv.getSchema(ref)) throw new Error(`unresolved ${key} ${ref} in ${uri}`);
  }
  for (const key of ["$defs", "definitions", "properties", "patternProperties", "dependentSchemas"]) {
    for (const child of Object.values(schema[key] ?? {})) checkRefs(child, uri);
  }
  for (const key of ["allOf", "anyOf", "oneOf", "prefixItems"]) {
    for (const child of schema[key] ?? []) checkRefs(child, uri);
  }
  for (const child of Object.values(schema.dependencies ?? {})) {
    if (!Array.isArray(child)) checkRefs(child, uri);
  }
  for (const key of ["not", "if", "then", "else", "items", "contains", "propertyNames",
    "additionalProperties", "unevaluatedProperties", "unevaluatedItems", "contentSchema"]) {
    if (schema[key] !== undefined) checkRefs(schema[key], uri);
  }
}

function check() {
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) {
    throw new Error("usage: node spec/scripts/check-cut.mjs MAJOR.MINOR [repository-root]");
  }
  const generated = path.join(root, "spec", version, "schema/generated");
  const files = readdirSync(generated, { recursive: true }).filter((f) => f.endsWith(".json"));
  if (!files.length) throw new Error(`no schemas in ${generated}`);
  const schemas = files.map((f) => read(path.join(generated, f)));
  const suite = path.join(root, "conformance", version);
  const grammar = read(path.join(suite, "vectors.schema.json"));
  if (grammar.$id !== base + "conformance/vectors.schema.json") {
    throw new Error(`unexpected vector grammar $id: ${grammar.$id}`);
  }
  for (const schema of [...schemas, grammar]) {
    if (!schema.$id?.startsWith(base)) throw new Error(`expected a numbered $id, got ${schema.$id}`);
    ajv.addSchema(schema);
  }
  // Compile each root, including schemas that no vector happens to use.
  for (const schema of [...schemas, grammar]) {
    ajv.getSchema(schema.$id);
    checkRefs(schema, schema.$id);
  }
  const validate = ajv.getSchema(grammar.$id);
  const vectors = path.join(suite, "vectors");
  const cases = readdirSync(vectors).filter((f) => f.endsWith(".json"));
  if (!cases.length) throw new Error(`no vectors in ${vectors}`);
  for (const file of cases) {
    if (!validate(read(path.join(vectors, file)))) {
      throw new Error(`${file}: ${ajv.errorsText(validate.errors)}`);
    }
  }
}

try {
  check();
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
