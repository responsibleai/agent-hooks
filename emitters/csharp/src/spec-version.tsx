// Copyright (c) Microsoft. All rights reserved.

import { code, type Children } from "@alloy-js/core";
import type { Program, Type } from "@typespec/compiler";

const WIRE_PREFIX = "agent-hooks/";

/** Models whose `spec` literal names the version this TypeSpec source describes. */
const VERSION_SOURCES = ["ContextMetadata", "HostDeclaration"];

export interface SpecVersionInfo {
  wire: string;
  member: string;
}

function specLiteral(program: Program, modelName: string): string {
  const model = program.getGlobalNamespaceType().namespaces.get("AgentHooks")?.models.get(modelName);
  const type: Type | undefined = model?.properties.get("spec")?.type;
  if (type?.kind !== "String") throw new Error(`AgentHooks.${modelName}.spec must be a string literal.`);
  return type.value;
}

/** `agent-hooks/draft` -> `Draft`; `agent-hooks/0.2` -> `V0_2`. */
function memberName(wire: string): string {
  const version = wire.slice(WIRE_PREFIX.length);
  if (/^\d+\.\d+$/.test(version)) return `V${version.replace(".", "_")}`;
  if (/^[a-z]+$/.test(version)) return version[0].toUpperCase() + version.slice(1);
  throw new Error(`Unsupported spec version: ${wire}`);
}

export function resolveSpecVersion(program: Program): SpecVersionInfo {
  const wires = new Set(VERSION_SOURCES.map((name) => specLiteral(program, name)));
  if (wires.size !== 1) throw new Error(`Spec version literals disagree: ${[...wires].join(", ")}`);
  const [wire] = wires;
  if (!wire.startsWith(WIRE_PREFIX)) throw new Error(`Spec version must start with ${WIRE_PREFIX}: ${wire}`);
  return { wire, member: memberName(wire) };
}

/**
 * The public version enum and its internal wire mapping. Only one TypeSpec
 * project emits C# today, so the enum has one member; supporting several
 * versions needs one shared enum with stable member values, not one per project.
 */
export function SpecVersionDeclarations(props: { info: SpecVersionInfo }): Children {
  const { wire, member } = props.info;
  return code`
    /// <summary>An Agent Hooks specification version supported by this SDK.</summary>
    /// <remarks>Each member names one fixed version; new versions add members. <c>0</c> is reserved.</remarks>
    public enum SpecVersion
    {
        /// <summary><c>${wire}</c>.</summary>
        ${member} = 1,
    }

    internal static class SpecVersionExtensions
    {
        internal static string ToWireString(this SpecVersion version) => version switch
        {
            SpecVersion.${member} => ${JSON.stringify(wire)},
            _ => throw new ArgumentOutOfRangeException(nameof(version), version, "Unsupported specification version."),
        };
    }
  `;
}
