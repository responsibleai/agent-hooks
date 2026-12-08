// Copyright (c) Microsoft. All rights reserved.

import { render } from "@alloy-js/core";
import { List, Output } from "@alloy-js/core/stc";
import { createRustNamePolicy } from "@alloy-js/rust";
import {
  CrateDirectory,
  Declaration,
  DeriveAttribute,
  DocComment,
  Field,
  Name,
  SourceFile,
  StructDeclaration,
} from "@alloy-js/rust/stc";

export interface RustField {
  readonly name: string;
  readonly type: string;
  readonly doc?: string;
}

export interface RustStruct {
  readonly name: string;
  readonly fields: readonly RustField[];
  readonly doc?: string;
}

export function renderRustStructs(structs: readonly RustStruct[]): string {
  const derives = ["Clone", "Debug"];
  const declarations = structs.map(({ name, fields, doc }) => {
    if (fields.length === 0) {
      // A full Alloy block can wrap even when empty if the name is long.
      return Declaration({
        name,
        nameKind: "struct",
        pub: true,
        doc: doc ? DocComment().children(doc) : undefined,
        attributes: [DeriveAttribute({ traits: derives })],
      }).children("struct ", Name(), " {}");
    }
    return StructDeclaration({ name, doc, kind: "struct", pub: true, derives }).children(
      List({
        children: fields.map((field) => Field({ ...field, pub: true })),
        comma: true,
        hardline: true,
        enderPunctuation: true,
      }),
    );
  });
  const source = SourceFile({ path: "lib.rs" }).children(
    List({ children: declarations, doubleHardline: true }),
  );
  const crate = CrateDirectory({
    name: "alloy_preview",
    srcDir: null,
    includeCargoToml: false,
  }).children(source);
  const output = Output({ namePolicy: createRustNamePolicy() }).children(crate);
  const { contents } = render(output, { tabWidth: 4 });
  const [directory] = contents;
  if (contents.length !== 1 || directory?.kind !== "directory" || directory.contents.length !== 1) {
    throw new Error("Expected Alloy to render one crate with one Rust source file");
  }
  const [file] = directory.contents;
  if (file?.kind !== "file" || file.path !== "lib.rs" || !("contents" in file)) {
    throw new Error("Expected Alloy to render exactly one Rust source file");
  }
  return file.contents;
}
