// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;
namespace AgentHooks;

/** The agent lifecycle interception points this version defines (AGENT-HOOKS-0.1 §3). */
@summary("Agent Hooks — interception point")
@jsonSchema
enum InterceptionPoint {
  AgentStartup: "agent_startup",
  Input: "input",
  PreModelCall: "pre_model_call",
  PostModelCall: "post_model_call",
  PreToolCall: "pre_tool_call",
  PostToolCall: "post_tool_call",
  Output: "output",
  AgentShutdown: "agent_shutdown",
}

/**
 * An interception point in a value position (§4.5): any string validates.
 * Request and record discriminators use the closed InterceptionPoint.
 */
union OpenInterceptionPoint {
  InterceptionPoint,
  string,
}
