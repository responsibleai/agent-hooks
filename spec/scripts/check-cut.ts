// Copyright (c) Microsoft. All rights reserved.

import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";

const [version, root = path.resolve(import.meta.dirname, "../..")] = process.argv.slice(2);
const project = "https://responsibleai.github.io/agent-hooks/schema/";
const base = `${project}v${version}/`;
const read = (file: string): unknown => JSON.parse(readFileSync(file, "utf8"));
const ajv = new Ajv2020();
addFormats(ajv);

const maps = ["$defs", "definitions", "properties", "patternProperties", "dependentSchemas"] as const;
const lists = ["allOf", "anyOf", "oneOf", "prefixItems"] as const;
const singles = ["not", "if", "then", "else", "items", "contains", "propertyNames",
  "additionalProperties", "unevaluatedProperties", "unevaluatedItems", "contentSchema"] as const;

type Schema = boolean | SchemaObject;
interface SchemaObject
  extends Partial<Record<"$ref" | "$dynamicRef" | "$recursiveRef", string>>,
    Partial<Record<(typeof maps)[number], Record<string, Schema>>>,
    Partial<Record<(typeof lists)[number], Schema[]>>,
    Partial<Record<(typeof singles)[number], Schema>> {
  $id?: string;
  dependencies?: Record<string, Schema | string[]>;
}

type NumberedSchema = SchemaObject & { $id: string };

function register(file: string): NumberedSchema {
  const schema = read(file);
  if (!schema || typeof schema !== "object" || !("$id" in schema) ||
      typeof schema.$id !== "string" || !schema.$id.startsWith(base)) {
    throw new Error(`expected a numbered $id in ${file}`);
  }
  // addSchema validates the keyword shapes before checkRefs walks them.
  const numbered = schema as NumberedSchema;
  ajv.addSchema(numbered);
  return numbered;
}

// AJV compiles reachable schemas. Check refs in unused definitions too, but
// don't treat a literal "$ref" in a const, default or example as a schema.
function resolve(value: string, parent: string): string {
  const uri = new URL(value, parent).href;
  if (uri.startsWith(project) && !uri.startsWith(base)) {
    throw new Error(`expected a reference or identifier under ${base}, got ${uri}`);
  }
  return uri;
}

function checkRefs(schema: Schema, parent: string): void {
  if (typeof schema === "boolean") return;
  const uri = schema.$id === undefined ? parent : resolve(schema.$id, parent);
  for (const key of ["$ref", "$dynamicRef", "$recursiveRef"] as const) {
    const value = schema[key];
    if (typeof value !== "string") continue;
    const ref = resolve(value, uri);
    if (!ajv.getSchema(ref)) throw new Error(`unresolved ${key} ${ref} in ${uri}`);
  }
  for (const key of maps) {
    for (const child of Object.values(schema[key] ?? {})) checkRefs(child, uri);
  }
  for (const key of lists) {
    for (const child of schema[key] ?? []) checkRefs(child, uri);
  }
  for (const child of Object.values(schema.dependencies ?? {})) {
    if (!Array.isArray(child)) checkRefs(child, uri);
  }
  for (const key of singles) {
    if (schema[key] !== undefined) checkRefs(schema[key], uri);
  }
}

function check(): void {
  if (!version || !/^(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) {
    throw new Error("usage: tsx check-cut.ts MAJOR.MINOR [repository-root]");
  }
  const generated = path.join(root, "spec", version, "schema/generated");
  const files = readdirSync(generated, { recursive: true, encoding: "utf8" })
    .filter((f) => f.endsWith(".json"));
  if (!files.length) throw new Error(`no schemas in ${generated}`);
  const schemas = files.map((f) => register(path.join(generated, f)));
  const suite = path.join(root, "conformance", version);
  const grammar = register(path.join(suite, "vectors.schema.json"));
  if (grammar.$id !== base + "conformance/vectors.schema.json") {
    throw new Error(`unexpected vector grammar $id: ${grammar.$id}`);
  }
  // Compile each root, including schemas that no vector happens to use.
  for (const schema of [...schemas, grammar]) {
    ajv.getSchema(schema.$id);
    checkRefs(schema, schema.$id);
  }
  const validate = ajv.getSchema(grammar.$id);
  if (!validate) throw new Error(`unresolved grammar ${grammar.$id}`);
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
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
