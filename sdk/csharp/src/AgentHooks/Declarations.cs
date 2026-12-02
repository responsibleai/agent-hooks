// Copyright (c) Microsoft. All rights reserved.

using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Draft = AgentHooks.Contracts.Draft;
using static AgentHooks.Contracts.Draft.CapabilityExtensions;
using static AgentHooks.Contracts.Draft.CompositionProfileExtensions;
using static AgentHooks.Contracts.Draft.ConflictResolutionExtensions;
using static AgentHooks.Contracts.Draft.ModeExtensions;
using static AgentHooks.Contracts.Draft.OnApprovalExtensions;
using static AgentHooks.Contracts.Draft.OnErrorExtensions;
using static AgentHooks.Contracts.Draft.ToolSeamHostErrorExtensions;

namespace AgentHooks;

/// <summary>Describes what the host runtime can honor (§13.1); a declaration's surface must be a subset of it.</summary>
/// <param name="Capabilities">The set of specification capabilities implemented by the host.</param>
/// <param name="ToolSeamPosture">The tool-seam host-error posture implemented by the host.</param>
public sealed record HostSurface(IReadOnlySet<Draft.Capability> Capabilities, Draft.ToolSeamHostError ToolSeamPosture = Draft.ToolSeamHostError.Continue)
{
    /// <summary>
    /// Gets the default surface: model and tool calls with 64-bit and big-integer JSON, buffered output
    /// (inferred from the absence of <see cref="Draft.Capability.Streaming" />), and
    /// <see cref="Draft.ToolSeamHostError.Continue" />.
    /// </summary>
    public static HostSurface Default { get; } = new(new HashSet<Draft.Capability>
    {
        Draft.Capability.HostDeclaration, Draft.Capability.ModelCalls, Draft.Capability.ToolCalls, Draft.Capability.ParallelToolCalls,
        Draft.Capability.MultiTurn, Draft.Capability.Int64Json, Draft.Capability.BigintJson,
    });

    /// <summary>Gets the §3.2 floor interception points plus the model and tool point pairs implied by <see cref="Capabilities" />.</summary>
    public IReadOnlySet<Draft.InterceptionPoint> InterceptionPoints => Points.All
        .Where(p => p switch
        {
            Draft.InterceptionPoint.PreModelCall or Draft.InterceptionPoint.PostModelCall => Capabilities.Contains(Draft.Capability.ModelCalls),
            Draft.InterceptionPoint.PreToolCall or Draft.InterceptionPoint.PostToolCall => Capabilities.Contains(Draft.Capability.ToolCalls),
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
    internal Action<Draft.InterceptionRecord>? Sink;

    /// <summary>Gets the surface the host runtime can honor.</summary>
    public HostSurface Surface { get; } = surface ?? HostSurface.Default;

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
        Action<BindingDefinition>? validateConfig = null)
    {
        ArgumentNullException.ThrowIfNull(kind);
        ArgumentNullException.ThrowIfNull(factory);
        Kinds[kind] = new(factory, null, null, null, validateConfig);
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
    /// Registers a factory that instantiates typed hook objects (implementing one or more generated per-point hook
    /// interfaces such as <see cref="Draft.IPreToolCallHook" />) for bindings of <paramref name="kind" />.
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
    /// Registers an asynchronous factory that instantiates typed hook objects (implementing one or more generated
    /// per-point hook interfaces such as <see cref="Draft.IPreToolCallHook" />) for bindings of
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
    public HostRegistry AddApprovalResolver(string name, Draft.IApprovalResolver resolver)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(resolver);
        return Add(Resolvers, name, new HookEmitterBuilder.TypedResolver(resolver.OnResolveAsync));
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
    /// <param name="resolver">The asynchronous delegate resolving a typed <see cref="Draft.ApprovalRequest" /> to a <see cref="Draft.ApprovalResolution" />.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="name" /> or <paramref name="resolver" /> is <see langword="null" />.</exception>
    public HostRegistry AddApprovalResolver(
        string name,
        Func<Draft.ApprovalRequest, CancellationToken, Task<Draft.ApprovalResolution>> resolver)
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
    /// <exception cref="ArgumentNullException"><paramref name="notifier" /> is <see langword="null" />.</exception>
    public HostRegistry OnControlFailure(Action<ControlFailureNotice> notifier)
    {
        ArgumentNullException.ThrowIfNull(notifier);
        Notifier = notifier;
        return this;
    }

    /// <summary>Sets the sink that receives every emitted <see cref="Draft.InterceptionRecord" />.</summary>
    /// <param name="sink">Callback invoked once per emission.</param>
    /// <returns>This registry instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="sink" /> is <see langword="null" />.</exception>
    public HostRegistry WithRecordSink(Action<Draft.InterceptionRecord> sink)
    {
        ArgumentNullException.ThrowIfNull(sink);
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

    /// <summary>
    /// Gets the parsed <see cref="Draft.DeclarationErrorCode" /> for <see cref="Code" />, or <see langword="null" />
    /// when <see cref="Code" /> is not a recognized wire error code.
    /// </summary>
    public Draft.DeclarationErrorCode? ErrorCode { get; } =
        Draft.DeclarationErrorCodeExtensions.TryParseWire(code, out var parsed) ? parsed : null;

    /// <summary>Gets the payload-free findings explaining why the declaration was refused.</summary>
    public IReadOnlyList<DeclarationFinding> Findings { get; } = findings;
}

public sealed partial class HookEmitter
{
    /// <summary>
    /// Validates and resolves a draft host declaration JSON document (§7.7.6) without instantiating interceptors.
    /// </summary>
    /// <param name="json">The declaration JSON text (at most 1 MiB, valid I-JSON with nesting depth at most 32).</param>
    /// <param name="registry">The registry supplying the host surface, named components, and optional config validators.</param>
    /// <returns>The resolved <see cref="Draft.HostDeclaration" /> with every specification default filled.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="json" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">The declaration is refused by one of the §7.7.6 validation stages or a registered config validator.</exception>
    public static Draft.HostDeclaration ValidateDeclaration(string json, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(json);
        ArgumentNullException.ThrowIfNull(registry);
        return Declarations.Validate(json, registry);
    }

    /// <summary>
    /// Validates and resolves a draft host declaration file on disk (§7.7.6) without instantiating interceptors.
    /// </summary>
    /// <param name="path">Path to a regular UTF-8 declaration file without a byte order mark and at most 1 MiB in size.</param>
    /// <param name="registry">The registry supplying the host surface, named components, and optional config validators.</param>
    /// <returns>The resolved <see cref="Draft.HostDeclaration" /> with every specification default filled.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="path" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// The file cannot be read, exceeds 1 MiB, starts with a UTF-8 BOM, or is invalid UTF-8
    /// (<c>declaration_error:unreadable</c>), or the document fails a subsequent §7.7.6 validation stage or config validator.
    /// </exception>
    public static Draft.HostDeclaration ValidateDeclarationFile(string path, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(path);
        ArgumentNullException.ThrowIfNull(registry);
        return ValidateDeclaration(Declarations.ReadDocument(path), registry);
    }

    /// <summary>
    /// Validates and resolves a typed draft <see cref="Draft.HostDeclaration" /> (§7.7.6) without instantiating interceptors.
    /// </summary>
    /// <param name="declaration">The typed host declaration contract instance.</param>
    /// <param name="registry">The registry supplying the host surface, named components, and optional config validators.</param>
    /// <returns>The resolved <see cref="Draft.HostDeclaration" /> with every specification default filled.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="declaration" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// <paramref name="declaration" /> cannot be serialized to valid I-JSON (<c>declaration_error:malformed</c>) or
    /// fails a subsequent §7.7.6 validation stage or config validator.
    /// </exception>
    public static Draft.HostDeclaration ValidateDeclaration(Draft.HostDeclaration declaration, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(declaration);
        ArgumentNullException.ThrowIfNull(registry);
        return ValidateDeclaration(Declarations.SerializeDeclaration(declaration), registry);
    }

    /// <summary>Builds a <see cref="HookEmitter" /> from a draft host declaration JSON document (§7.7).</summary>
    /// <param name="json">The declaration JSON text (at most 1 MiB, valid I-JSON with nesting depth at most 32).</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <returns>An immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="json" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">The declaration is refused by one of the §7.7.6 validation stages.</exception>
    /// <exception cref="InvalidOperationException">A referenced binding kind is registered with an asynchronous factory; call <see cref="FromDeclarationAsync(string, HostRegistry, CancellationToken)" /> instead.</exception>
    /// <remarks>
    /// Validation runs strictly in §7.7.6 stage order, refusing at the first failing stage:
    /// <c>declaration_error:malformed</c>, <c>spec_unsupported</c>, <c>unknown_field</c>, <c>invalid_field</c>,
    /// <c>inconsistent</c>, <c>surface_unsupported</c>, <c>reference_unresolved</c>, <c>kind_unknown</c>, and
    /// <c>binding_rejected</c>.
    /// </remarks>
    public static HookEmitter FromDeclaration(string json, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(json);
        ArgumentNullException.ThrowIfNull(registry);
        return Declarations.Load(json, registry).Build();
    }

    /// <summary>Builds a <see cref="HookEmitter" /> from a draft host declaration file on disk (§7.7).</summary>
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

    /// <summary>Builds a <see cref="HookEmitter" /> from a typed draft <see cref="Draft.HostDeclaration" /> (§7.7).</summary>
    /// <param name="declaration">The typed host declaration contract instance.</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <returns>An immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="declaration" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// <paramref name="declaration" /> cannot be serialized to valid I-JSON (<c>declaration_error:malformed</c>) or
    /// fails a subsequent §7.7.6 validation stage.
    /// </exception>
    /// <exception cref="InvalidOperationException">A referenced binding kind is registered with an asynchronous factory; call <see cref="FromDeclarationAsync(Draft.HostDeclaration, HostRegistry, CancellationToken)" /> instead.</exception>
    public static HookEmitter FromDeclaration(Draft.HostDeclaration declaration, HostRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(declaration);
        ArgumentNullException.ThrowIfNull(registry);
        return FromDeclaration(Declarations.SerializeDeclaration(declaration), registry);
    }

    /// <summary>
    /// Asynchronously builds a <see cref="HookEmitter" /> from a draft host declaration JSON document (§7.7),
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
        return (await Declarations.LoadAsync(json, registry, cancellationToken).ConfigureAwait(false)).Build();
    }

    /// <summary>
    /// Asynchronously builds a <see cref="HookEmitter" /> from a draft host declaration file on disk (§7.7),
    /// supporting both synchronous and asynchronous kind factories.
    /// </summary>
    /// <param name="path">Path to a regular UTF-8 declaration file without a byte order mark and at most 1 MiB in size.</param>
    /// <param name="registry">The registry supplying the host surface and named components referenced by the declaration.</param>
    /// <param name="cancellationToken">A token that cancels asynchronous file reading and kind factory invocations.</param>
    /// <returns>A task resolving to an immutable, thread-safe <see cref="HookEmitter" /> configured according to the declaration.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="path" /> or <paramref name="registry" /> is <see langword="null" />.</exception>
    /// <exception cref="DeclarationException">
    /// The file cannot be read, exceeds 1 MiB, starts with a UTF-8 BOM, or is invalid UTF-8
    /// (<c>declaration_error:unreadable</c>), or the document fails a subsequent §7.7.6 validation stage.
    /// </exception>
    public static async Task<HookEmitter> FromDeclarationFileAsync(
        string path, HostRegistry registry, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(path);
        ArgumentNullException.ThrowIfNull(registry);
        var json = await Declarations.ReadDocumentAsync(path, cancellationToken).ConfigureAwait(false);
        return await FromDeclarationAsync(json, registry, cancellationToken).ConfigureAwait(false);
    }

    /// <summary>
    /// Asynchronously builds a <see cref="HookEmitter" /> from a typed draft <see cref="Draft.HostDeclaration" /> (§7.7),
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
        Draft.HostDeclaration declaration, HostRegistry registry, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(declaration);
        ArgumentNullException.ThrowIfNull(registry);
        return FromDeclarationAsync(Declarations.SerializeDeclaration(declaration), registry, cancellationToken);
    }

    /// <summary>
    /// Returns a defensive copy of the resolved typed declaration (every default filled), or <see langword="null" />
    /// when built programmatically.
    /// </summary>
    /// <returns>
    /// A freshly deserialized <see cref="Draft.HostDeclaration" /> representing the resolved declaration, or
    /// <see langword="null" /> if this emitter was built programmatically.
    /// </returns>
    public Draft.HostDeclaration? GetDeclaration() =>
        _resolvedDeclarationJson is null
            ? null
            : JsonSerializer.Deserialize<Draft.HostDeclaration>(_resolvedDeclarationJson, ContractSerializer.Options);

    /// <summary>The resolved wire JSON declaration (every default filled), for exact JCS equivalence checks.</summary>
    internal JsonObject? ResolvedDeclaration { get; private init; }
}

/// <summary>The staged §7.7.6 declaration loader: each stage refuses with one error class before the next runs.</summary>
internal static class Declarations
{
    internal const int MaxDocumentBytes = 1 << 20;
    private static readonly Draft.InterceptionPoint[] Floor =
        [Draft.InterceptionPoint.AgentStartup, Draft.InterceptionPoint.Input, Draft.InterceptionPoint.Output, Draft.InterceptionPoint.AgentShutdown];
    private static readonly string[] Knobs = ["on_approval", "on_transform_conflict", "on_disagreement"];
    private static readonly JsonObject Schema = Schemas.Document(nameof(Draft.HostDeclaration));
    private static readonly UTF8Encoding StrictUtf8 = new(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);

    private sealed record Prepared(
        HookEmitterBuilder Builder,
        HashSet<Draft.InterceptionPoint> Points,
        List<JsonObject> Bindings,
        TimeSpan InterceptorTimeout,
        JsonObject ResolvedJson);

    internal static string SerializeDeclaration(Draft.HostDeclaration declaration)
    {
        try { return ContractSerializer.Serialize(declaration).ToJsonString(); }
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
        return DecodeDocument(bytes);
    }

    /// <summary>Asynchronously reads a declaration file as BOM-less UTF-8 of at most <see cref="MaxDocumentBytes"/> bytes (§7.7.6).</summary>
    internal static async Task<string> ReadDocumentAsync(string path, CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();
        byte[] bytes;
        try
        {
            if (!new FileInfo(path).Exists)
                throw Unreadable("the declaration is not a regular file");
            var stream = new FileStream(
                path, FileMode.Open, FileAccess.Read, FileShare.Read, bufferSize: 4096,
                FileOptions.Asynchronous | FileOptions.SequentialScan);
            await using (stream.ConfigureAwait(false))
            {
                bytes = new byte[MaxDocumentBytes + 1];
                var read = 0;
                while (read < bytes.Length)
                {
                    var n = await stream.ReadAsync(bytes.AsMemory(read, bytes.Length - read), cancellationToken).ConfigureAwait(false);
                    if (n == 0) break;
                    read += n;
                }
                if (read > MaxDocumentBytes)
                    throw Unreadable($"the declaration exceeds {MaxDocumentBytes} bytes");
                Array.Resize(ref bytes, read);
            }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.Security.SecurityException or ArgumentException or NotSupportedException)
        {
            throw Unreadable($"the declaration cannot be read: {e.GetType().Name}");
        }
        return DecodeDocument(bytes);
    }

    private static string DecodeDocument(byte[] bytes)
    {
        if (bytes.AsSpan().StartsWith((ReadOnlySpan<byte>)[0xEF, 0xBB, 0xBF]))
            throw Unreadable("the declaration starts with a byte order mark");
        try { return StrictUtf8.GetString(bytes); }
        catch (DecoderFallbackException) { throw Unreadable("the declaration is not valid UTF-8"); }
    }

    private static DeclarationException Unreadable(string detail) => new("declaration_error:unreadable", [new("", detail)]);

    private sealed class Findings : List<DeclarationFinding>
    {
        public void Bad(string pointer, string detail) => Add(new(pointer, detail));

        public void Refuse(string errorClass)
        {
            if (Count > 0) throw new DeclarationException("declaration_error:" + errorClass, [.. this]);
        }
    }

    internal static Draft.HostDeclaration Validate(string text, HostRegistry registry)
    {
        var prepared = Prepare(text, registry);
        for (var i = 0; i < prepared.Bindings.Count; i++)
        {
            var binding = prepared.Bindings[i];
            var registration = registry.Kinds[Str(binding["kind"])!];
            ValidateConfig(i, binding, registration);
        }
        return ContractSerializer.Deserialize<Draft.HostDeclaration>(prepared.ResolvedJson);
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
                try { interceptor = await asyncInterceptor(definition, cancellationToken).ConfigureAwait(false); }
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
                try { hook = await registration.AsyncHookFactory!(definition, cancellationToken).ConfigureAwait(false); }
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
        OnError = WireEnum.Parse<Draft.OnError>(Str(binding["on_error"]), Draft.OnErrorExtensions.TryParseWire),
        Timeout = binding.ContainsKey("timeout_ms") ? Timeout(binding, "timeout_ms", interceptorTimeout) : null,
    };

    private static void BindInterceptor(
        JsonObject binding, BindingDefinition definition, HashSet<Draft.InterceptionPoint> surfacePoints,
        TimeSpan interceptorTimeout, HookEmitterBuilder builder, IHookInterceptor interceptor)
    {
        var at = Set<Draft.InterceptionPoint>(binding["at"], Draft.InterceptionPointExtensions.TryParseWire) ?? surfacePoints;
        builder.Use(interceptor, CreateBindingOptions(binding, definition, interceptorTimeout), [.. Points.All.Where(at.Contains)]);
    }

    private static void BindTypedHook(
        int index, JsonObject binding, BindingDefinition definition, HashSet<Draft.InterceptionPoint> surfacePoints,
        TimeSpan interceptorTimeout, HookEmitterBuilder builder, object hook)
    {
        var implemented = HookEmitterBuilder.ImplementedPoints(hook);
        if (implemented.Count == 0)
            throw RejectBinding(index, $"the {definition.Kind} hook implements no per-point hook interface");
        var implementedSet = implemented.ToHashSet();
        var targetPoints = Set<Draft.InterceptionPoint>(binding["at"], Draft.InterceptionPointExtensions.TryParseWire) ?? surfacePoints;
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

        Unknown(doc, Schema, "", f);
        f.Refuse("unknown_field");

        foreach (var (pointer, message) in Schemas.Errors(doc, nameof(Draft.HostDeclaration))) f.Bad(pointer, message);
        CheckIntegerTokens(text, f);
        if (!Jcs.InIntegerDomain(text)) f.Bad("", "an integer lies outside ±(2^53−1) (see spec §7.7.6)");
        f.Refuse("invalid_field");

        var host = registry.Surface;
        var surface = doc["surface"] as JsonObject;
        var points = Set<Draft.InterceptionPoint>(surface?["interception_points"], Draft.InterceptionPointExtensions.TryParseWire) ?? host.InterceptionPoints.ToHashSet();
        var caps = Set<Draft.Capability>(surface?["capabilities"], Draft.CapabilityExtensions.TryParseWire) ?? host.Capabilities.ToHashSet();
        var buffered = surface?["buffered_output"] is not JsonValue b || b.GetValue<bool>();
        var profiles = surface?["profiles"] as JsonObject;
        var cfg = doc["configuration"] as JsonObject;
        var composition = cfg?["composition"] as JsonObject;
        var profile = WireEnum.Parse<Draft.CompositionProfile>(Str(composition?["profile"]), Draft.CompositionProfileExtensions.TryParseWire) ?? Draft.CompositionProfile.SequentialFirstDeny;
        var profileWire = profile.ToWire();
        var knob = Knob(profile);
        CheckConsistency(doc, points, caps, buffered, profiles, composition, profileWire, knob, f);
        f.Refuse("inconsistent");

        foreach (var point in points.Where(p => !host.InterceptionPoints.Contains(p)).Select(Points.Wire))
            f.Bad("/surface/interception_points", $"the host does not emit {point}");
        foreach (var cap in caps.Where(c => !host.Capabilities.Contains(c)).Select(c => c.ToWire()))
            f.Bad("/surface/capabilities", $"the host does not have capability {cap}");
        if (!buffered && !host.Capabilities.Contains(Draft.Capability.Streaming))
            f.Bad("/surface/buffered_output", "the host buffers caller-bound output and cannot declare false");
        var posture = WireEnum.Parse<Draft.ToolSeamHostError>(Str(cfg?["posture"]?["tool_seam_host_error"]), Draft.ToolSeamHostErrorExtensions.TryParseWire) ?? Draft.ToolSeamHostError.Continue;
        if (posture != host.ToolSeamPosture)
            f.Bad("/configuration/posture/tool_seam_host_error", $"the host implements {host.ToolSeamPosture.ToWire()}");
        var defaultOnError = WireEnum.Parse<Draft.OnError>(Str(cfg?["failure"]?["on_error"]), Draft.OnErrorExtensions.TryParseWire) ?? Draft.OnError.Deny;
        if (registry.Notifier is null)
        {
            var declaredBindings = (JsonArray)doc["bindings"]!;
            var reportedDefault = false;
            for (var i = 0; i < declaredBindings.Count; i++)
            {
                var binding = (JsonObject)declaredBindings[i]!;
                var explicitOnError = WireEnum.Parse<Draft.OnError>(Str(binding["on_error"]), Draft.OnErrorExtensions.TryParseWire);
                if ((explicitOnError ?? defaultOnError) != Draft.OnError.Continue) continue;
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
            .WithMode(WireEnum.Parse<Draft.Mode>(Str(cfg?["mode"]), Draft.ModeExtensions.TryParseWire) ?? Draft.Mode.Enforce)
            .WithToolSeamPosture(posture)
            .WithDefaultOnError(defaultOnError);
        var knobValue = knob is null ? null : Str(composition?[knob]);
        builder.WithComposition(
            profile,
            WireEnum.Parse<Draft.OnApproval>(knob == "on_approval" ? knobValue : null, Draft.OnApprovalExtensions.TryParseWire) ?? Draft.OnApproval.Stop,
            WireEnum.Parse<Draft.ConflictResolution>(knob == "on_transform_conflict" ? knobValue : null, Draft.ConflictResolutionExtensions.TryParseWire) ?? Draft.ConflictResolution.Deny,
            WireEnum.Parse<Draft.ConflictResolution>(knob == "on_disagreement" ? knobValue : null, Draft.ConflictResolutionExtensions.TryParseWire) ?? Draft.ConflictResolution.Deny);
        var interceptorTimeout = Timeout(cfg?["timeouts"] as JsonObject, "interceptor_ms", TimeSpan.FromMilliseconds(5000));
        builder.WithTimeouts(interceptorTimeout, Timeout(cfg?["timeouts"] as JsonObject, "approval_resolver_ms", interceptorTimeout));

        var provider = cfg is not null && cfg.ContainsKey("identity_provider") ? Str(cfg["identity_provider"]) : Jcs.ProviderName;
        if (provider is null) builder.WithIdentityProvider(null);
        else if (provider == Jcs.ProviderName) builder.WithIdentityProvider(IdentityProvider.JcsSha256);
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

        var resolved = Resolved(doc, points, caps, buffered, builder, bindings, interceptorTimeout);
        return new(builder, points, bindings, interceptorTimeout, resolved);
    }

    private static JsonObject Parse(string text)
    {
        var length = System.Text.Encoding.UTF8.GetByteCount(text);
        if (length > MaxDocumentBytes)
            throw new DeclarationException("declaration_error:malformed", [new("", $"the document is {length} bytes; the bound is {MaxDocumentBytes}")]);
        JsonNode? node;
        try { node = Jcs.Parse(text, maxDepth: 32); }
        catch (Exception e) when (e is HookException or System.Text.Json.JsonException)
        {
            throw new DeclarationException("declaration_error:malformed", [new("", "not a valid I-JSON document")]);
        }
        return node as JsonObject
            ?? throw new DeclarationException("declaration_error:malformed", [new("", "the document root is not a JSON object")]);
    }

    /// <summary>Flags members a closed schema object does not declare; open objects (config, extensions) are not walked.</summary>
    private static void Unknown(JsonNode? node, JsonObject schema, string pointer, Findings f)
    {
        var branches = Branches(schema).ToList();
        if (node is JsonArray array)
        {
            if (branches.Select(s => s["items"]).OfType<JsonObject>().FirstOrDefault() is { } items)
                for (var i = 0; i < array.Count; i++) Unknown(array[i], items, $"{pointer}/{i}", f);
            return;
        }
        if (node is not JsonObject obj) return;
        var properties = branches.Select(s => s["properties"]).OfType<JsonObject>().SelectMany(p => p).ToList();
        var closed = branches.Count > 0 && branches.All(s =>
            s["unevaluatedProperties"] is JsonObject { Count: 1 } u && u.ContainsKey("not") ||
            s["additionalProperties"] is JsonValue a && a.GetValueKind() == System.Text.Json.JsonValueKind.False);
        foreach (var (key, value) in obj)
        {
            var member = $"{pointer}/{key.Replace("~", "~0").Replace("/", "~1")}";
            var declared = properties.FirstOrDefault(p => p.Key == key).Value as JsonObject;
            if (declared is not null) Unknown(value, declared, member, f);
            else if (closed) f.Bad(member, "unknown member");
        }

        static IEnumerable<JsonObject> Branches(JsonObject schema)
        {
            if (schema["$ref"] is JsonValue r && r.GetValue<string>() is var reference && reference.StartsWith("#/$defs/", StringComparison.Ordinal))
                schema = (JsonObject)Schema["$defs"]![reference["#/$defs/".Length..]]!;
            if (schema["anyOf"] is JsonArray any)
                return any.OfType<JsonObject>().SelectMany(Branches);
            return schema.ContainsKey("properties") || schema.ContainsKey("items") ? [schema] : [];
        }
    }

    private static void CheckConsistency(
        JsonObject doc, HashSet<Draft.InterceptionPoint> points, HashSet<Draft.Capability> caps, bool buffered, JsonObject? profiles,
        JsonObject? composition, string profile, string? knob, Findings f)
    {
        foreach (var point in Floor.Where(p => !points.Contains(p)))
            f.Bad("/surface/interception_points", $"the §3.2 floor requires {Points.Wire(point)}");
        var model = Pair(points, Draft.InterceptionPoint.PreModelCall, Draft.InterceptionPoint.PostModelCall, "model", f);
        var tool = Pair(points, Draft.InterceptionPoint.PreToolCall, Draft.InterceptionPoint.PostToolCall, "tool", f);
        if (caps.Contains(Draft.Capability.ModelCalls) != model)
            f.Bad("/surface/capabilities", "model_calls is listed iff both model points are listed (see spec §3.2)");
        if (caps.Contains(Draft.Capability.ToolCalls) != tool)
            f.Bad("/surface/capabilities", "tool_calls is listed iff both tool points are listed (see spec §3.2)");
        if (caps.Contains(Draft.Capability.IncrementalOutput))
        {
            if (buffered) f.Bad("/surface/capabilities", "incremental_output requires buffered_output: false (see spec §12.1)");
            if (!model) f.Bad("/surface/capabilities", "incremental_output is mediated at post_model_call and requires model calls (see spec §7.7.4)");
        }
        foreach (var other in Knobs.Where(k => k != knob && composition?.ContainsKey(k) == true))
            f.Bad("/configuration/composition/" + other, $"{profile} does not consult {other}; the member is refused, not cleared");
        if (profiles is not null)
        {
            if (profiles[profile] is not JsonObject support)
                f.Bad("/configuration/composition/profile", $"{profile} is not in surface.profiles");
            else if (knob is not null)
            {
                // §7.2: an omitted knob takes its default, and an omitted support list admits only that default.
                var fallback = knob == "on_approval" ? Draft.OnApproval.Stop.ToWire() : Draft.ConflictResolution.Deny.ToWire();
                var value = Str(composition?[knob]) ?? fallback;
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
            foreach (var point in Set<Draft.InterceptionPoint>(bindings[i]!["at"], Draft.InterceptionPointExtensions.TryParseWire)?.Where(p => !points.Contains(p)) ?? [])
                f.Bad($"/bindings/{i}/at", $"{Points.Wire(point)} is not in surface.interception_points");
        }

        static bool Pair(HashSet<Draft.InterceptionPoint> points, Draft.InterceptionPoint pre, Draft.InterceptionPoint post, string noun, Findings f)
        {
            if (points.Contains(pre) != points.Contains(post))
                f.Bad("/surface/interception_points", $"the {noun} points are omitted together or not at all (see spec §3.2)");
            return points.Contains(pre) && points.Contains(post);
        }
    }

    /// <summary>The knob a profile consults (§7.4–§7.5); <c>sequential/run_all</c> has none.</summary>
    private static string? Knob(Draft.CompositionProfile profile) => profile switch
    {
        Draft.CompositionProfile.SequentialFirstDeny => "on_approval",
        Draft.CompositionProfile.ParallelStrictest => "on_transform_conflict",
        Draft.CompositionProfile.ParallelUnanimous => "on_disagreement",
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
        JsonObject doc, HashSet<Draft.InterceptionPoint> points, HashSet<Draft.Capability> caps, bool buffered,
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
                var resolvedSupport = new JsonObject();
                if (supportNode is JsonObject support)
                    foreach (var (knobKey, valuesNode) in support)
                        resolvedSupport[knobKey] = valuesNode is JsonArray arr
                            ? new JsonArray(arr.Select(Str).OfType<string>().Order(StringComparer.Ordinal).Select(s => (JsonNode)s).ToArray())
                            : valuesNode?.DeepClone();
                resolvedProfiles[profileKey] = resolvedSupport;
            }
            resolvedSurface["profiles"] = resolvedProfiles;
        }
        if (!buffered && Str(doc["surface"]?["exposure_bound"]) is { } exposureBound)
            resolvedSurface["exposure_bound"] = exposureBound;

        var resolved = new JsonObject { ["spec"] = HookEmitter.SpecVersion };
        if (Str(doc["id"]) is { } id) resolved["id"] = id;
        if (doc["host"] is JsonObject host) resolved["host"] = host.DeepClone();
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
            var at = Set<Draft.InterceptionPoint>(binding["at"], Draft.InterceptionPointExtensions.TryParseWire) ?? points;
            var timeout = binding.ContainsKey("timeout_ms") ? Timeout(binding, "timeout_ms", interceptorTimeout) : interceptorTimeout;
            var onError = WireEnum.Parse<Draft.OnError>(Str(binding["on_error"]), Draft.OnErrorExtensions.TryParseWire) ?? b.DefaultOnError;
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

    private static string? Str(JsonNode? node) => node is JsonValue v && v.TryGetValue(out string? s) ? s : null;

    private static HashSet<T>? Set<T>(JsonNode? node, WireParser<T> parse) where T : struct, Enum =>
        node is JsonArray array ? array.Select(n => WireEnum.Parse(Str(n), parse)).OfType<T>().ToHashSet() : null;
}
