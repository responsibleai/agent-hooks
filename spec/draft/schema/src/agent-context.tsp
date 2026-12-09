// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;
namespace AgentHooks;

/** Conditional payload of agent_startup (§4.2). */
model AgentInit {
  tools_registered: string[];
}

/** Who produced an input (§4.2). */
enum InputRole {
  User: "user",
  System: "system",
  External: "external",
}

/** Conditional payload of input (§4.2). */
model Input {
  content: unknown;
  role: Open<InputRole>;
}

/** Conditional payload of pre_model_call and post_model_call (§4.2). */
model Model {
  id: string;
  vendor?: string;
  params?: JsonObject;
}

/** One message of the model request (§4.2). */
model Message {
  role: string;
  content: unknown;
}

/** One tool call the model asked for (§4.2). */
model ToolCallRequest {
  id?: string;
  name: string;
  args: JsonObject;
}

/** Conditional payload of post_model_call (§4.2). */
model Response {
  content: unknown;
  tool_calls: ToolCallRequest[];
  finish_reason: string;
}

/** Token usage of a model call (§4.3). */
model Usage {
  @minValue(0)
  prompt_tokens?: safeint;

  @minValue(0)
  completion_tokens?: safeint;
}

/** Conditional payload of pre_tool_call and post_tool_call (§4.2). */
model ToolCall {
  @minLength(1)
  id: string;

  @minLength(1)
  name: string;

  args: JsonObject;

  @pattern("^sha256:[0-9a-f]{64}$")
  content_hash?: string;
}

/** Conditional payload of post_tool_call (§4.2). */
model ToolResult {
  value: unknown;
  is_error: boolean;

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
  content: unknown;
}

/** Why the agent stopped (§4.2). */
enum SummaryReason {
  Completed: "completed",
  Error: "error",
  Cancelled: "cancelled",
}

/** Conditional payload of agent_shutdown (§4.2). */
model Summary {
  reason: Open<SummaryReason>;

  @minValue(0)
  tool_calls?: safeint;

  @minValue(0)
  errors?: safeint;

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

  timestamp: payloadTimestamp;

  /** Correlation identifiers; not authentication or authorization evidence. */
  trace?: {
    trace_id?: string;
    span_id?: string;
  };
}

model HooksRequest<TPoint extends InterceptionPoint = InterceptionPoint> {
  ...ContextMetadata;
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
  messages: Message[];
  tools?: ToolDecl[];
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
// Example: [with telemetry](../examples/AgentContext/agent-shutdown-with-telemetry.json)
/** The request at agent_shutdown: summary is required (§4.2). */
model AgentShutdownContext {
  ...HooksRequest<InterceptionPoint.AgentShutdown>;
  summary: Summary;
}

/** An interception point this version does not define (§4.5). */
@extension("not", #{ `enum`: #["agent_startup", "input", "pre_model_call", "post_model_call", "pre_tool_call", "post_tool_call", "output", "agent_shutdown"] })
scalar UnknownInterceptionPoint extends string;

/** A request at an interception point a later version defines (§4.5). */
model UnknownPointContext {
  ...ContextMetadata;
  interception_point: UnknownInterceptionPoint;
  extensions?: Extensions;
}

/**
 * Payload a host constructs at each interception point (AGENT-HOOKS-0.1 §4).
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
  UnknownPointContext,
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
