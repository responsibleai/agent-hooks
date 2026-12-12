// Copyright (c) Microsoft. All rights reserved.

export type WireLiteral = boolean | string;

export interface WireConstraints {
  readonly minValue?: number;
  readonly maxValue?: number;
  readonly minValueRaw?: string;
  readonly maxValueRaw?: string;
  readonly minLength?: number;
  readonly maxLength?: number;
  readonly pattern?: string;
  readonly minItems?: number;
  readonly maxItems?: number;
  readonly uniqueItems?: boolean;
  readonly dateTime?: boolean;
}

export interface EnumLiteralRef {
  readonly enumName: string;
  readonly memberName: string;
}

export type WireType =
  | { readonly kind: "boolean" | "string" | "float" | "json" | "null" | "timestamp" }
  | { readonly kind: "integer"; readonly unsigned: boolean }
  | { readonly kind: "literal"; readonly value: WireLiteral; readonly enumRef?: EnumLiteralRef }
  | { readonly kind: "ref"; readonly name: string }
  | { readonly kind: "array" | "record" | "nullable"; readonly value: WireType };

export interface Field {
  readonly wireName: string;
  readonly optional: boolean;
  readonly type: WireType;
  readonly constraints?: WireConstraints;
  readonly doc?: string;
}

export interface EnumMember {
  readonly name: string;
  readonly value: string;
  readonly doc?: string;
}

export interface ObjectTagValue {
  readonly variant: string;
  readonly variantName: string;
  readonly value: WireLiteral;
  readonly optional: boolean;
}

export interface ObjectTag {
  readonly wireName: string;
  readonly values: readonly ObjectTagValue[];
}

export interface Named {
  readonly name: string;
  readonly doc?: string;
}

export type Declaration = Named & (
  | {
      readonly kind: "model";
      readonly fields: readonly Field[];
      readonly additional: WireType | null;
      readonly prohibitedKeys: readonly string[];
      readonly recordAllOfProfiles?: readonly string[];
    }
  | {
      readonly kind: "enum";
      readonly members: readonly EnumMember[];
      readonly open: boolean;
      readonly baseEnumName?: string;
    }
  | {
      readonly kind: "alias";
      readonly type: WireType;
      readonly constraints?: WireConstraints;
      readonly keyPattern?: string;
    }
  | {
      readonly kind: "union";
      readonly variants: readonly WireType[];
      readonly tag: ObjectTag;
    }
);

export interface Operation extends Named {
  readonly request: WireType;
  readonly response: WireType;
}

export interface HookInterface extends Named {
  readonly operations: readonly Operation[];
}

export interface PointTransformTarget {
  readonly member: string;
  readonly path: readonly string[];
}

export interface JcsRequiredMember {
  readonly key: string;
  readonly subfields: readonly string[] | null;
}

export interface PointMetadata {
  readonly enumMemberName: string;
  readonly wireName: string;
  readonly requestModel: string;
  readonly responseModel: string;
  readonly transformTarget: PointTransformTarget | null;
  readonly allowsEscalate: boolean;
  readonly jcsRequiredMembers: readonly JcsRequiredMember[];
}

export interface ContractGraph {
  readonly edition: string;
  readonly specVersion: string;
  readonly roots: readonly string[];
  readonly declarations: readonly Declaration[];
  readonly interfaces: readonly HookInterface[];
  readonly points: readonly PointMetadata[];
}
