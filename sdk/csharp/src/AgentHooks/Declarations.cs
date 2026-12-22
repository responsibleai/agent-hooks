// Copyright (c) Microsoft. All rights reserved.

using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using static ResponsibleAI.AgentHooks.SurfaceCapabilityExtensions;
using static ResponsibleAI.AgentHooks.CompositionProfileExtensions;
using static ResponsibleAI.AgentHooks.ConflictResolutionExtensions;
using static ResponsibleAI.AgentHooks.EnforcementModeExtensions;
using static ResponsibleAI.AgentHooks.OnApprovalExtensions;
using static ResponsibleAI.AgentHooks.OnErrorExtensions;
using static ResponsibleAI.AgentHooks.ToolSeamHostErrorExtensions;

namespace ResponsibleAI.AgentHooks;

/// <summary>Describes what the host runtime can honor (§13.1); a declaration's surface must be a subset of it.</summary>
/// <param name="Capabilities">The set of specification capabilities implemented by the host.</param>
/// <param name="ToolSeamPosture">The tool-seam host-error posture implemented by the host.</param>
public sealed record HostSurface(IReadOnlySet<SurfaceCapability> Capabilities, ToolSeamHostError ToolSeamPosture = ToolSeamHostError.Continue)
{
    /// <summary>Gets the default surface: model and tool calls with 64-bit and big-integer JSON, buffered output, and <see cref="ToolSeamHostError.Continue" />.</summary>
    public static HostSurface Default { get; } = new(new HashSet<SurfaceCapability>
    {
        SurfaceCapability.HostDeclaration, SurfaceCapability.ModelCalls, SurfaceCapability.ToolCalls, SurfaceCapability.ParallelToolCalls,
        SurfaceCapability.MultiTurn, SurfaceCapability.Int64Json, SurfaceCapability.BigintJson,
    });

    /// <summary>
    /// Gets or initializes the exposure bound the host enforces for unbuffered caller-bound output (§12.1a).
    /// A declaration that omits <c>surface</c> inherits this bound and resolves to unbuffered output.
    /// </summary>
    public string? ExposureBound { get; init; }

    /// <summary>Gets the §3.2 floor interception points plus the model and tool point pairs implied by <see cref="Capabilities" />.</summary>
    public IReadOnlySet<InterceptionPoint> InterceptionPoints => Points.All
        .Where(p => p switch
        {
            InterceptionPoint.PreModelCall or InterceptionPoint.PostModelCall => Capabilities.Contains(SurfaceCapability.ModelCalls),
            InterceptionPoint.PreToolCall or InterceptionPoint.PostToolCall => Capabilities.Contains(SurfaceCapability.ToolCalls),
            _ => true,
        })
        .ToHashSet();
}

/// <summary>One declared interceptor binding passed to the factory registered for its <see cref="Kind" />.</summary>
/// <param name="Id">The unique binding identifier from the declaration (also used as its verdict-slot label).</param>
/// <param name="Kind">The registered binding kind name.</param>
/// <param name="Config">A deep clone of the binding's <c>config</c> JSON value, defaulting to an empty JSON object when omitted.</param>
public sealed record BindingDefinition(string Id, string Kind, JsonNode? Config);

/// <summary>The named runtime components a host declaration may reference (§7.7).</summary>
/// <param name="surface">The surface the host runtime can honor; defaults to <see cref="HostSurface.Default" /> when <see langword="null" />.</param>
public sealed class HostRegistry(HostSurface? surface = null)
{
    internal sealed record KindRegistration(
        Func<BindingDefinition, IHookInterceptor>? SyncInterceptorFactory,
        Func<BindingDefinition, object>? SyncHookFactory,
        Func<BindingDefinition, CancellationToken, Task<IHookInterceptor>>? AsyncInterceptorFactory,
        Func<BindingDefinition, CancellationToken, Task<object>>? AsyncHookFactory,
        Action<BindingDefinition>? ValidateConfig)
    {
        internal bool IsAsync => AsyncInterceptorFactory is not null || AsyncHookFactory is not null;
    }

    internal readonly Dictionary<string, KindRegistration> Kinds = new(StringComparer.Ordinal);
    internal readonly Dictionary<string, IdentityProvider> IdentityProviders = new(StringComparer.Ordinal);
    internal readonly Dictionary<string, IRawApprovalResolver> Resolvers = new(StringComparer.Ordinal);
    internal readonly Dictionary<string, Func<JsonObject, JsonObject>> Redactors = new(StringComparer.Ordinal);
    internal Action<ControlFailureNotice>? Notifier;
    internal Action<InterceptionRecord>? Sink;

    /// <summary>Gets the surface the host runtime can honor.</summary>
    public HostSurface Surface { get; } = surface ?? HostSurface.Default;

    /// <summary>Registers a factory that instantiates low-level interceptors for bindings of <paramref name="kind" />.</summary>
    /// <param name="kind">The binding kind identifier referenced by <c>bindings[].kind</c>.</param>
    /// <param name="factory">Factory creating an <see cref="IHookInterceptor" /> from a <see cref="BindingDefinition" />.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="kind" /> or <paramref name="factory" /> is <see langword="null" />.</exception>
    public HostRegistry AddKind(string kind, Func<BindingDefinition, IHookInterceptor> factory) =>
        AddKind(kind, factory, null);

    /// <summary>Registers a factory that instantiates low-level interceptors for bindings of <paramref name="kind" />.</summary>
    /// <param name="kind">The binding kind identifier referenced by <c>bindings[].kind</c>.</param>
    /// <param name="factory">Factory creating an <see cref="IHookInterceptor" /> from a <see cref="BindingDefinition" />.</param>
    /// <param name="validateConfig">
    /// Optional validator invoked before instantiation and during <see cref="HookEmitter.ValidateDeclaration(string, HostRegistry)" />.
    /// Throw any exception to refuse the binding with <c>declaration_error:binding_rejected</c>.
    /// </param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="kind" /> or <paramref name="factory" /> is <see langword="null" />.</exception>
    public HostRegistry AddKind(
        string kind,
        Func<BindingDefinition, IHookInterceptor> factory,
        Action<BindingDefinition>? validateConfig)
    {
        ArgumentNullException.ThrowIfNull(kind);
        ArgumentNullException.ThrowIfNull(factory);
        Kinds[kind] = new(factory, null, null, null, validateConfig);
        return this;
    }

    /// <summary>
    /// Registers a factory that instantiates typed hook objects (implementing one or more generated per-point hook
    /// interfaces such as <see cref="IPreToolCallHook" />) for bindings of <paramref name="kind" />.
    /// </summary>
    /// <param name="kind">The binding kind identifier referenced by <c>bindings[].kind</c>.</param>
    /// <param name="factory">Factory creating a typed hook instance from a <see cref="BindingDefinition" />.</param>
    /// <param name="validateConfig">
    /// Optional validator invoked before instantiation and during <see cref="HookEmitter.ValidateDeclaration(string, HostRegistry)" />.
    /// Throw any exception to refuse the binding with <c>declaration_error:binding_rejected</c>.
    /// </param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="kind" /> or <paramref name="factory" /> is <see langword="null" />.</exception>
    public HostRegistry AddHookKind(
        string kind,
        Func<BindingDefinition, object> factory,
        Action<BindingDefinition>? validateConfig = null)
    {
        ArgumentNullException.ThrowIfNull(kind);
        ArgumentNullException.ThrowIfNull(factory);
        Kinds[kind] = new(null, factory, null, null, validateConfig);
        return this;
    }

    /// <summary>
    /// Registers an asynchronous factory that instantiates low-level interceptors for bindings of
    /// <paramref name="kind" /> (used by <see cref="HookEmitter.FromDeclarationAsync(string, HostRegistry, CancellationToken)" />).
    /// </summary>
    /// <param name="kind">The binding kind identifier referenced by <c>bindings[].kind</c>.</param>
    /// <param name="factory">Asynchronous factory creating an <see cref="IHookInterceptor" /> from a <see cref="BindingDefinition" />.</param>
    /// <param name="validateConfig">
    /// Optional validator invoked before instantiation and during <see cref="HookEmitter.ValidateDeclaration(string, HostRegistry)" />.
    /// Throw any exception to refuse the binding with <c>declaration_error:binding_rejected</c>.
    /// </param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="kind" /> or <paramref name="factory" /> is <see langword="null" />.</exception>
    public HostRegistry AddKind(
        string kind,
        Func<BindingDefinition, CancellationToken, Task<IHookInterceptor>> factory,
        Action<BindingDefinition>? validateConfig = null)
    {
        ArgumentNullException.ThrowIfNull(kind);
        ArgumentNullException.ThrowIfNull(factory);
        Kinds[kind] = new(null, null, factory, null, validateConfig);
        return this;
    }

    /// <summary>
    /// Registers an asynchronous factory that instantiates typed hook objects (implementing one or more generated
    /// per-point hook interfaces such as <see cref="IPreToolCallHook" />) for bindings of
    /// <paramref name="kind" /> (used by <see cref="HookEmitter.FromDeclarationAsync(string, HostRegistry, CancellationToken)" />).
    /// </summary>
    /// <param name="kind">The binding kind identifier referenced by <c>bindings[].kind</c>.</param>
    /// <param name="factory">Asynchronous factory creating a typed hook instance from a <see cref="BindingDefinition" />.</param>
    /// <param name="validateConfig">
    /// Optional validator invoked before instantiation and during <see cref="HookEmitter.ValidateDeclaration(string, HostRegistry)" />.
    /// Throw any exception to refuse the binding with <c>declaration_error:binding_rejected</c>.
    /// </param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="kind" /> or <paramref name="factory" /> is <see langword="null" />.</exception>
    public HostRegistry AddHookKind(
        string kind,
        Func<BindingDefinition, CancellationToken, Task<object>> factory,
        Action<BindingDefinition>? validateConfig = null)
    {
        ArgumentNullException.ThrowIfNull(kind);
        ArgumentNullException.ThrowIfNull(factory);
        Kinds[kind] = new(null, null, null, factory, validateConfig);
        return this;
    }

    /// <summary>Registers a named custom context identity provider.</summary>
    /// <param name="provider">The identity provider, indexed by <see cref="IdentityProvider.Name" />.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="provider" /> is <see langword="null" />.</exception>
    public HostRegistry AddIdentityProvider(IdentityProvider provider)
    {
        ArgumentNullException.ThrowIfNull(provider);
        return Add(IdentityProviders, provider.Name, provider);
    }

    /// <summary>Registers a named typed approval resolver referenced by <c>configuration.approval.resolver</c>.</summary>
    /// <param name="name">The resolver name referenced in the declaration.</param>
    /// <param name="resolver">The typed approval resolver implementation.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="name" /> or <paramref name="resolver" /> is <see langword="null" />.</exception>
    public HostRegistry AddApprovalResolver(string name, IApprovalResolver resolver)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(resolver);
        return Add(Resolvers, name, new HookEmitterBuilder.TypedResolver(resolver.ResolveAsync));
    }

    /// <summary>Registers a named raw wire-JSON approval resolver referenced by <c>configuration.approval.resolver</c>.</summary>
    /// <param name="name">The resolver name referenced in the declaration.</param>
    /// <param name="resolver">The raw wire-JSON approval resolver implementation.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="name" /> or <paramref name="resolver" /> is <see langword="null" />.</exception>
    public HostRegistry AddApprovalResolver(string name, IRawApprovalResolver resolver)
    {
        ArgumentNullException.ThrowIfNull(name);
        return Add(Resolvers, name, resolver);
    }

    /// <summary>Registers a named typed approval resolver delegate referenced by <c>configuration.approval.resolver</c>.</summary>
    /// <param name="name">The resolver name referenced in the declaration.</param>
    /// <param name="resolver">The asynchronous delegate resolving a typed <see cref="ApprovalRequest" /> to a <see cref="IApprovalResolution" />.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="name" /> or <paramref name="resolver" /> is <see langword="null" />.</exception>
    public HostRegistry AddApprovalResolver(
        string name,
        Func<ApprovalRequest, CancellationToken, Task<IApprovalResolution>> resolver)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(resolver);
        return Add(Resolvers, name, new HookEmitterBuilder.TypedResolver(resolver));
    }

    /// <summary>Registers a named approval redactor referenced by <c>configuration.approval.redactor</c>.</summary>
    /// <param name="name">The redactor name referenced in the declaration.</param>
    /// <param name="redactor">Function producing the redacted request presented to the approval resolver.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="name" /> or <paramref name="redactor" /> is <see langword="null" />.</exception>
    public HostRegistry AddApprovalRedactor(string name, Func<JsonObject, JsonObject> redactor)
    {
        ArgumentNullException.ThrowIfNull(name);
        return Add(Redactors, name, redactor);
    }

    /// <summary>Sets the notifier invoked before an <c>on_error: continue</c> substitution takes effect.</summary>
    /// <param name="notifier">Callback invoked with each <see cref="ControlFailureNotice" />.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    public HostRegistry OnControlFailure(Action<ControlFailureNotice> notifier)
    {
        Notifier = notifier;
        return this;
    }

    /// <summary>Sets the sink that receives every emitted <see cref="InterceptionRecord" />.</summary>
    /// <param name="sink">Callback invoked once per emission.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    public HostRegistry WithRecordSink(Action<InterceptionRecord> sink)
    {
        Sink = sink;
        return this;
    }

    private HostRegistry Add<T>(Dictionary<string, T> map, string name, T value)
    {
        ArgumentNullException.ThrowIfNull(value);
        map[name] = value;
        return this;
    }
}

/// <summary>A payload-free finding explaining why a host declaration was refused.</summary>
/// <param name="Pointer">An RFC 6901 JSON Pointer into the declaration document, or empty string for document-level findings.</param>
/// <param name="Detail">Payload-free description of the refusal reason.</param>
public sealed record DeclarationFinding(string Pointer, string Detail);

/// <summary>Thrown when a host declaration is refused during staged validation (§7.7.6).</summary>
/// <param name="code">The <c>declaration_error:&lt;class&gt;</c> refusal class.</param>
/// <param name="findings">Payload-free findings produced by the refusing validation stage.</param>
public sealed class DeclarationException(string code, IReadOnlyList<DeclarationFinding> findings)
    : Exception($"{code}: {string.Join("; ", findings.Select(f => $"{(f.Pointer.Length == 0 ? "/" : f.Pointer)} {f.Detail}"))}")
{
    /// <summary>Gets the <c>declaration_error:*</c> refusal class (§7.7.6).</summary>
    public string Code { get; } = code;

    /// <summary>Gets the payload-free findings explaining why the declaration was refused.</summary>
    public IReadOnlyList<DeclarationFinding> Findings { get; } = findings;
}

public sealed partial class HookEmitter
{
    /// <summary>
    /// Validates and resolves a host declaration JSON document (§7.7.6) without instantiating interceptors.
    /// </summary>
    /// <param name="json">The declaration JSON text (at most 1 MiB, valid I-JSON with nesting depth at most 32).</param>
    /// <param name="registry">The registry supplying the host surface, named components, and optional config validators.</param>
    /// <returns>The resolved <see cref="HostDeclaration" /> with every specification default filled.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="json" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">The declaration is refused by one of the §7.7.6 validation stages or a registered config validator.</exception>
    public static HostDeclaration ValidateDeclaration(string json, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(json);
        ArgumentNullException.ThrowIfNull(registry);
        return Declarations.Validate(json, registry);
    }

    /// <summary>
    /// Validates and resolves a host declaration file on disk (§7.7.6) without instantiating interceptors.
    /// </summary>
    /// <param name="path">Path to a regular UTF-8 declaration file without a byte order mark and at most 1 MiB in size.</param>
    /// <param name="registry">The registry supplying the host surface, named components, and optional config validators.</param>
    /// <returns>The resolved <see cref="HostDeclaration" /> with every specification default filled.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="path" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// The file cannot be read, exceeds 1 MiB, starts with a UTF-8 BOM, or is invalid UTF-8
    /// (<c>declaration_error:unreadable</c>), or the document fails a subsequent §7.7.6 validation stage or config validator.
    /// </exception>
    public static HostDeclaration ValidateDeclarationFile(string path, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(path);
        ArgumentNullException.ThrowIfNull(registry);
        return ValidateDeclaration(Declarations.ReadDocument(path), registry);
    }

    /// <summary>
    /// Validates and resolves a typed <see cref="HostDeclaration" /> (§7.7.6) without instantiating interceptors.
    /// </summary>
    /// <param name="declaration">The typed host declaration contract instance.</param>
    /// <param name="registry">The registry supplying the host surface, named components, and optional config validators.</param>
    /// <returns>The resolved <see cref="HostDeclaration" /> with every specification default filled.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="declaration" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// <paramref name="declaration" /> cannot be serialized to valid I-JSON (<c>declaration_error:malformed</c>) or
    /// fails a subsequent §7.7.6 validation stage or config validator.
    /// </exception>
    public static HostDeclaration ValidateDeclaration(HostDeclaration declaration, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(declaration);
        ArgumentNullException.ThrowIfNull(registry);
        return ValidateDeclaration(Declarations.SerializeDeclaration(declaration), registry);
    }

    /// <summary>Builds a <see cref="HookEmitter" /> from a host declaration JSON document (§7.7).</summary>
    /// <param name="json">The declaration JSON text (at most 1 MiB, valid I-JSON with nesting depth at most 32).</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <returns>An immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="json" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">The declaration is refused by one of the §7.7.6 validation stages.</exception>
    /// <exception cref="InvalidOperationException">A referenced binding kind is registered with an asynchronous factory; call <see cref="FromDeclarationAsync(string, HostRegistry, CancellationToken)" /> instead.</exception>
    /// <remarks>
    /// Validation runs strictly in §7.7.6 stage order, refusing at the first failing stage:
    /// <c>declaration_error:malformed</c>, <c>spec_unsupported</c>, <c>invalid_field</c>,
    /// <c>inconsistent</c>, <c>surface_unsupported</c>, <c>reference_unresolved</c>, <c>kind_unknown</c>, and
    /// <c>binding_rejected</c>.
    /// </remarks>
    public static HookEmitter FromDeclaration(string json, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(json);
        ArgumentNullException.ThrowIfNull(registry);
        return Declarations.Load(json, registry).Build();
    }

    /// <summary>Builds a <see cref="HookEmitter" /> from a host declaration file on disk (§7.7).</summary>
    /// <param name="path">Path to a regular UTF-8 declaration file without a byte order mark and at most 1 MiB in size.</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <returns>An immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="path" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// The file cannot be read, exceeds 1 MiB, starts with a UTF-8 BOM, or is invalid UTF-8
    /// (<c>declaration_error:unreadable</c>), or the document fails a subsequent §7.7.6 validation stage.
    /// </exception>
    /// <exception cref="InvalidOperationException">A referenced binding kind is registered with an asynchronous factory; call <see cref="FromDeclarationFileAsync(string, HostRegistry, CancellationToken)" /> instead.</exception>
    public static HookEmitter FromDeclarationFile(string path, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(path);
        ArgumentNullException.ThrowIfNull(registry);
        return FromDeclaration(Declarations.ReadDocument(path), registry);
    }

    /// <summary>Builds a <see cref="HookEmitter" /> from a typed <see cref="HostDeclaration" /> (§7.7).</summary>
    /// <param name="declaration">The typed host declaration contract instance.</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <returns>An immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="declaration" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// <paramref name="declaration" /> cannot be serialized to valid I-JSON (<c>declaration_error:malformed</c>) or
    /// fails a subsequent §7.7.6 validation stage.
    /// </exception>
    /// <exception cref="InvalidOperationException">A referenced binding kind is registered with an asynchronous factory; call <see cref="FromDeclarationAsync(HostDeclaration, HostRegistry, CancellationToken)" /> instead.</exception>
    public static HookEmitter FromDeclaration(HostDeclaration declaration, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(declaration);
        ArgumentNullException.ThrowIfNull(registry);
        return FromDeclaration(Declarations.SerializeDeclaration(declaration), registry);
    }

    /// <summary>
    /// Asynchronously builds a <see cref="HookEmitter" /> from a host declaration JSON document (§7.7),
    /// supporting both synchronous and asynchronous kind factories.
    /// </summary>
    /// <param name="json">The declaration JSON text (at most 1 MiB, valid I-JSON with nesting depth at most 32).</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <param name="cancellationToken">A token that cancels asynchronous kind factory invocations.</param>
    /// <returns>A task resolving to an immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="json" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">The declaration is refused by one of the §7.7.6 validation stages.</exception>
    public static async Task<HookEmitter> FromDeclarationAsync(
        string json, HostRegistry registry, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(json);
        ArgumentNullException.ThrowIfNull(registry);
        return (await Declarations.LoadAsync(json, registry, cancellationToken)).Build();
    }

    /// <summary>
    /// Asynchronously builds a <see cref="HookEmitter" /> from a host declaration file on disk (§7.7),
    /// supporting both synchronous and asynchronous kind factories.
    /// </summary>
    /// <param name="path">Path to a regular UTF-8 declaration file without a byte order mark and at most 1 MiB in size.</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <param name="cancellationToken">A token that cancels asynchronous kind factory invocations.</param>
    /// <returns>A task resolving to an immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="path" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// The file cannot be read, exceeds 1 MiB, starts with a UTF-8 BOM, or is invalid UTF-8
    /// (<c>declaration_error:unreadable</c>), or the document fails a subsequent §7.7.6 validation stage.
    /// </exception>
    public static Task<HookEmitter> FromDeclarationFileAsync(
        string path, HostRegistry registry, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(path);
        ArgumentNullException.ThrowIfNull(registry);
        return FromDeclarationAsync(Declarations.ReadDocument(path), registry, cancellationToken);
    }

    /// <summary>
    /// Asynchronously builds a <see cref="HookEmitter" /> from a typed <see cref="HostDeclaration" /> (§7.7),
    /// supporting both synchronous and asynchronous kind factories.
    /// </summary>
    /// <param name="declaration">The typed host declaration contract instance.</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <param name="cancellationToken">A token that cancels asynchronous kind factory invocations.</param>
    /// <returns>A task resolving to an immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="declaration" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// <paramref name="declaration" /> cannot be serialized to valid I-JSON (<c>declaration_error:malformed</c>) or
    /// fails a subsequent §7.7.6 validation stage.
    /// </exception>
    public static Task<HookEmitter> FromDeclarationAsync(
        HostDeclaration declaration, HostRegistry registry, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(declaration);
        ArgumentNullException.ThrowIfNull(registry);
        return FromDeclarationAsync(Declarations.SerializeDeclaration(declaration), registry, cancellationToken);
    }

    /// <summary>
    /// Returns a new copy of the resolved typed declaration (every default filled), or <see langword="null" />
    /// when built programmatically.
    /// </summary>
    /// <returns>A fresh, caller-owned <see cref="HostDeclaration" /> on each call.</returns>
    public HostDeclaration? GetDeclaration() =>
        _resolvedDeclarationJson is null
            ? null
            : JsonSerializer.Deserialize<HostDeclaration>(_resolvedDeclarationJson, HookSerializer.Options);

    /// <summary>The resolved wire JSON declaration (every default filled), for exact JCS equivalence checks.</summary>
    internal JsonObject? ResolvedDeclaration { get; private init; }
}

/// <summary>The staged §7.7.6 declaration loader: each stage refuses with one error class before the next runs.</summary>
internal static class Declarations
{
    internal const int MaxDocumentBytes = 1 << 20;
    private const int MaxExposureBoundCharacters = 512;
    private static readonly InterceptionPoint[] Floor =
        [InterceptionPoint.AgentStartup, InterceptionPoint.Input, InterceptionPoint.Output, InterceptionPoint.AgentShutdown];
    private static readonly string[] Knobs = ["on_approval", "on_transform_conflict", "on_disagreement"];
    private static readonly UTF8Encoding StrictUtf8 = new(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);

    private sealed record Prepared(
        HookEmitterBuilder Builder,
        HashSet<InterceptionPoint> Points,
        List<JsonObject> Bindings,
        TimeSpan InterceptorTimeout,
        JsonObject ResolvedJson);

    internal static string SerializeDeclaration(HostDeclaration declaration)
    {
        try { return HookSerializer.Serialize(declaration).ToJsonString(); }
        catch (JsonException)
        {
            throw new DeclarationException("declaration_error:malformed", [new("", "not a valid I-JSON document")]);
        }
    }

    /// <summary>Reads a declaration file as BOM-less UTF-8 of at most <see cref="MaxDocumentBytes"/> bytes (§7.7.6).</summary>
    internal static string ReadDocument(string path)
    {
        byte[] bytes;
        try
        {
            if (!new FileInfo(path).Exists)
                throw Unreadable("the declaration is not a regular file");
            using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read);
            bytes = new byte[MaxDocumentBytes + 1];
            var read = 0;
            for (int n; read < bytes.Length && (n = stream.Read(bytes, read, bytes.Length - read)) > 0;) read += n;
            if (read > MaxDocumentBytes)
                throw Unreadable($"the declaration exceeds {MaxDocumentBytes} bytes");
            Array.Resize(ref bytes, read);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.Security.SecurityException or ArgumentException or NotSupportedException)
        {
            throw Unreadable($"the declaration cannot be read: {e.GetType().Name}");
        }
        if (bytes.AsSpan().StartsWith((ReadOnlySpan<byte>)[0xEF, 0xBB, 0xBF]))
            throw Unreadable("the declaration starts with a byte order mark");
        try { return StrictUtf8.GetString(bytes); }
        catch (DecoderFallbackException) { throw Unreadable("the declaration is not valid UTF-8"); }

        static DeclarationException Unreadable(string detail) => new("declaration_error:unreadable", [new("", detail)]);
    }

    private sealed class Findings : List<DeclarationFinding>
    {
        public void Bad(string pointer, string detail) => Add(new(pointer, detail));

        public void Refuse(string errorClass)
        {
            if (Count > 0) throw new DeclarationException("declaration_error:" + errorClass, [.. this]);
        }
    }

    internal static HostDeclaration Validate(string text, HostRegistry registry)
    {
        var prepared = Prepare(text, registry);
        for (var i = 0; i < prepared.Bindings.Count; i++)
        {
            var binding = prepared.Bindings[i];
            var registration = registry.Kinds[Str(binding["kind"])!];
            ValidateConfig(i, binding, registration);
        }
        return HookSerializer.Deserialize<HostDeclaration>(prepared.ResolvedJson);
    }

    internal static HookEmitterBuilder Load(string text, HostRegistry registry)
    {
        var prepared = Prepare(text, registry);
        foreach (var binding in prepared.Bindings)
        {
            var kind = Str(binding["kind"])!;
            if (registry.Kinds[kind].IsAsync)
            {
                throw new InvalidOperationException(
                    $"Binding kind '{kind}' is registered with an async factory; call HookEmitter.FromDeclarationAsync instead.");
            }
        }
        for (var i = 0; i < prepared.Bindings.Count; i++)
        {
            var binding = prepared.Bindings[i];
            var kind = Str(binding["kind"])!;
            var registration = registry.Kinds[kind];
            ValidateConfig(i, binding, registration);
            var definition = CreateDefinition(binding);
            if (registration.SyncInterceptorFactory is { } interceptorFactory)
            {
                IHookInterceptor? interceptor;
                try { interceptor = interceptorFactory(definition); }
                catch (Exception e)
                {
                    throw RejectBinding(i, $"the {definition.Kind} factory rejected the binding: {e.GetType().Name}");
                }
                if (interceptor is null)
                    throw RejectBinding(i, $"the {definition.Kind} factory returned no interceptor");
                BindInterceptor(binding, definition, prepared.Points, prepared.InterceptorTimeout, prepared.Builder, interceptor);
            }
            else
            {
                object? hook;
                try { hook = registration.SyncHookFactory!(definition); }
                catch (Exception e)
                {
                    throw RejectBinding(i, $"the {definition.Kind} factory rejected the binding: {e.GetType().Name}");
                }
                if (hook is null)
                    throw RejectBinding(i, $"the {definition.Kind} factory returned no hook");
                BindTypedHook(i, binding, definition, prepared.Points, prepared.InterceptorTimeout, prepared.Builder, hook);
            }
        }

        return FinalizeBuilder(prepared, registry);
    }

    internal static async Task<HookEmitterBuilder> LoadAsync(string text, HostRegistry registry, CancellationToken cancellationToken)
    {
        var prepared = Prepare(text, registry);
        for (var i = 0; i < prepared.Bindings.Count; i++)
        {
            cancellationToken.ThrowIfCancellationRequested();
            var binding = prepared.Bindings[i];
            var kind = Str(binding["kind"])!;
            var registration = registry.Kinds[kind];
            ValidateConfig(i, binding, registration);
            var definition = CreateDefinition(binding);
            if (registration.SyncInterceptorFactory is { } syncInterceptor)
            {
                IHookInterceptor? interceptor;
                try { interceptor = syncInterceptor(definition); }
                catch (Exception e)
                {
                    throw RejectBinding(i, $"the {definition.Kind} factory rejected the binding: {e.GetType().Name}");
                }
                if (interceptor is null)
                    throw RejectBinding(i, $"the {definition.Kind} factory returned no interceptor");
                BindInterceptor(binding, definition, prepared.Points, prepared.InterceptorTimeout, prepared.Builder, interceptor);
            }
            else if (registration.AsyncInterceptorFactory is { } asyncInterceptor)
            {
                IHookInterceptor? interceptor;
                try { interceptor = await asyncInterceptor(definition, cancellationToken); }
                catch (Exception e) when (e is not OperationCanceledException || !cancellationToken.IsCancellationRequested)
                {
                    throw RejectBinding(i, $"the {definition.Kind} factory rejected the binding: {e.GetType().Name}");
                }
                if (interceptor is null)
                    throw RejectBinding(i, $"the {definition.Kind} factory returned no interceptor");
                BindInterceptor(binding, definition, prepared.Points, prepared.InterceptorTimeout, prepared.Builder, interceptor);
            }
            else if (registration.SyncHookFactory is { } syncHook)
            {
                object? hook;
                try { hook = syncHook(definition); }
                catch (Exception e)
                {
                    throw RejectBinding(i, $"the {definition.Kind} factory rejected the binding: {e.GetType().Name}");
                }
                if (hook is null)
                    throw RejectBinding(i, $"the {definition.Kind} factory returned no hook");
                BindTypedHook(i, binding, definition, prepared.Points, prepared.InterceptorTimeout, prepared.Builder, hook);
            }
            else
            {
                object? hook;
                try { hook = await registration.AsyncHookFactory!(definition, cancellationToken); }
                catch (Exception e) when (e is not OperationCanceledException || !cancellationToken.IsCancellationRequested)
                {
                    throw RejectBinding(i, $"the {definition.Kind} factory rejected the binding: {e.GetType().Name}");
                }
                if (hook is null)
                    throw RejectBinding(i, $"the {definition.Kind} factory returned no hook");
                BindTypedHook(i, binding, definition, prepared.Points, prepared.InterceptorTimeout, prepared.Builder, hook);
            }
        }

        return FinalizeBuilder(prepared, registry);
    }

    private static HookEmitterBuilder FinalizeBuilder(Prepared prepared, HostRegistry registry)
    {
        if (registry.Notifier is { } notifier) prepared.Builder.OnControlFailure(notifier);
        if (registry.Sink is { } sink) prepared.Builder.WithRecordSink(sink);
        prepared.Builder.ResolvedDeclaration = prepared.ResolvedJson;
        return prepared.Builder;
    }

    private static BindingDefinition CreateDefinition(JsonObject binding)
    {
        var config = binding.ContainsKey("config") ? binding["config"]?.DeepClone() : new JsonObject();
        return new BindingDefinition(Str(binding["id"])!, Str(binding["kind"])!, config);
    }

    private static void ValidateConfig(int index, JsonObject binding, HostRegistry.KindRegistration registration)
    {
        if (registration.ValidateConfig is not { } validate) return;
        var definition = CreateDefinition(binding);
        try { validate(definition); }
        catch (Exception e)
        {
            throw RejectBinding(index, $"the {definition.Kind} validator rejected the binding: {e.GetType().Name}");
        }
    }

    private static DeclarationException RejectBinding(int index, string detail) =>
        new("declaration_error:binding_rejected", [new($"/bindings/{index}", detail)]);

    private static BindingOptions CreateBindingOptions(JsonObject binding, BindingDefinition definition, TimeSpan interceptorTimeout) => new()
    {
        Name = definition.Id,
        OnError = BindingOnError(binding),
        Timeout = binding.ContainsKey("timeout_ms") ? Timeout(binding, "timeout_ms", interceptorTimeout) : null,
    };

    private static void BindInterceptor(
        JsonObject binding, BindingDefinition definition, HashSet<InterceptionPoint> surfacePoints,
        TimeSpan interceptorTimeout, HookEmitterBuilder builder, IHookInterceptor interceptor)
    {
        var at = Set<InterceptionPoint>(binding["at"], InterceptionPointExtensions.TryParseWire) ?? surfacePoints;
        builder.Use(interceptor, CreateBindingOptions(binding, definition, interceptorTimeout), [.. Points.All.Where(at.Contains)]);
    }

    private static void BindTypedHook(
        int index, JsonObject binding, BindingDefinition definition, HashSet<InterceptionPoint> surfacePoints,
        TimeSpan interceptorTimeout, HookEmitterBuilder builder, object hook)
    {
        var implemented = HookEmitterBuilder.ImplementedPoints(hook);
        if (implemented.Count == 0)
            throw RejectBinding(index, $"the {definition.Kind} hook implements no per-point hook interface");
        var implementedSet = implemented.ToHashSet();
        var targetPoints = Set<InterceptionPoint>(binding["at"], InterceptionPointExtensions.TryParseWire) ?? surfacePoints;
        var boundPoints = Points.All.Where(targetPoints.Contains).ToArray();
        foreach (var requiredPoint in boundPoints)
        {
            if (!implementedSet.Contains(requiredPoint))
                throw RejectBinding(index, $"the {definition.Kind} hook does not implement {Points.Wire(requiredPoint)}");
        }
        builder.Use(HookEmitterBuilder.WrapTypedHook(hook), CreateBindingOptions(binding, definition, interceptorTimeout), boundPoints);
    }

    private static Prepared Prepare(string text, HostRegistry registry)
    {
        var doc = Parse(text);
        var f = new Findings();
        if (Str(doc["spec"]) != HookEmitter.SpecVersion) f.Bad("/spec", $"must be \"{HookEmitter.SpecVersion}\"");
        f.Refuse("spec_unsupported");

        foreach (var (pointer, message) in Schemas.Errors(doc, nameof(HostDeclaration))) f.Bad(pointer, message);
        CheckIntegerTokens(text, f);
        if (!JsonCanonicalizer.InIntegerDomain(text)) f.Bad("", "an integer lies outside ±(2^53−1) (see spec §7.7.6)");
        f.Refuse("invalid_field");

        var host = registry.Surface;
        var surface = doc["surface"] as JsonObject;
        var points = Set<InterceptionPoint>(surface?["interception_points"], InterceptionPointExtensions.TryParseWire) ?? host.InterceptionPoints.ToHashSet();
        var caps = Set<SurfaceCapability>(surface?["capabilities"], SurfaceCapabilityExtensions.TryParseWire) ?? host.Capabilities.ToHashSet();
        var exposureBound = surface is null ? host.ExposureBound : Str(surface["exposure_bound"]);
        var buffered = surface is null
            ? exposureBound is null && !caps.Contains(SurfaceCapability.IncrementalOutput)
            : surface["buffered_output"] is not JsonValue b || b.GetValue<bool>();
        var profiles = surface?["profiles"] as JsonObject;
        var cfg = doc["configuration"] as JsonObject;
        var composition = cfg?["composition"] as JsonObject;
        var profileRaw = Str(composition?["profile"]);
        var profile = WireEnum.Parse<CompositionProfile>(profileRaw, CompositionProfileExtensions.TryParseWire);
        var profileWire = (profile ?? CompositionProfile.SequentialFirstDeny).ToWire();
        var knob = Knob(profile ?? CompositionProfile.SequentialFirstDeny);
        // §4.5: an unknown profile is refused at step 6; step 5 still runs every check that does not depend on it.
        var profileKnown = profileRaw is null || profile is not null;
        CheckConsistency(doc, points, caps, buffered, profiles, composition, profileKnown ? profileWire : null, knob, f);
        f.Refuse("inconsistent");

        // §4.5: a value this version does not define, where the host cannot honour it.
        if (profile is null && profileRaw is not null)
            f.Bad("/configuration/composition/profile", "the composition profile is not defined by this version (see spec §4.5)");
        UnknownValues<InterceptionPoint>(surface?["interception_points"], InterceptionPointExtensions.TryParseWire, "/surface/interception_points", f);
        UnknownValues<SurfaceCapability>(surface?["capabilities"], SurfaceCapabilityExtensions.TryParseWire, "/surface/capabilities", f);
        // §7.7.6 step 6: a support-list value the host's code does not define cannot be honoured and has no fallback.
        foreach (var (key, support) in profiles ?? [])
            if (WireEnum.Parse<CompositionProfile>(key, CompositionProfileExtensions.TryParseWire) is not null && support is JsonObject lists)
                foreach (var listKnob in (string[])["on_approval", "on_disagreement", "on_transform_conflict"])
                    if (lists[listKnob] is JsonArray values)
                        for (var i = 0; i < values.Count; i++)
                            if (Str(values[i]) is { } raw && !IsDefinedKnobValue(listKnob, raw))
                                f.Bad($"/surface/profiles/{key.Replace("~", "~0").Replace("/", "~1")}/{listKnob}/{i}", "the value is not defined by this version (see spec §4.5)");
        // §4.5: on_approval has no fail-safe fallback; an omitted value is stop, an unknown one is refused.
        if (knob == "on_approval" && UnknownOnApproval(composition) is not null)
            f.Bad("/configuration/composition/on_approval", "the on_approval value is not defined by this version and has no fallback (see spec §4.5)");
        var postureRaw = Str(cfg?["posture"]?["tool_seam_host_error"]);
        if (postureRaw is not null && WireEnum.Parse<ToolSeamHostError>(postureRaw, ToolSeamHostErrorExtensions.TryParseWire) is null)
            f.Bad("/configuration/posture/tool_seam_host_error", "the posture value is not defined by this version (see spec §4.5)");
        var declared = (JsonArray)doc["bindings"]!;
        for (var i = 0; i < declared.Count; i++)
            UnknownValues<InterceptionPoint>(declared[i]!["at"], InterceptionPointExtensions.TryParseWire, $"/bindings/{i}/at", f);

        foreach (var point in points.Where(p => !host.InterceptionPoints.Contains(p)).Select(Points.Wire))
            f.Bad("/surface/interception_points", $"the host does not emit {point}");
        foreach (var cap in caps.Where(c => !host.Capabilities.Contains(c)).Select(c => c.ToWire()))
            f.Bad("/surface/capabilities", $"the host does not have capability {cap}");
        if (!buffered && !host.Capabilities.Contains(SurfaceCapability.Streaming))
            f.Bad("/surface/buffered_output", surface is null
                ? "the document omits surface; the host must support streaming to resolve unbuffered output"
                : "the host buffers caller-bound output and cannot declare false");
        if (surface is null && !buffered &&
            (exposureBound is null or { Length: 0 or > MaxExposureBoundCharacters * 2 } ||
            !UnicodeValidation.IsValidString(exposureBound) || exposureBound.EnumerateRunes().Count() > MaxExposureBoundCharacters))
            f.Bad("/surface/exposure_bound", $"the document omits surface; the host must supply an exposure bound of 1 to {MaxExposureBoundCharacters} valid Unicode characters (see spec §7.7.4)");
        var postureKnown = WireEnum.Parse<ToolSeamHostError>(postureRaw, ToolSeamHostErrorExtensions.TryParseWire);
        var posture = postureKnown ?? ToolSeamHostError.Continue;
        if ((postureRaw is null || postureKnown is not null) && posture != host.ToolSeamPosture)
            f.Bad("/configuration/posture/tool_seam_host_error", $"the host implements {host.ToolSeamPosture.ToWire()}");
        // §4.5: an absent or unknown on_error is deny.
        var defaultOnError = WireEnum.Parse<OnError>(Str(cfg?["failure"]?["on_error"]), OnErrorExtensions.TryParseWire) ?? OnError.Deny;
        if (registry.Notifier is null)
        {
            var declaredBindings = (JsonArray)doc["bindings"]!;
            var reportedDefault = false;
            for (var i = 0; i < declaredBindings.Count; i++)
            {
                var binding = (JsonObject)declaredBindings[i]!;
                var explicitOnError = BindingOnError(binding);
                if ((explicitOnError ?? defaultOnError) != OnError.Continue) continue;
                if (explicitOnError is not null)
                    f.Bad($"/bindings/{i}/on_error", "on_error: continue requires a control failure notifier (see spec §6.3.1)");
                else if (!reportedDefault)
                {
                    reportedDefault = true;
                    f.Bad("/configuration/failure/on_error", "on_error: continue requires a control failure notifier (see spec §6.3.1)");
                }
            }
        }
        f.Refuse("surface_unsupported");

        var builder = new HookEmitterBuilder()
            .WithMode(WireEnum.Parse<EnforcementMode>(Str(cfg?["mode"]), EnforcementModeExtensions.TryParseWire) ?? EnforcementMode.Enforce)
            .WithToolSeamPosture(posture)
            .WithDefaultOnError(defaultOnError);
        var knobValue = knob is null ? null : Str(composition?[knob]);
        builder.WithComposition(
            profile ?? CompositionProfile.SequentialFirstDeny,
            WireEnum.Parse<OnApproval>(knob == "on_approval" ? knobValue : null, OnApprovalExtensions.TryParseWire) ?? OnApproval.Stop,
            WireEnum.Parse<ConflictResolution>(knob == "on_transform_conflict" ? knobValue : null, ConflictResolutionExtensions.TryParseWire) ?? ConflictResolution.Deny,
            WireEnum.Parse<ConflictResolution>(knob == "on_disagreement" ? knobValue : null, ConflictResolutionExtensions.TryParseWire) ?? ConflictResolution.Deny);
        var interceptorTimeout = Timeout(cfg?["timeouts"] as JsonObject, "interceptor_ms", TimeSpan.FromMilliseconds(5000));
        builder.WithTimeouts(interceptorTimeout, Timeout(cfg?["timeouts"] as JsonObject, "approval_resolver_ms", interceptorTimeout));

        var provider = cfg is not null && cfg.ContainsKey("identity_provider") ? Str(cfg["identity_provider"]) : JsonCanonicalizer.ProviderName;
        if (provider is null) builder.WithIdentityProvider(null);
        else if (provider == JsonCanonicalizer.ProviderName) builder.WithIdentityProvider(IdentityProvider.JcsSha256);
        else if (registry.IdentityProviders.TryGetValue(provider, out var custom)) builder.WithIdentityProvider(custom);
        else f.Bad("/configuration/identity_provider", $"no identity provider named {provider} is registered");
        var approval = cfg?["approval"];
        if (Str(approval?["resolver"]) is { } resolver)
        {
            if (registry.Resolvers.TryGetValue(resolver, out var r)) builder.WithApprovalResolver(r);
            else f.Bad("/configuration/approval/resolver", $"no approval resolver named {resolver} is registered");
        }
        if (Str(approval?["redactor"]) is { } redactor)
        {
            if (registry.Redactors.TryGetValue(redactor, out var r)) builder.WithApprovalRedactor(r);
            else f.Bad("/configuration/approval/redactor", $"no approval redactor named {redactor} is registered");
        }
        f.Refuse("reference_unresolved");

        var bindings = ((JsonArray)doc["bindings"]!).Select(n => (JsonObject)n!).ToList();
        for (var i = 0; i < bindings.Count; i++)
            if (!registry.Kinds.ContainsKey(Str(bindings[i]["kind"])!))
                f.Bad($"/bindings/{i}/kind", $"no factory is registered for kind {Str(bindings[i]["kind"])}");
        f.Refuse("kind_unknown");

        var resolved = Resolved(doc, points, caps, buffered, exposureBound, builder, bindings, interceptorTimeout);
        return new(builder, points, bindings, interceptorTimeout, resolved);
    }

    private static JsonObject Parse(string text)
    {
        var length = System.Text.Encoding.UTF8.GetByteCount(text);
        if (length > MaxDocumentBytes)
            throw new DeclarationException("declaration_error:malformed", [new("", $"the document is {length} bytes; the bound is {MaxDocumentBytes}")]);
        JsonNode? node;
        try { node = JsonCanonicalizer.Parse(text, maxDepth: 32); }
        catch (Exception e) when (e is HookException or System.Text.Json.JsonException)
        {
            throw new DeclarationException("declaration_error:malformed", [new("", "not a valid I-JSON document")]);
        }
        return node as JsonObject
            ?? throw new DeclarationException("declaration_error:malformed", [new("", "the document root is not a JSON object")]);
    }

    private static void CheckConsistency(
        JsonObject doc, HashSet<InterceptionPoint> points, HashSet<SurfaceCapability> caps, bool buffered, JsonObject? profiles,
        JsonObject? composition, string? profile, string? knob, Findings f)
    {
        foreach (var point in Floor.Where(p => !points.Contains(p)))
            f.Bad("/surface/interception_points", $"the §3.2 floor requires {Points.Wire(point)}");
        var model = Pair(points, InterceptionPoint.PreModelCall, InterceptionPoint.PostModelCall, "model", f);
        var tool = Pair(points, InterceptionPoint.PreToolCall, InterceptionPoint.PostToolCall, "tool", f);
        if (caps.Contains(SurfaceCapability.ModelCalls) != model)
            BadCapabilities("model_calls is listed iff both model points are listed (see spec §3.2)");
        if (caps.Contains(SurfaceCapability.ToolCalls) != tool)
            BadCapabilities("tool_calls is listed iff both tool points are listed (see spec §3.2)");
        if (caps.Contains(SurfaceCapability.IncrementalOutput))
        {
            if (buffered) BadCapabilities("incremental_output requires buffered_output: false (see spec §12.1)");
            if (!model) BadCapabilities("incremental_output is mediated at post_model_call and requires model calls (see spec §7.7.4)");
        }
        // Knob and support-list checks depend on a recognized profile; the rest are profile-independent.
        if (profile is not null)
            foreach (var other in Knobs.Where(k => k != knob && composition?.ContainsKey(k) == true))
                f.Bad("/configuration/composition/" + other, $"{profile} does not consult {other}; the member is refused, not cleared");
        if (profile is not null && profiles is not null)
        {
            if (profiles[profile] is not JsonObject support)
                f.Bad("/configuration/composition/profile", $"{profile} is not in surface.profiles");
            else if (knob is not null && !(knob == "on_approval" && UnknownOnApproval(composition) is not null))
            {
                // §7.2: an omitted knob takes its default, and an omitted support list admits only that default.
                var fallback = knob == "on_approval" ? OnApproval.Stop.ToWire() : ConflictResolution.Deny.ToWire();
                // §4.5: an unknown on_approval is refused at step 6; other unknown knob values take the fail-safe default.
                var raw = Str(composition?[knob]);
                var known = knob == "on_approval"
                    ? WireEnum.Parse<OnApproval>(raw, OnApprovalExtensions.TryParseWire)?.ToWire()
                    : WireEnum.Parse<ConflictResolution>(raw, ConflictResolutionExtensions.TryParseWire)?.ToWire();
                var value = known ?? fallback;
                var allowed = support[knob] is JsonArray list ? list.Select(Str) : [fallback];
                if (!allowed.Contains(value, StringComparer.Ordinal))
                    f.Bad("/configuration/composition/" + knob, $"{value} is not in surface.profiles for {profile}");
            }
        }
        var ids = new HashSet<string>(StringComparer.Ordinal);
        var bindings = (JsonArray)doc["bindings"]!;
        for (var i = 0; i < bindings.Count; i++)
        {
            if (!ids.Add(Str(bindings[i]!["id"])!)) f.Bad($"/bindings/{i}/id", "binding ids are unique");
            foreach (var point in Set<InterceptionPoint>(bindings[i]!["at"], InterceptionPointExtensions.TryParseWire)?.Where(p => !points.Contains(p)) ?? [])
                f.Bad($"/bindings/{i}/at", $"{Points.Wire(point)} is not in surface.interception_points");
        }

        void BadCapabilities(string detail) =>
            f.Bad("/surface/capabilities", doc["surface"] is JsonObject surface && !surface.ContainsKey("capabilities")
                ? $"the document omits surface.capabilities and inherits the host's capabilities; {detail}"
                : detail);

        static bool Pair(HashSet<InterceptionPoint> points, InterceptionPoint pre, InterceptionPoint post, string noun, Findings f)
        {
            if (points.Contains(pre) != points.Contains(post))
                f.Bad("/surface/interception_points", $"the {noun} points are omitted together or not at all (see spec §3.2)");
            return points.Contains(pre) && points.Contains(post);
        }
    }

    /// <summary>A present <c>on_approval</c> value this version does not define (§4.5), or <see langword="null" />.</summary>
    private static string? UnknownOnApproval(JsonObject? composition) =>
        Str(composition?["on_approval"]) is { } raw && WireEnum.Parse<OnApproval>(raw, OnApprovalExtensions.TryParseWire) is null
            ? raw
            : null;

    /// <summary>Whether <paramref name="value"/> is a value this version defines for <paramref name="knob"/> (§7.2).</summary>
    private static bool IsDefinedKnobValue(string knob, string value) => knob == "on_approval"
        ? WireEnum.Parse<OnApproval>(value, OnApprovalExtensions.TryParseWire) is not null
        : WireEnum.Parse<ConflictResolution>(value, ConflictResolutionExtensions.TryParseWire) is not null;

    /// <summary>The knob a profile consults (§7.4–§7.5); <c>sequential/run_all</c> has none.</summary>
    private static string? Knob(CompositionProfile profile) => profile switch
    {
        CompositionProfile.SequentialFirstDeny => "on_approval",
        CompositionProfile.ParallelStrictest => "on_transform_conflict",
        CompositionProfile.ParallelUnanimous => "on_disagreement",
        _ => null,
    };

    /// <summary>Refuses non-integer JSON number tokens (fractions or exponents) on integer declaration members (§7.7.3).</summary>
    private static void CheckIntegerTokens(string text, Findings f)
    {
        using var document = JsonDocument.Parse(text, new JsonDocumentOptions { MaxDepth = 32 });
        var root = document.RootElement;
        if (root.TryGetProperty("configuration", out var cfg) && cfg.ValueKind == JsonValueKind.Object)
        {
            if (cfg.TryGetProperty("timeouts", out var timeouts) && timeouts.ValueKind == JsonValueKind.Object)
            {
                CheckIntegerProperty(timeouts, "interceptor_ms", "/configuration/timeouts/interceptor_ms", f);
                CheckIntegerProperty(timeouts, "approval_resolver_ms", "/configuration/timeouts/approval_resolver_ms", f);
            }
            if (cfg.TryGetProperty("records", out var records) && records.ValueKind == JsonValueKind.Object)
                CheckIntegerProperty(records, "max_buffered", "/configuration/records/max_buffered", f);
        }
        if (root.TryGetProperty("bindings", out var bindings) && bindings.ValueKind == JsonValueKind.Array)
        {
            var index = 0;
            foreach (var binding in bindings.EnumerateArray())
            {
                if (binding.ValueKind == JsonValueKind.Object)
                    CheckIntegerProperty(binding, "timeout_ms", $"/bindings/{index}/timeout_ms", f);
                index++;
            }
        }

        static void CheckIntegerProperty(JsonElement parent, string name, string pointer, Findings f)
        {
            if (parent.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.Number &&
                value.GetRawText().IndexOfAny(['.', 'e', 'E']) >= 0)
                f.Bad(pointer, "integer members must be written without a fraction or exponent (see spec §7.7.3)");
        }
    }

    /// <summary>A declared timeout: absent inherits <paramref name="fallback"/>, null is unbounded.</summary>
    private static TimeSpan Timeout(JsonObject? parent, string key, TimeSpan fallback) =>
        parent is null || !parent.ContainsKey(key) ? fallback
        : parent[key] is null ? System.Threading.Timeout.InfiniteTimeSpan
        : parent[key] is JsonValue ms && ms.TryGetValue(out long value)
            ? TimeSpan.FromMilliseconds(value)
            : throw new DeclarationException("declaration_error:invalid_field", [new("", $"{key} must be an integer without a fraction or exponent (see spec §7.7.3)")]);

    private static JsonObject Resolved(
        JsonObject doc, HashSet<InterceptionPoint> points, HashSet<SurfaceCapability> caps, bool buffered, string? exposureBound,
        HookEmitterBuilder b, List<JsonObject> bindings, TimeSpan interceptorTimeout)
    {
        static JsonNode? Ms(TimeSpan t) => t == System.Threading.Timeout.InfiniteTimeSpan ? null : (long)t.TotalMilliseconds;
        var composition = new JsonObject { ["profile"] = b.Profile.ToWire() };
        if (Knob(b.Profile) is { } knob)
            composition[knob] = knob == "on_approval" ? b.OnApproval.ToWire()
                : (knob == "on_transform_conflict" ? b.OnTransformConflict : b.OnDisagreement).ToWire();
        var cfg = doc["configuration"] as JsonObject;
        var resolvedSurface = new JsonObject
        {
            ["interception_points"] = new JsonArray(Points.All.Where(points.Contains).Select(p => (JsonNode)Points.Wire(p)).ToArray()),
            ["capabilities"] = new JsonArray(caps.Select(c => c.ToWire()).Order(StringComparer.Ordinal).Select(c => (JsonNode)c).ToArray()),
            ["buffered_output"] = buffered,
        };
        if (doc["surface"]?["profiles"] is JsonObject profiles)
        {
            var resolvedProfiles = new JsonObject();
            foreach (var (profileKey, supportNode) in profiles)
            {
                // §4.5: only the four defined profiles and the knob each consults survive; unknown members are dropped.
                if (WireEnum.Parse<CompositionProfile>(profileKey, CompositionProfileExtensions.TryParseWire) is not { } known)
                    continue;
                var resolvedSupport = new JsonObject();
                if (supportNode is JsonObject support && Knob(known) is { } supportKnob && support[supportKnob] is { } valuesNode)
                    resolvedSupport[supportKnob] = valuesNode is JsonArray arr
                        ? new JsonArray(arr.Select(Str).OfType<string>().Order(StringComparer.Ordinal).Select(s => (JsonNode)s).ToArray())
                        : valuesNode.DeepClone();
                resolvedProfiles[profileKey] = resolvedSupport;
            }
            resolvedSurface["profiles"] = resolvedProfiles;
        }
        if (!buffered && exposureBound is not null)
            resolvedSurface["exposure_bound"] = exposureBound;

        var resolved = new JsonObject { ["spec"] = HookEmitter.SpecVersion };
        if (Str(doc["id"]) is { } id) resolved["id"] = id;
        if (doc["host"] is JsonObject host)
        {
            var resolvedHost = new JsonObject();
            foreach (var (key, value) in host)
                if (key is "name" or "version") resolvedHost[key] = value?.DeepClone();
            resolved["host"] = resolvedHost;
        }
        resolved["configuration"] = new JsonObject
        {
            ["mode"] = b.Mode.ToWire(),
            ["composition"] = composition,
            ["identity_provider"] = b.Identity?.Name,
            ["approval"] = new JsonObject
            {
                ["resolver"] = Str(cfg?["approval"]?["resolver"]),
                ["redactor"] = Str(cfg?["approval"]?["redactor"]),
            },
            ["posture"] = new JsonObject { ["tool_seam_host_error"] = b.ToolSeamPosture.ToWire() },
            ["failure"] = new JsonObject { ["on_error"] = b.DefaultOnError.ToWire() },
            ["timeouts"] = new JsonObject
            {
                ["interceptor_ms"] = Ms(b.InterceptorTimeout),
                ["approval_resolver_ms"] = Ms(b.ResolverTimeout ?? b.InterceptorTimeout),
            },
            ["records"] = new JsonObject
            {
                ["max_buffered"] = cfg?["records"]?["max_buffered"]?.DeepClone(),
            },
        };
        resolved["surface"] = resolvedSurface;
        resolved["bindings"] = new JsonArray(bindings.Select(binding =>
        {
            var at = Set<InterceptionPoint>(binding["at"], InterceptionPointExtensions.TryParseWire) ?? points;
            var timeout = binding.ContainsKey("timeout_ms") ? Timeout(binding, "timeout_ms", interceptorTimeout) : interceptorTimeout;
            var onError = BindingOnError(binding) ?? b.DefaultOnError;
            return (JsonNode)new JsonObject
            {
                ["id"] = Str(binding["id"]),
                ["kind"] = Str(binding["kind"]),
                ["config"] = binding.ContainsKey("config") ? binding["config"]?.DeepClone() : new JsonObject(),
                ["at"] = new JsonArray(Points.All.Where(at.Contains).Select(p => (JsonNode)Points.Wire(p)).ToArray()),
                ["timeout_ms"] = Ms(timeout),
                ["on_error"] = onError.ToWire(),
            };
        }).ToArray());
        resolved["extensions"] = doc["extensions"]?.DeepClone() ?? new JsonObject();
        return resolved;
    }

    /// <summary>A binding's on_error: null when absent, deny when the value is unknown (§4.5).</summary>
    private static OnError? BindingOnError(JsonObject binding) =>
        Str(binding["on_error"]) is not { } raw ? null
        : WireEnum.Parse<OnError>(raw, OnErrorExtensions.TryParseWire) ?? OnError.Deny;

    /// <summary>Flags array entries this version does not define (§4.5, refused at step 7).</summary>
    private static void UnknownValues<T>(JsonNode? node, WireParser<T> parse, string pointer, Findings f) where T : struct, Enum
    {
        if (node is not JsonArray array) return;
        for (var i = 0; i < array.Count; i++)
            if (Str(array[i]) is { } raw && WireEnum.Parse(raw, parse) is null)
                f.Bad($"{pointer}/{i}", "the value is not defined by this version (see spec §4.5)");
    }

    private static string? Str(JsonNode? node) => node is JsonValue v && v.TryGetValue(out string? s) ? s : null;

    private static HashSet<T>? Set<T>(JsonNode? node, WireParser<T> parse) where T : struct, Enum =>
        node is JsonArray array ? array.Select(n => WireEnum.Parse(Str(n), parse)).OfType<T>().ToHashSet() : null;
}
