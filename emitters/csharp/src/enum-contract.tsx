// Copyright (c) Microsoft. All rights reserved.

import { code, For, List, type Children } from "@alloy-js/core";
import * as cs from "@alloy-js/csharp";
import type { Enum } from "@typespec/compiler";
import * as ef from "@typespec/emitter-framework/csharp";
import { JsonConverterAttribute, JsonConverterDeclaration } from "./json-components.js";

export function enumExtensionsName(name: string): string {
  return `${name}Extensions`;
}

/**
 * A string-backed extensible value: known values are static properties, and
 * any other JSON string is kept verbatim so it reaches the hook and
 * round-trips unchanged.
 */
export function ExtensibleStringContract(props: { type: Enum; name: string; doc?: Children }): Children {
  const name = props.name;
  const converterName = `${name}JsonConverter`;
  const extensionsName = enumExtensionsName(name);
  const policy = cs.useCSharpNamePolicy();
  const members = [...props.type.members.values()].map((member) => ({
    name: policy.getName(member.name, "enum-member"),
    wire: String(member.value ?? member.name),
  }));
  return (
    <List doubleHardline>
      <cs.StructDeclaration public readonly name={name} refkey={ef.efRefkey(props.type)}
        attributes={[<JsonConverterAttribute name={converterName} />]}
        interfaceTypes={[`IEquatable<${name}>`]} doc={props.doc}>
        <List doubleHardline>
          {"private readonly string? _value;"}
          <For each={members} doubleHardline>
            {(member) => code`
              /// <summary>The <c>${member.wire}</c> wire value.</summary>
              public static ${name} ${member.name} { get; } = new(${JSON.stringify(member.wire)});
            `}
          </For>
          {code`
            /// <summary>Initializes a value from its wire string; any string is accepted.</summary>
            /// <param name="value">The wire string.</param>
            /// <exception cref="ArgumentNullException"><paramref name="value" /> is <see langword="null" />.</exception>
            public ${name}(string value) => _value = value ?? throw new ArgumentNullException(nameof(value));
          `}
          {code`
            /// <summary>Gets the exact wire string, including values this version does not define.</summary>
            /// <exception cref="InvalidOperationException">The value is the uninitialized default.</exception>
            public string Value => _value ?? throw new InvalidOperationException(${JSON.stringify(`Uninitialized ${name}.`)});
          `}
          {code`
            /// <summary>Gets whether the value is one this version defines.</summary>
            public bool IsKnown => _value is ${members.map((member) => JSON.stringify(member.wire)).join(" or ")};
          `}
          {code`
            /// <inheritdoc />
            public bool Equals(${name} other) => string.Equals(_value, other._value, StringComparison.Ordinal);

            /// <inheritdoc />
            public override bool Equals(object? obj) => obj is ${name} other && Equals(other);

            /// <inheritdoc />
            public override int GetHashCode() => _value is null ? 0 : StringComparer.Ordinal.GetHashCode(_value);

            /// <inheritdoc />
            public override string ToString() => _value ?? string.Empty;

            /// <summary>Compares two values by their wire strings.</summary>
            public static bool operator ==(${name} left, ${name} right) => left.Equals(right);

            /// <summary>Compares two values by their wire strings.</summary>
            public static bool operator !=(${name} left, ${name} right) => !left.Equals(right);
          `}
        </List>
      </cs.StructDeclaration>
      <cs.ClassDeclaration public static name={extensionsName}
        doc={<cs.DocSummary>{code`Wire-format conversion helpers for <see cref="${name}" />.`}</cs.DocSummary>}>
        {code`
          /// <summary>Returns the wire string for <paramref name="value" />.</summary>
          /// <param name="value">The value to convert.</param>
          /// <returns>The exact wire string.</returns>
          public static string ToWire(this ${name} value) => value.Value;
        `}
      </cs.ClassDeclaration>
      <JsonConverterDeclaration
        name={converterName}
        baseType={code`ExtensibleStringJsonConverter<${name}>`}
        baseArguments={[`static wire => new ${name}(wire)`, `static value => value.Value`]}
        doc={<cs.DocSummary>{code`JSON converter that reads any JSON string as <see cref="${name}" /> and writes its exact wire string.`}</cs.DocSummary>}
      />
    </List>
  );
}

export function EnumContract(props: { type: Enum; name: string }): Children {
  const reference = <ef.TypeExpression type={props.type} />;
  const extensionsName = enumExtensionsName(props.name);
  const converterName = `${props.name}JsonConverter`;
  const policy = cs.useCSharpNamePolicy();
  const entries = [...props.type.members.values()].map((member) => ({
    member: code`${reference}.${policy.getName(member.name, "enum-member")}`,
    wire: JSON.stringify(member.value ?? member.name),
  }));

  return (
    <List doubleHardline>
      <ef.EnumDeclaration
        public
        type={props.type}
        name={props.name}
        attributes={[<JsonConverterAttribute name={converterName} />]}
      />
      <cs.ClassDeclaration
        public
        static
        name={extensionsName}
        doc={<cs.DocSummary>{code`Wire-format conversion helpers for <see cref="${props.name}" />.`}</cs.DocSummary>}
      >
        <List doubleHardline>
          <cs.Method
            public
            static
            name="ToWire"
            returns="string"
            parameters={[{ name: "value", type: code`this ${reference}` }]}
            doc={
              <List hardline>
                <cs.DocSummary>{code`Returns the specification wire string for <paramref name="value" />.`}</cs.DocSummary>
                <cs.DocParam name="value">The enum value to convert.</cs.DocParam>
                <cs.DocReturns>{code`The wire string representation of <paramref name="value" />.`}</cs.DocReturns>
                {code`<exception cref="ArgumentOutOfRangeException"><paramref name="value" /> is not a defined <see cref="${props.name}" /> value.</exception>`}
              </List>
            }
            expression
          >
            {code`
              value switch
              {
                  ${<For each={entries} comma hardline enderPunctuation>
                    {(entry) => code`${entry.member} => ${entry.wire}`}
                  </For>}
                  _ => throw new ArgumentOutOfRangeException(nameof(value), value, null),
              }
            `}
          </cs.Method>
          <cs.Method
            public
            static
            name="TryParseWire"
            returns="bool"
            parameters={[
              { name: "wire", type: "string?" },
              { name: "value", type: reference, out: true },
            ]}
            doc={
              <List hardline>
                <cs.DocSummary>{code`Attempts to parse a wire string as <see cref="${props.name}" />.`}</cs.DocSummary>
                <cs.DocParam name="wire">The wire string to parse.</cs.DocParam>
                <cs.DocParam name="value">
                  {code`When this method returns <see langword="true" />, contains the parsed <see cref="${props.name}" /> value; otherwise, the default value.`}
                </cs.DocParam>
                <cs.DocReturns>
                  {code`<see langword="true" /> if <paramref name="wire" /> matched a defined value; otherwise, <see langword="false" />.`}
                </cs.DocReturns>
              </List>
            }
          >
            {code`
              ${reference}? parsed = wire switch
              {
                  ${<For each={entries} comma hardline enderPunctuation>
                    {(entry) => code`${entry.wire} => ${entry.member}`}
                  </For>}
                  _ => null,
              };
              value = parsed ?? default;
              return parsed.HasValue;
            `}
          </cs.Method>
        </List>
      </cs.ClassDeclaration>
      <JsonConverterDeclaration
        name={converterName}
        baseType={code`StringEnumJsonConverter<${reference}>`}
        baseArguments={[`${extensionsName}.ToWire`, `${extensionsName}.TryParseWire`]}
        doc={<cs.DocSummary>{code`JSON converter that serializes <see cref="${props.name}" /> values using their specification wire strings.`}</cs.DocSummary>}
      />
    </List>
  );
}
