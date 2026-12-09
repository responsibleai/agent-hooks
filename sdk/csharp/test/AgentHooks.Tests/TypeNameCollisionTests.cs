// Copyright (c) Microsoft. All rights reserved.

using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;
using Xunit;

namespace AgentHooks.Tests;

/// <summary>
/// Public type names must not require aliases when the SDK namespaces are imported next to
/// the implicit usings of web/worker apps (CS0104). Reads installed shared-framework metadata
/// so the check needs no package references.
/// </summary>
public sealed class TypeNameCollisionTests
{
    private static readonly string[] CommonNamespaces =
    [
        // Implicit usings for Microsoft.NET.Sdk, .Web and .Worker.
        "System", "System.Collections.Generic", "System.IO", "System.Linq", "System.Net.Http",
        "System.Net.Http.Json", "System.Threading", "System.Threading.Tasks",
        "Microsoft.AspNetCore.Builder", "Microsoft.AspNetCore.Hosting", "Microsoft.AspNetCore.Http",
        "Microsoft.AspNetCore.Routing", "Microsoft.Extensions.Configuration",
        "Microsoft.Extensions.DependencyInjection", "Microsoft.Extensions.Hosting", "Microsoft.Extensions.Logging",
        // Commonly imported by hosts and interceptors.
        "System.Diagnostics", "System.Security.Policy", "System.Text.Json", "System.Text.Json.Nodes",
        "System.Text.Json.Serialization",
    ];

    [Fact]
    public void PublicTypesAreUnambiguousNextToCommonNamespaces()
    {
        var sdkTypes = new[] { typeof(HookEmitter).Assembly, typeof(Contracts.Draft.InterceptionPoint).Assembly }
            .SelectMany(assembly => assembly.GetExportedTypes())
            .Where(type => !type.IsNested)
            .Select(type => (Namespace: type.Namespace!, Name: type.Name))
            .ToArray();

        var imported = CommonNamespaces.ToHashSet(StringComparer.Ordinal);
        var frameworkTypes = SharedFrameworkAssemblies()
            .SelectMany(PublicTopLevelTypes)
            .Where(type => imported.Contains(type.Namespace))
            .ToArray();

        // Fail loudly if a namespace stops resolving; otherwise the check would silently stop covering it.
        Assert.Empty(CommonNamespaces.Except(frameworkTypes.Select(type => type.Namespace), StringComparer.Ordinal));

        // Metadata names keep the `N arity suffix, matching C#'s rule that only same-arity names are ambiguous.
        var ambiguous = sdkTypes.Concat(frameworkTypes)
            .Distinct()
            .GroupBy(type => type.Name, StringComparer.Ordinal)
            .Where(group => group.Any(sdkTypes.Contains) && group.Select(type => type.Namespace).Distinct().Count() > 1)
            .Select(group => $"{group.Key}: {string.Join(", ", group.Select(type => type.Namespace).Order(StringComparer.Ordinal))}")
            .Order(StringComparer.Ordinal)
            .ToArray();
        Assert.True(ambiguous.Length == 0, "Ambiguous public type names (CS0104):\n" + string.Join("\n", ambiguous));
    }

    private static IEnumerable<string> SharedFrameworkAssemblies()
    {
        // .../shared/Microsoft.NETCore.App/<version>/; ASP.NET Core ships alongside it with the SDK.
        var coreDir = Path.GetDirectoryName(typeof(object).Assembly.Location)!;
        var sharedDir = Path.GetDirectoryName(Path.GetDirectoryName(coreDir))!;
        var aspNetRoot = Path.Combine(sharedDir, "Microsoft.AspNetCore.App");
        var major = $"{Environment.Version.Major}.";
        var aspNetDir = Directory.Exists(aspNetRoot)
            ? Directory.GetDirectories(aspNetRoot)
                .Where(dir => Path.GetFileName(dir).StartsWith(major, StringComparison.Ordinal))
                .MaxBy(dir => Version.TryParse(Path.GetFileName(dir).Split('-')[0], out var v) ? v : null)
            : null;
        Assert.True(aspNetDir is not null, $"Microsoft.AspNetCore.App {Environment.Version.Major}.x not found under {sharedDir}.");
        return Directory.GetFiles(coreDir, "*.dll").Concat(Directory.GetFiles(aspNetDir, "*.dll"));
    }

    private static IEnumerable<(string Namespace, string Name)> PublicTopLevelTypes(string path)
    {
        using var stream = File.OpenRead(path);
        using var pe = new PEReader(stream);
        if (!pe.HasMetadata) return [];
        var metadata = pe.GetMetadataReader();
        return metadata.TypeDefinitions
            .Select(metadata.GetTypeDefinition)
            .Where(type => (type.Attributes & TypeAttributes.VisibilityMask) == TypeAttributes.Public)
            .Select(type => (metadata.GetString(type.Namespace), metadata.GetString(type.Name)))
            .ToArray();
    }
}
