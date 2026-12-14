// Copyright (c) Microsoft. All rights reserved.

// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.

use super::models::*;
use std::sync::Arc;

/// Host-to-resolver consultation for a liftable deny (§9).
#[async_trait::async_trait]
pub trait ApprovalResolver: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Resolve a liftable deny, echoing the request's context_identity.
    /// The host consults this seam only as prescribed by §7.4–§7.6 and §9,
    /// never at agent_shutdown or in evaluate_only mode. The host validates the
    /// resolution; invalid resolutions yield host_error:verdict_invalid (§9).
    async fn resolve(&self, request: ApprovalRequest) -> Result<ApprovalResolution, Self::Error>;
}

#[async_trait::async_trait]
impl<T: ApprovalResolver + ?Sized> ApprovalResolver for Arc<T> {
    type Error = T::Error;

    async fn resolve(&self, request: ApprovalRequest) -> Result<ApprovalResolution, Self::Error> {
        (**self).resolve(request).await
    }
}

#[async_trait::async_trait]
impl<T: ApprovalResolver + ?Sized> ApprovalResolver for Box<T> {
    type Error = T::Error;

    async fn resolve(&self, request: ApprovalRequest) -> Result<ApprovalResolution, Self::Error> {
        (**self).resolve(request).await
    }
}

#[async_trait::async_trait]
pub trait AgentStartupHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate agent_startup before the session's first input (§3, §4.2).
    async fn agent_startup(
        &self,
        request: AgentStartupRequest,
    ) -> Result<AgentStartupHookResponse, Self::Error>;
}

#[async_trait::async_trait]
impl<T: AgentStartupHook + ?Sized> AgentStartupHook for Arc<T> {
    type Error = T::Error;

    async fn agent_startup(
        &self,
        request: AgentStartupRequest,
    ) -> Result<AgentStartupHookResponse, Self::Error> {
        (**self).agent_startup(request).await
    }
}

#[async_trait::async_trait]
impl<T: AgentStartupHook + ?Sized> AgentStartupHook for Box<T> {
    type Error = T::Error;

    async fn agent_startup(
        &self,
        request: AgentStartupRequest,
    ) -> Result<AgentStartupHookResponse, Self::Error> {
        (**self).agent_startup(request).await
    }
}

#[async_trait::async_trait]
pub trait InputHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate input before it enters the agent loop (§3, §4.2).
    async fn input(&self, request: InputRequest) -> Result<InputHookResponse, Self::Error>;
}

#[async_trait::async_trait]
impl<T: InputHook + ?Sized> InputHook for Arc<T> {
    type Error = T::Error;

    async fn input(&self, request: InputRequest) -> Result<InputHookResponse, Self::Error> {
        (**self).input(request).await
    }
}

#[async_trait::async_trait]
impl<T: InputHook + ?Sized> InputHook for Box<T> {
    type Error = T::Error;

    async fn input(&self, request: InputRequest) -> Result<InputHookResponse, Self::Error> {
        (**self).input(request).await
    }
}

#[async_trait::async_trait]
pub trait PreModelCallHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate pre_model_call before invoking the model (§3, §4.2).
    async fn pre_model_call(
        &self,
        request: PreModelCallRequest,
    ) -> Result<PreModelHookResponse, Self::Error>;
}

#[async_trait::async_trait]
impl<T: PreModelCallHook + ?Sized> PreModelCallHook for Arc<T> {
    type Error = T::Error;

    async fn pre_model_call(
        &self,
        request: PreModelCallRequest,
    ) -> Result<PreModelHookResponse, Self::Error> {
        (**self).pre_model_call(request).await
    }
}

#[async_trait::async_trait]
impl<T: PreModelCallHook + ?Sized> PreModelCallHook for Box<T> {
    type Error = T::Error;

    async fn pre_model_call(
        &self,
        request: PreModelCallRequest,
    ) -> Result<PreModelHookResponse, Self::Error> {
        (**self).pre_model_call(request).await
    }
}

#[async_trait::async_trait]
pub trait PostModelCallHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate post_model_call before consuming the model response (§3, §4.2).
    async fn post_model_call(
        &self,
        request: PostModelCallRequest,
    ) -> Result<PostModelHookResponse, Self::Error>;
}

#[async_trait::async_trait]
impl<T: PostModelCallHook + ?Sized> PostModelCallHook for Arc<T> {
    type Error = T::Error;

    async fn post_model_call(
        &self,
        request: PostModelCallRequest,
    ) -> Result<PostModelHookResponse, Self::Error> {
        (**self).post_model_call(request).await
    }
}

#[async_trait::async_trait]
impl<T: PostModelCallHook + ?Sized> PostModelCallHook for Box<T> {
    type Error = T::Error;

    async fn post_model_call(
        &self,
        request: PostModelCallRequest,
    ) -> Result<PostModelHookResponse, Self::Error> {
        (**self).post_model_call(request).await
    }
}

#[async_trait::async_trait]
pub trait PreToolCallHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate pre_tool_call before invoking the tool (§3, §4.2).
    async fn pre_tool_call(
        &self,
        request: PreToolCallRequest,
    ) -> Result<PreToolHookResponse, Self::Error>;
}

#[async_trait::async_trait]
impl<T: PreToolCallHook + ?Sized> PreToolCallHook for Arc<T> {
    type Error = T::Error;

    async fn pre_tool_call(
        &self,
        request: PreToolCallRequest,
    ) -> Result<PreToolHookResponse, Self::Error> {
        (**self).pre_tool_call(request).await
    }
}

#[async_trait::async_trait]
impl<T: PreToolCallHook + ?Sized> PreToolCallHook for Box<T> {
    type Error = T::Error;

    async fn pre_tool_call(
        &self,
        request: PreToolCallRequest,
    ) -> Result<PreToolHookResponse, Self::Error> {
        (**self).pre_tool_call(request).await
    }
}

#[async_trait::async_trait]
pub trait PostToolCallHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate post_tool_call before consuming the tool result (§3, §4.2).
    async fn post_tool_call(
        &self,
        request: PostToolCallRequest,
    ) -> Result<PostToolHookResponse, Self::Error>;
}

#[async_trait::async_trait]
impl<T: PostToolCallHook + ?Sized> PostToolCallHook for Arc<T> {
    type Error = T::Error;

    async fn post_tool_call(
        &self,
        request: PostToolCallRequest,
    ) -> Result<PostToolHookResponse, Self::Error> {
        (**self).post_tool_call(request).await
    }
}

#[async_trait::async_trait]
impl<T: PostToolCallHook + ?Sized> PostToolCallHook for Box<T> {
    type Error = T::Error;

    async fn post_tool_call(
        &self,
        request: PostToolCallRequest,
    ) -> Result<PostToolHookResponse, Self::Error> {
        (**self).post_tool_call(request).await
    }
}

#[async_trait::async_trait]
pub trait OutputHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate output before delivering it to the caller (§3, §4.2).
    async fn output(&self, request: OutputRequest) -> Result<OutputHookResponse, Self::Error>;
}

#[async_trait::async_trait]
impl<T: OutputHook + ?Sized> OutputHook for Arc<T> {
    type Error = T::Error;

    async fn output(&self, request: OutputRequest) -> Result<OutputHookResponse, Self::Error> {
        (**self).output(request).await
    }
}

#[async_trait::async_trait]
impl<T: OutputHook + ?Sized> OutputHook for Box<T> {
    type Error = T::Error;

    async fn output(&self, request: OutputRequest) -> Result<OutputHookResponse, Self::Error> {
        (**self).output(request).await
    }
}

#[async_trait::async_trait]
pub trait AgentShutdownHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate agent_shutdown after the last output or on abnormal termination (§3, §4.2).
    async fn agent_shutdown(
        &self,
        request: AgentShutdownRequest,
    ) -> Result<AgentShutdownHookResponse, Self::Error>;
}

#[async_trait::async_trait]
impl<T: AgentShutdownHook + ?Sized> AgentShutdownHook for Arc<T> {
    type Error = T::Error;

    async fn agent_shutdown(
        &self,
        request: AgentShutdownRequest,
    ) -> Result<AgentShutdownHookResponse, Self::Error> {
        (**self).agent_shutdown(request).await
    }
}

#[async_trait::async_trait]
impl<T: AgentShutdownHook + ?Sized> AgentShutdownHook for Box<T> {
    type Error = T::Error;

    async fn agent_shutdown(
        &self,
        request: AgentShutdownRequest,
    ) -> Result<AgentShutdownHookResponse, Self::Error> {
        (**self).agent_shutdown(request).await
    }
}

/// Host-to-interceptor calls (§7), paired by interception_point.
/// These logical operations do not prescribe a transport or require separate
/// runtime methods; an interceptor remains a callable dispatched by the host.
/// The host validates each request before dispatch. An invalid request is not
/// sent to an interceptor and yields host_error:context_invalid; an invalid
/// response yields host_error:verdict_invalid and follows the registration's
/// on_error policy (§6.3).
pub trait Interceptor:
    AgentStartupHook
    + InputHook
    + PreModelCallHook
    + PostModelCallHook
    + PreToolCallHook
    + PostToolCallHook
    + OutputHook
    + AgentShutdownHook
{
}

impl<T> Interceptor for T where
    T: AgentStartupHook
        + InputHook
        + PreModelCallHook
        + PostModelCallHook
        + PreToolCallHook
        + PostToolCallHook
        + OutputHook
        + AgentShutdownHook
        + ?Sized
{
}
