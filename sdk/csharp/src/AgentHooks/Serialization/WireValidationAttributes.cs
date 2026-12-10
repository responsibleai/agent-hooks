// Copyright (c) Microsoft. All rights reserved.

namespace ResponsibleAI.AgentHooks;

// Wire constraints the C# property types cannot express, emitted from the TypeSpec
// decorators onto the generated contracts. Everything else (names, requiredness,
// value types, enums, unions) is read from the contracts themselves.

/// <summary>String length bounds in Unicode scalar values (TypeSpec <c>@minLength</c> / <c>@maxLength</c>).</summary>
[AttributeUsage(AttributeTargets.Property)]
internal sealed class WireLengthAttribute : Attribute
{
    public int Min { get; set; } = -1;

    public int Max { get; set; } = -1;
}

/// <summary>An ECMA-262 pattern the string must match (TypeSpec <c>@pattern</c>).</summary>
[AttributeUsage(AttributeTargets.Property)]
internal sealed class WirePatternAttribute(string pattern) : Attribute
{
    public string Pattern { get; } = pattern;
}

/// <summary>Inclusive numeric bounds (TypeSpec <c>@minValue</c> / <c>@maxValue</c>).</summary>
[AttributeUsage(AttributeTargets.Property)]
internal sealed class WireRangeAttribute : Attribute
{
    public double Min { get; set; } = double.NaN;

    public double Max { get; set; } = double.NaN;
}

/// <summary>Array bounds and uniqueness (TypeSpec <c>@minItems</c> / <c>@maxItems</c> / <c>@uniqueItems</c>).</summary>
[AttributeUsage(AttributeTargets.Property)]
internal sealed class WireItemsAttribute : Attribute
{
    public int Min { get; set; } = -1;

    public int Max { get; set; } = -1;

    public bool Unique { get; set; }
}

/// <summary>The fixed wire literal of a constant member.</summary>
[AttributeUsage(AttributeTargets.Property)]
internal sealed class WireConstAttribute(object value) : Attribute
{
    public object Value { get; } = value;
}

/// <summary>The member admits JSON <c>null</c> (TypeSpec <c>T | null</c>).</summary>
[AttributeUsage(AttributeTargets.Property)]
internal sealed class WireNullableAttribute : Attribute;

/// <summary>The wire value (or each array item) is an open string set, even if its CLR type is a closed enum.</summary>
[AttributeUsage(AttributeTargets.Property)]
internal sealed class WireOpenStringAttribute : Attribute;

/// <summary>A known member that must be absent despite the object being open.</summary>
[AttributeUsage(AttributeTargets.Class)]
internal sealed class WireForbiddenMemberAttribute(string name) : Attribute
{
    public string Name { get; } = name;
}

/// <summary>An ECMA-262 pattern every member name must match (JSON Schema <c>propertyNames</c>).</summary>
[AttributeUsage(AttributeTargets.Class)]
internal sealed class WireKeyPatternAttribute(string pattern) : Attribute
{
    public string Pattern { get; } = pattern;
}
