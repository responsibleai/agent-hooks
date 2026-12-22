// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;
namespace AgentHooks;

/** Conditional payload of agent_startup (§4.2). */
model AgentInit {
  /** Names of the tools registered for the agent. */
  tools_registered: string[];
}

/** Who produced an input. Hosts emit user, system or external; receivers treat other values as unknown (§4.5). */
union InputRole {
  User: "user",
  System: "system",
  External: "external",
  string,
}

/** Conditional payload of input (§4.2). */
model Input {
  /** Input content, in the host's representation. */
  content: unknown;
  role: InputRole;
}

/** Conditional payload of pre_model_call and post_model_call (§4.2). */
model Model {
  /** Model identifier. */
  id: string;
  /** Model provider identifier. */
  vendor?: string;
  /** Parameters supplied to the model. */
  params?: JsonObject;
}

/** One message of the model request (§4.2). */
model Message {
  role: string;
  content: unknown;
}

/** One tool call the model asked for (§4.2). */
model ToolCallRequest {
  /** Model-supplied call identifier, if available; tool hooks require a nonempty identifier before dispatch. */
  id?: string;
  name: string;
  args: JsonObject;
}

/** Conditional payload of post_model_call (§4.2). */
model Response {
  /** Content returned by the model. */
  content: unknown;
  /** Tool calls requested by the model; an empty array when the model requested none. */
  tool_calls: ToolCallRequest[];
  /** Reason the model finished. */
  finish_reason: string;
}

/** Token usage of a model call (§4.2); either counter may be omitted. */
model Usage {
  /** Tokens consumed by the model prompt. */
  @minValue(0)
  prompt_tokens?: safeint;

  /** Tokens produced by the model completion. */
  @minValue(0)
  completion_tokens?: safeint;
}

/** Conditional payload of pre_tool_call and post_tool_call (§4.2). */
model ToolCall {
  /** Identifier of the dispatched tool call. */
  @minLength(1)
  id: string;

  /** Name of the tool invoked. */
  @minLength(1)
  name: string;

  /** Arguments for the invocation. At post_tool_call these are the arguments actually passed, after any transform. */
  args: JsonObject;

  /** Host-opaque digest; its preimage is host-defined and it is comparable only within one host. Use context_identity for portable content binding (§10). */
  @pattern("^sha256:[0-9a-f]{64}$")
  content_hash?: string;
}

/** Conditional payload of post_tool_call (§4.2). */
model ToolResult {
  /** Value returned by the tool. */
  value: unknown;
  /** Whether the tool result represents an error. */
  is_error: boolean;

  /** Tool invocation duration in milliseconds. */
  @minValue(0)
  duration_ms?: float64;
}

/** One declared tool (§4.3). */
model ToolDecl {
  name: string;
  description?: string;
  schema?: JsonObject;
}

/** Conditional payload of output (§4.2). */
model Output {
  /** Content returned to the caller. */
  content: unknown;
}

/** Why the agent stopped. Hosts emit completed, error or cancelled; receivers treat other values as unknown (§4.5). */
union SummaryReason {
  Completed: "completed",
  Error: "error",
  Cancelled: "cancelled",
  string,
}

/** Conditional payload of agent_shutdown (§4.2). */
model Summary {
  reason: SummaryReason;

  /** Number of tool calls made during the session. */
  @minValue(0)
  tool_calls?: safeint;

  /** Number of errors encountered during the session. */
  @minValue(0)
  errors?: safeint;

  /** Session duration in seconds. */
  @minValue(0)
  duration_seconds?: float64;
}

/** Context timestamp whose original wire spelling contributes to payload identity. */
scalar payloadTimestamp extends utcDateTime;

/**
 * Metadata available at every interception point. Carries no identity:
 * authenticated agent, tenant and caller identity come from verified tokens
 * outside hook context (§4.1).
 */
model ContextMetadata {
  /**
   * This version's wire string (§4.1). A released version's contexts
   * carry that version's own string, agent-hooks/<major>.<minor>.
   */
  spec: "agent-hooks/draft";

  /** RFC 3339 UTC instant at which the host constructed the request; its original spelling contributes to payload identity. */
  timestamp: payloadTimestamp;

  /** Correlation identifiers; not authentication or authorization evidence. */
  trace?: Trace;
}

/** Common envelope for every hook request (§4). */
model HooksRequest<TPoint extends InterceptionPoint = InterceptionPoint> {
  ...ContextMetadata;
  /** Selects the hook-specific request shape. */
  interception_point: TPoint;
  extensions?: Extensions;
}

// Example: [agent-startup.json](../examples/AgentContext/agent-startup.json)
/** The request at agent_startup: agent_init is required (§4.2). */
model AgentStartupContext {
  ...HooksRequest<InterceptionPoint.AgentStartup>;
  agent_init: AgentInit;
}

// Example: [input.json](../examples/AgentContext/input.json)
/** The request at input: input is required (§4.2). */
model InputContext {
  ...HooksRequest<InterceptionPoint.Input>;
  input: Input;
}

// Example: [pre-model-call.json](../examples/AgentContext/pre-model-call.json)
// Example: [with metadata](../examples/AgentContext/pre-model-call-with-model-metadata.json)
// Example: [with tools](../examples/AgentContext/pre-model-call-with-tools.json)
/** The request at pre_model_call: model and messages are required (§4.2). */
model PreModelCallContext {
  ...HooksRequest<InterceptionPoint.PreModelCall>;
  `model`: Model;
  /** Full message chain sent to the model. */
  messages: Message[];
  /** Tools available to the model. */
  tools?: ToolDecl[];
  /** Pairs this request with its post_model_call when present. */
  request_id?: string;
}

// Example: [post-model-call.json](../examples/AgentContext/post-model-call.json)
// Example: [optional tool id](../examples/AgentContext/post-model-call-with-optional-tool-call-id.json)
// Example: [with usage](../examples/AgentContext/post-model-call-with-usage.json)
/** The request at post_model_call: model and response are required (§4.2). */
model PostModelCallContext {
  ...HooksRequest<InterceptionPoint.PostModelCall>;
  `model`: Model;
  response: Response;
  /** Pairs this response with its pre_model_call when present. */
  request_id?: string;
  usage?: Usage;
}

// Example: [pre-tool-call.json](../examples/AgentContext/pre-tool-call.json)
/** The request at pre_tool_call: tool_call is required (§4.2). */
model PreToolCallContext {
  ...HooksRequest<InterceptionPoint.PreToolCall>;
  tool_call: ToolCall;
}

// Example: [post-tool-call.json](../examples/AgentContext/post-tool-call.json)
// Example: [error](../examples/AgentContext/post-tool-call-error.json)
/** The request at post_tool_call: tool_call and tool_result are required (§4.2). */
model PostToolCallContext {
  ...HooksRequest<InterceptionPoint.PostToolCall>;
  tool_call: ToolCall;
  tool_result: ToolResult;
}

// Example: [output.json](../examples/AgentContext/output.json)
/** The request at output: output is required (§4.2). */
model OutputContext {
  ...HooksRequest<InterceptionPoint.Output>;
  output: Output;
}

// Example: [agent-shutdown.json](../examples/AgentContext/agent-shutdown.json)
/** The request at agent_shutdown: summary is required (§4.2). */
model AgentShutdownContext {
  ...HooksRequest<InterceptionPoint.AgentShutdown>;
  summary: Summary;
}

/**
 * Payload a host constructs at each interception point (§4).
 * Each variant requires its discriminator and own hook payload, with shared
 * metadata and optional namespaced extensions.
 */
@summary("Agent Hooks — agent context")
@jsonSchema
union AgentContext {
  AgentStartupContext,
  InputContext,
  PreModelCallContext,
  PostModelCallContext,
  PreToolCallContext,
  PostToolCallContext,
  OutputContext,
  AgentShutdownContext,
}

/** Candidate request at agent_startup; unknown members are ignored (§4.5). */
@jsonSchema
@summary("Agent Hooks agent_startup request")
model AgentStartupRequest {
  ...AgentStartupContext;
}

/** Candidate request at input; unknown members are ignored (§4.5). */
@jsonSchema
@summary("Agent Hooks input request")
model InputRequest {
  ...InputContext;
}

/** Candidate request at pre_model_call; unknown members are ignored (§4.5). */
@jsonSchema
@summary("Agent Hooks pre_model_call request")
model PreModelCallRequest {
  ...PreModelCallContext;
}

/** Candidate request at post_model_call; unknown members are ignored (§4.5). */
@jsonSchema
@summary("Agent Hooks post_model_call request")
model PostModelCallRequest {
  ...PostModelCallContext;
}

/** Candidate request at pre_tool_call; unknown members are ignored (§4.5). */
@jsonSchema
@summary("Agent Hooks pre_tool_call request")
model PreToolCallRequest {
  ...PreToolCallContext;
}

/** Candidate request at post_tool_call; unknown members are ignored (§4.5). */
@jsonSchema
@summary("Agent Hooks post_tool_call request")
model PostToolCallRequest {
  ...PostToolCallContext;
}

/** Candidate request at output; unknown members are ignored (§4.5). */
@jsonSchema
@summary("Agent Hooks output request")
model OutputRequest {
  ...OutputContext;
}

/** Candidate request at agent_shutdown; unknown members are ignored (§4.5). */
@jsonSchema
@summary("Agent Hooks agent_shutdown request")
model AgentShutdownRequest {
  ...AgentShutdownContext;
}
