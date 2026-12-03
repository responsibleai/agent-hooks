# Security

## Trust model

agent-hooks is a **cooperative contract**, not a security boundary.

| Party | Trust |
| --- | --- |
| Host (agent framework) | **Fully trusted.** Every guarantee in the spec (§6 host obligations, §1.3 no-silent-bypass) is a MUST on the host. A non-cooperative or buggy host can skip interception points, ignore verdicts, or run in `evaluate_only`, and nothing in agent-hooks detects it. |
| Interceptors | **Fully trusted by the host.** They run in-process, receive raw `AgentContext` (which may contain user PII, secrets in tool arguments, and model output), and any registered interceptor can `deny` or `transform` any target. Registering an interceptor grants it write access to every action the agent takes. |
| Approval resolver | **Fully trusted by the host.** Same process, same data access. |
| Identity provider | **Fully trusted by the host.** Receives the raw `AgentContext` and produces the sole value approval binding (§9) and audit correlation rest on. A malicious or non-deterministic provider breaks both silently; the spec's only guards are the §10.1 name rules, the fail-closed failure rule, and the claim disclosure (§13.3). |
| Model, tools, external inputs | **Untrusted.** This is the adversary the contract targets: an interceptor makes control decisions about untrusted data flowing through a trusted host. |

## What agent-hooks is not

- **Not a sandbox.** Tool and model calls execute with whatever privilege the host process has. agent-hooks does not isolate them.
- **Not a reference monitor.** The eight interception points cover the paths a conformant host wires. A framework may expose direct tool execution, plugin code, or background tasks that never reach `pre_tool_call`; the spec does not claim complete mediation and the CTK cannot detect bypass paths.
- **Not an authentication or isolation layer for interceptors.** All registered interceptors are one trust class. The spec does not define how a host authenticates them or restricts what they may return.
- **Not a security certification.** A conformance claim (§13) attests that the host adapter honours the verdict contract under CTK conditions with mocked model and tools. It does not test adversarial bypass, does not assure the production code path matches the harness, and says nothing about the interceptors registered in production.

The normative statement is [spec §1.4](spec/0.1/AGENT-HOOKS-0.1.md#14-trust-model-and-non-goals); see also [§14 Security considerations](spec/0.1/AGENT-HOOKS-0.1.md#14-security-considerations) and the [threat model](docs/THREAT-MODEL.md).

## Reporting a vulnerability

Report privately via [GitHub Security Advisories](https://github.com/responsibleai/agent-hooks/security/advisories/new). Do not open a public issue for undisclosed vulnerabilities. We aim to acknowledge within 3 business days.

## Supported versions

Pre-1.0: only the latest tagged release receives security fixes. One
root tag releases the .NET SDK; see [VERSIONING.md](VERSIONING.md) and
[RELEASING.md](RELEASING.md). The Python, TypeScript, Rust and Go SDKs
were removed for now; their published packages receive no further
fixes.

| Version | Status |
| --- | --- |
| `v0.1.0-beta.3` (2026-10-22) | **Supported.** Latest tag. Published as crates.io `agent-hooks-sdk 0.1.0-beta.3`, PyPI `agent-hooks-sdk 0.1.0b3`, npm `@responsibleai/agent-hooks 0.1.0-beta.3`, NuGet `ResponsibleAI.AgentHooks 0.1.0-beta.3`. Go has no tagged module version yet; pin the tag commit: `go get github.com/responsibleai/agent-hooks/sdk/go@064173e31b02be4cdea1342dc16d739e451846bb`. |
| `v0.1.0-alpha.2` to `v0.1.0-beta.2` | Not supported. Upgrade to the latest tag. |
| `0.1.0-alpha.1` / `0.1.0a1` (crates.io and PyPI only, never tagged) | Not supported. Yanked on crates.io and PyPI. Implements a **superseded draft** of the spec that predates the three-verdict model, composition profiles, and the identity-provider seam. Do not build on it. |
| `main` | Fixes land here first and ship with the next tag. |

Each SDK reports the specification versions it supports in
`SUPPORTED_SPEC_VERSIONS` (`0.1` and `draft`; `Spec.SupportedVersions`
in .NET, `SupportedSpecVersions` in Go), and every context it emits
names its version in `spec`.
