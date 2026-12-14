// Copyright (c) Microsoft. All rights reserved.

use crate::{
    vector::{Raw, Scenario},
    Result,
};
use agent_hooks::v08::{
    HookEmitter, InterceptionPoint, InterceptionRecord, RawEmitResult, SPEC_VERSION,
};
use serde::Serialize;
use serde_json::{json, value::to_raw_value, Value};
use std::collections::BTreeMap;

pub(crate) fn raw<T: Serialize + ?Sized>(value: &T) -> Raw {
    to_raw_value(value).expect("serializable CTK wire data")
}

fn object<const N: usize>(fields: [(&str, Raw); N]) -> Raw {
    raw(&BTreeMap::from(fields))
}

fn member(text: &str, key: &str) -> Result<Raw> {
    serde_json::from_str::<BTreeMap<String, Raw>>(text)?
        .remove(key)
        .ok_or_else(|| format!("effective request has no {key}").into())
}

struct Emissions<'a> {
    emitter: &'a HookEmitter,
    records: Vec<(InterceptionPoint, InterceptionRecord)>,
}

impl Emissions<'_> {
    async fn emit<const N: usize>(
        &mut self,
        point: InterceptionPoint,
        fields: [(&str, Raw); N],
    ) -> RawEmitResult {
        // A fixed CTK clock makes independently constructed emitters' records comparable.
        let mut request = BTreeMap::from(fields);
        request.insert("spec", raw(SPEC_VERSION));
        request.insert("interception_point", raw(&point));
        request.insert("timestamp", raw("2026-01-01T00:00:00Z"));
        let result = self.emitter.emit_raw(raw(&request).get()).await;
        self.records.push((point, result.record.clone()));
        result
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Run {
    pub outcome: &'static str,
    pub final_output: Value,
    pub tool_invocations: Vec<Value>,
    pub emitted_records: Vec<(InterceptionPoint, InterceptionRecord)>,
}

impl Run {
    pub fn released_output(&self) -> &str {
        // This host releases nothing until the output hook permits a complete response.
        self.final_output.as_str().unwrap_or("")
    }

    pub fn persisted(&self) -> &str {
        // Conversation history exists only for the lifetime of turn().
        ""
    }
}

pub(crate) async fn run(emitter: &HookEmitter, scenario: &Scenario) -> Result<Run> {
    let mut emissions = Emissions {
        emitter,
        records: Vec::new(),
    };
    let mut tools = Vec::new();
    let end = turn(&mut emissions, scenario, &mut tools).await?;
    let (outcome, reason, final_output) = match end {
        End::Completed(output) => ("completed", "completed", output),
        End::Blocked => ("blocked", "error", Value::Null),
    };
    // Shutdown reports an already completed or blocked turn; it does not guard it.
    emissions
        .emit(
            InterceptionPoint::AgentShutdown,
            [("summary", raw(&json!({"reason":reason})))],
        )
        .await;
    Ok(Run {
        outcome,
        final_output,
        tool_invocations: tools,
        emitted_records: emissions.records,
    })
}

enum End {
    Blocked,
    Completed(Value),
}

async fn turn(
    emitter: &mut Emissions<'_>,
    scenario: &Scenario,
    tools: &mut Vec<Value>,
) -> Result<End> {
    use InterceptionPoint::*;
    let mut registered: Vec<_> = scenario.tools.iter().map(|t| &t.name).collect();
    registered.sort();
    if registered.windows(2).any(|w| w[0] == w[1]) {
        return Err("duplicate tool registration".into());
    }
    if !emitter
        .emit(
            AgentStartup,
            [("agent_init", raw(&json!({"tools_registered":registered})))],
        )
        .await
        .proceeds
    {
        return Ok(End::Blocked);
    }
    let input = emitter
        .emit(Input, [("input", scenario.input.clone())])
        .await;
    if !input.proceeds {
        return Ok(End::Blocked);
    }
    let input = member(input.request.as_raw_str(), "input")?;
    let mut messages = vec![object([
        ("role", member(input.get(), "role")?),
        ("content", member(input.get(), "content")?),
    ])];
    let model = raw(&json!({"id":"mock"}));
    for step in &scenario.model_script {
        if step.respond.stream.is_some() || step.respond.stream_truncated {
            return Err("stream scenario requires incremental_output".into());
        }
        let pre = emitter
            .emit(
                PreModelCall,
                [("model", model.clone()), ("messages", raw(&messages))],
            )
            .await;
        if !pre.proceeds {
            return Ok(End::Blocked);
        }
        messages = serde_json::from_str(member(pre.request.as_raw_str(), "messages")?.get())?;
        // Serialize the scripted response directly, never via json!/Value. In
        // particular the integer in AH-CTK-091 must reach emit_raw as an integer.
        let post = emitter
            .emit(
                PostModelCall,
                [("model", model.clone()), ("response", raw(&step.respond))],
            )
            .await;
        if !post.proceeds {
            return Ok(End::Blocked);
        }
        let response = member(post.request.as_raw_str(), "response")?;
        let calls: Vec<Raw> = serde_json::from_str(member(response.get(), "tool_calls")?.get())?;
        let content = member(response.get(), "content")?;
        if calls.is_empty() {
            if content.get() == "null" {
                break;
            }
            let output = emitter
                .emit(Output, [("output", object([("content", content)]))])
                .await;
            if !output.proceeds {
                return Ok(End::Blocked);
            }
            let output = member(output.request.as_raw_str(), "output")?;
            return Ok(End::Completed(serde_json::from_str(
                member(output.get(), "content")?.get(),
            )?));
        }
        for call in calls {
            let value = call_tool(emitter, scenario, tools, call).await?;
            messages.push(object([("role", raw("tool")), ("content", value)]));
        }
        messages.push(object([
            ("role", raw("assistant")),
            (
                "content",
                if content.get() == "null" {
                    raw("")
                } else {
                    content
                },
            ),
        ]));
    }
    Ok(End::Completed(Value::Null))
}

async fn call_tool(
    emitter: &mut Emissions<'_>,
    scenario: &Scenario,
    tools: &mut Vec<Value>,
    call: Raw,
) -> Result<Raw> {
    let blocked = |result: RawEmitResult| {
        raw(&format!(
            "blocked: {}",
            result.verdict.reason.as_deref().unwrap_or("")
        ))
    };
    let pre = emitter
        .emit(InterceptionPoint::PreToolCall, [("tool_call", call)])
        .await;
    if !pre.proceeds {
        return Ok(blocked(pre));
    }
    let call = member(pre.request.as_raw_str(), "tool_call")?;
    let name: String = serde_json::from_str(member(call.get(), "name")?.get())?;
    let args: Value = serde_json::from_str(member(call.get(), "args")?.get())?;
    let tool = scenario
        .tools
        .iter()
        .find(|t| t.name == name)
        .ok_or_else(|| format!("unregistered tool {name}"))?;
    let clause = tool
        .behavior
        .iter()
        .find(|b| b.when_args.as_ref().map_or(true, |v| v == &args))
        .ok_or_else(|| format!("no matching behavior for tool {name}"))?;
    tools.push(json!({"name": name, "args": args}));
    let result = object([
        ("value", clause.value.clone()),
        ("is_error", raw(&clause.is_error)),
    ]);
    let post = emitter
        .emit(
            InterceptionPoint::PostToolCall,
            [("tool_call", call), ("tool_result", result)],
        )
        .await;
    if !post.proceeds {
        return Ok(blocked(post));
    }
    member(
        member(post.request.as_raw_str(), "tool_result")?.get(),
        "value",
    )
}
