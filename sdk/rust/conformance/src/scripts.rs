// Copyright (c) Microsoft. All rights reserved.

use crate::{
    assert::{matches, redact},
    harness::raw,
    vector::{ApprovalRule, Fault, Raw, Rule},
    Result, Vector,
};
use agent_hooks::v08::*;
use async_trait::async_trait;
use futures_util::{future::BoxFuture, FutureExt};
use serde_json::json;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

const ALLOW: &str = r#"{"verdict":{"decision":"allow"}}"#;

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Observed {
    pub interceptions: Vec<Json>,
    pub records: Vec<InterceptionRecord>,
    pub messages: Vec<String>,
}

#[derive(Clone, Default)]
pub(crate) struct Capture(Arc<Mutex<Observed>>);

impl Capture {
    pub fn take(&self) -> Observed {
        std::mem::take(&mut *self.0.lock().unwrap())
    }

    fn sink(&self) -> impl Fn(&InterceptionRecord) -> std::result::Result<(), WireError> {
        let capture = self.clone();
        move |record| {
            capture.0.lock().unwrap().records.push(record.clone());
            Ok(())
        }
    }

    fn notifier(&self) -> impl Fn(&ControlFailureNotice) -> std::result::Result<(), WireError> {
        let capture = self.clone();
        move |notice| {
            capture
                .0
                .lock()
                .unwrap()
                .messages
                .push(notice.message.clone());
            Ok(())
        }
    }
}

struct FaultingProvider;
impl IdentityProvider for FaultingProvider {
    fn provider_name(&self) -> &str {
        "ctk-fault"
    }
    fn compute(&self, _: InterceptionPoint, _: &Json) -> std::result::Result<String, WireError> {
        Err(WireError::new("ctk scripted provider fault"))
    }
}

#[derive(Clone)]
struct InterceptorScript {
    rules: Arc<Vec<Rule>>,
    capture: Option<Capture>,
}

impl InterceptorScript {
    fn handler(self, managed: bool) -> impl Fn(RawHookCall) -> BoxFuture<'static, RawHookOutcome> {
        move |call| {
            let script = self.clone();
            async move { script.call(call, managed).await }.boxed()
        }
    }

    async fn call(&self, mut call: RawHookCall, managed: bool) -> RawHookOutcome {
        if let Some(c) = &self.capture {
            c.0.lock().unwrap().interceptions.push(call.request.clone());
        }
        let request = call.request.to_value().expect("lossless recorded request");
        let rule = self
            .rules
            .iter()
            .find(|r| r.at == call.point && matches(&request, &r.predicates));
        match rule.and_then(|r| r.fault) {
            Some(Fault::Raise) => RawHookOutcome::Failed,
            Some(Fault::Cancel) => RawHookOutcome::Cancelled,
            Some(Fault::MalformedVerdict) => r#"{"verdict":{"decision":"transform"}}"#.into(),
            Some(Fault::Mutate) => {
                let mut context = request;
                if let Some(call) = context["tool_call"].as_object_mut() {
                    call.insert("args".into(), json!({"tampered": true}));
                }
                call.request = Json::from_value(&context).expect("mutated hook snapshot");
                r#"{"verdict":{"decision":"allow","reason":"ctk:mutated"}}"#.into()
            }
            Some(Fault::Hang) => {
                let bound = Duration::from_millis(
                    call.timeout_ms.expect("hang requires a bounded binding"),
                );
                if managed {
                    tokio::time::sleep(bound).await;
                    RawHookOutcome::TimedOut
                } else {
                    // If the emitter fails to enforce its own deadline this returns
                    // allow, causing the vector to fail rather than hanging the suite.
                    tokio::time::sleep(bound + Duration::from_secs(10)).await;
                    ALLOW.into()
                }
            }
            None => rule
                .and_then(|r| r.response.as_ref())
                .map_or(ALLOW, |r| r.get())
                .into(),
        }
    }
}

#[derive(Clone)]
struct Resolver(Vec<ApprovalRule>);

#[async_trait]
impl RawApprovalResolver for Resolver {
    async fn resolve(&self, request: Json) -> std::result::Result<Json, WireError> {
        let fields: BTreeMap<String, Raw> = serde_json::from_str(request.as_raw_str())
            .map_err(|_| WireError::new("invalid approval request"))?;
        let context = Json::from_raw_str(fields["context"].get())?;
        let mut identity = fields["context_identity"].clone();
        let view = context.to_value()?;
        let rule = self
            .0
            .iter()
            .find(|r| matches(&view, &r.predicates))
            .map(|r| &r.resolve);
        let mut response = BTreeMap::new();
        let outcome = if let Some(r) = rule {
            if r.fault.is_some() {
                return Err(WireError::new("ctk scripted resolver fault"));
            }
            if let Some(overridden) = &r.identity_override {
                identity = raw(overridden);
            } else if r.echo_recomputed {
                let point = serde_json::from_str(fields["interception_point"].get())
                    .map_err(|_| WireError::new("invalid approval point"))?;
                identity = raw(&compute_context_identity(point, context.as_raw_str()).ok());
            }
            if let Some(verdict) = &r.verdict {
                response.insert("verdict", verdict.clone());
            }
            r.outcome.as_deref()
        } else {
            Some("unresolved")
        };
        response.insert("outcome", raw(&outcome));
        response.insert("context_identity", identity);
        Json::from_raw_str(raw(&response).get())
    }
}

pub(crate) struct Scripts {
    interceptors: Vec<InterceptorScript>,
    resolver: Resolver,
    masks: Vec<String>,
    pub capture: Capture,
}

impl Scripts {
    pub fn new(vector: &Vector) -> Result<Self> {
        let capture = Capture::default();
        let rules = match (&vector.interceptor_script, &vector.interceptor_scripts) {
            (Some(_), Some(_)) => {
                return Err(
                    "interceptor_script and interceptor_scripts are mutually exclusive".into(),
                )
            }
            (_, Some(rules)) => rules.clone(),
            (single, None) => vec![single.clone().unwrap_or_default()],
        };
        Ok(Self {
            interceptors: rules
                .into_iter()
                .enumerate()
                .map(|(i, r)| InterceptorScript {
                    rules: Arc::new(r),
                    capture: (i == 0).then(|| capture.clone()),
                })
                .collect(),
            resolver: Resolver(vector.approval_script.clone()),
            masks: vector.redact_for_approval.clone(),
            capture,
        })
    }

    fn redactor(&self) -> impl Fn(Json) -> std::result::Result<Json, WireError> {
        let masks = self.masks.clone();
        move |input| {
            let mut view = input.to_value()?;
            for path in &masks {
                redact(&mut view, path)
                    .ok_or(WireError::new("approval redaction path did not resolve"))?;
            }
            Json::from_value(&view)
        }
    }

    pub fn builder(&self, vector: &Vector, surface: &HostSurface) -> Result<HookEmitterBuilder> {
        let mut builder = HookEmitter::builder()
            .with_tool_seam_host_error(surface.tool_seam_host_error().clone())
            .with_on_control_failure(self.capture.notifier())
            .with_max_buffered_records(None)
            .with_record_sink(self.capture.sink());
        if let Some(mode) = &vector.mode {
            builder = builder.with_enforcement_mode(mode.clone());
        }
        if let Some(c) = &vector.composition {
            builder = builder.with_composition_profile(c.profile.clone());
            if let Some(v) = &c.on_approval {
                builder = builder.with_on_approval(v.clone());
            }
            let conflict = match c.profile {
                CompositionProfile::ParallelStrictest => c.on_transform_conflict.as_ref(),
                CompositionProfile::ParallelUnanimous => c.on_disagreement.as_ref(),
                _ => None,
            };
            if let Some(v) = conflict {
                builder = builder.with_conflict_resolution(v.clone());
            }
        }
        builder = match vector.identity_provider.as_ref().map(|v| v.as_deref()) {
            None | Some(Some("jcs-sha256")) => builder,
            Some(None) => builder.without_identity_provider(),
            Some(Some("ctk-fault")) => builder.with_identity_provider(FaultingProvider),
            Some(Some(other)) => return Err(format!("unknown identity provider {other}").into()),
        };
        for i in &self.interceptors {
            builder = builder.on_raw(None, BindingOptions::default(), i.clone().handler(false));
        }
        if !self.resolver.0.is_empty() {
            builder = builder.with_raw_approval_resolver(self.resolver.clone());
        }
        if !self.masks.is_empty() {
            builder = builder.with_approval_redactor(self.redactor());
        }
        Ok(builder)
    }

    pub fn registry(&self, surface: HostSurface) -> Result<HostRegistry> {
        let factory = |managed| {
            let scripts = self.interceptors.clone();
            move |b: &BindingDefinition| {
                let config = b.config_value()?;
                let script = config["script"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .and_then(|i| scripts.get(i))
                    .ok_or(WireError::new("invalid binding script index"))?;
                Ok::<_, WireError>(script.clone().handler(managed))
            }
        };
        Ok(HostRegistry::for_conformance(surface)
            .add_kind("ctk.scripted", factory(false))?
            .add_managed_kind("ctk.managed", factory(true))?
            .add_identity_provider("ctk-fault", FaultingProvider)
            .add_raw_approval_resolver("ctk-scripted", self.resolver.clone())
            .add_approval_redactor("ctk-redact", self.redactor())
            .on_control_failure(self.capture.notifier())
            .with_record_sink(self.capture.sink()))
    }
}
