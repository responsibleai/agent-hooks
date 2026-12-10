// Copyright (c) Microsoft. All rights reserved.

export type WireLiteral = boolean | string;

export type WireType =
  | { kind: "boolean" | "string" | "integer" | "float" | "json" | "null" }
  | { kind: "literal"; value: WireLiteral }
  | { kind: "ref"; name: string }
  | { kind: "array" | "record" | "nullable"; value: WireType };

export interface Field {
  readonly wireName: string;
  readonly optional: boolean;
  readonly type: WireType;
  readonly doc?: string;
}

export interface EnumMember {
  readonly name: string;
  readonly value: string;
  readonly doc?: string;
}

export type ObjectTag = {
  readonly wireName: string;
  readonly values: readonly {
    readonly variant: string;
    readonly value: WireLiteral;
    readonly optional: boolean;
  }[];
};

interface Named {
  readonly name: string;
  readonly doc?: string;
}

export type Declaration = Named & (
  | { kind: "model"; fields: readonly Field[]; additional: WireType | null; prohibitedKeys: readonly string[] }
  | { kind: "enum"; members: readonly EnumMember[]; open: boolean }
  | { kind: "alias"; type: WireType }
  | { kind: "union"; variants: readonly WireType[]; tag: ObjectTag }
);

export interface Operation extends Named {
  readonly request: WireType;
  readonly response: WireType;
}

export interface HookInterface extends Named {
  readonly operations: readonly Operation[];
}

export interface ContractGraph {
  readonly roots: readonly string[];
  readonly declarations: readonly Declaration[];
  readonly interfaces: readonly HookInterface[];
}
