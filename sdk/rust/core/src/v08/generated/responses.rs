// Copyright (c) Microsoft. All rights reserved.

// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.

use super::super::wire::{Json, WireError};
use super::models::*;
use std::collections::BTreeMap;

impl AllowVerdict {
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        self.warnings.get_or_insert_with(Vec::new).push(warning);
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        self.result_labels
            .get_or_insert_with(Vec::new)
            .push(label.into());
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence = Some(evidence);
        self
    }
}

impl DenyVerdict {
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        self.warnings.get_or_insert_with(Vec::new).push(warning);
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        self.result_labels
            .get_or_insert_with(Vec::new)
            .push(label.into());
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence = Some(evidence);
        self
    }

    pub fn with_approval(mut self, approval: JsonObject) -> Self {
        self.approval = Some(approval);
        self
    }
}

impl InputTransformVerdict {
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        self.warnings.get_or_insert_with(Vec::new).push(warning);
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        self.result_labels
            .get_or_insert_with(Vec::new)
            .push(label.into());
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence = Some(evidence);
        self
    }
}

impl OutputTransformVerdict {
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        self.warnings.get_or_insert_with(Vec::new).push(warning);
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        self.result_labels
            .get_or_insert_with(Vec::new)
            .push(label.into());
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence = Some(evidence);
        self
    }
}

impl PostModelTransformVerdict {
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        self.warnings.get_or_insert_with(Vec::new).push(warning);
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        self.result_labels
            .get_or_insert_with(Vec::new)
            .push(label.into());
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence = Some(evidence);
        self
    }
}

impl PostToolTransformVerdict {
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        self.warnings.get_or_insert_with(Vec::new).push(warning);
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        self.result_labels
            .get_or_insert_with(Vec::new)
            .push(label.into());
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence = Some(evidence);
        self
    }
}

impl PreModelTransformVerdict {
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        self.warnings.get_or_insert_with(Vec::new).push(warning);
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        self.result_labels
            .get_or_insert_with(Vec::new)
            .push(label.into());
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence = Some(evidence);
        self
    }
}

impl PreToolTransformVerdict {
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        self.warnings.get_or_insert_with(Vec::new).push(warning);
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        self.result_labels
            .get_or_insert_with(Vec::new)
            .push(label.into());
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        self.evidence = Some(evidence);
        self
    }
}

impl AgentStartupHookResponse {
    /// Creates a response that allows the action.
    pub fn allow() -> Self {
        Self {
            verdict: NonTransformVerdict::Allow(Box::default()),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action.
    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            verdict: NonTransformVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action as liftable by the approval seam (§9).
    pub fn escalate(reason: impl Into<String>) -> Self {
        Self {
            verdict: NonTransformVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                approval: Some(JsonObject::new()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        match &mut self.verdict {
            NonTransformVerdict::Allow(verdict) => {
                verdict.message = Some(message.into());
            }
            NonTransformVerdict::Deny(verdict) => {
                verdict.message = Some(message.into());
            }
        }
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        match &mut self.verdict {
            NonTransformVerdict::Allow(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            NonTransformVerdict::Deny(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
        }
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        match &mut self.verdict {
            NonTransformVerdict::Allow(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            NonTransformVerdict::Deny(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
        }
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        match &mut self.verdict {
            NonTransformVerdict::Allow(verdict) => {
                verdict.evidence = Some(evidence);
            }
            NonTransformVerdict::Deny(verdict) => {
                verdict.evidence = Some(evidence);
            }
        }
        self
    }

    /// Attaches approver-facing metadata when this response carries a `Deny` verdict;
    /// leaves non-deny verdicts unchanged.
    pub fn with_approval(mut self, approval: JsonObject) -> Self {
        if let NonTransformVerdict::Deny(verdict) = &mut self.verdict {
            verdict.approval = Some(approval);
        }
        self
    }

    pub fn with_extension(
        mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Self, WireError> {
        self.extensions
            .get_or_insert_with(Extensions::new)
            .insert(key, value)?;
        Ok(self)
    }
}

impl InputHookResponse {
    /// Creates a response that allows the action.
    pub fn allow() -> Self {
        Self {
            verdict: InputHookResponseVerdict::Allow(Box::default()),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action.
    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            verdict: InputHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action as liftable by the approval seam (§9).
    pub fn escalate(reason: impl Into<String>) -> Self {
        Self {
            verdict: InputHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                approval: Some(JsonObject::new()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that proceeds with a replacement `input` target.
    pub fn transform_input(input: Input) -> Self {
        Self {
            verdict: InputHookResponseVerdict::Transform(Box::new(InputTransformVerdict {
                reason: None,
                message: None,
                warnings: None,
                evidence: None,
                result_labels: None,
                transform: InputHookTransform {
                    input,
                    additional: BTreeMap::new(),
                },
                additional: BTreeMap::new(),
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        match &mut self.verdict {
            InputHookResponseVerdict::Allow(verdict) => {
                verdict.message = Some(message.into());
            }
            InputHookResponseVerdict::Deny(verdict) => {
                verdict.message = Some(message.into());
            }
            InputHookResponseVerdict::Transform(verdict) => {
                verdict.message = Some(message.into());
            }
        }
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        match &mut self.verdict {
            InputHookResponseVerdict::Allow(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            InputHookResponseVerdict::Deny(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            InputHookResponseVerdict::Transform(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
        }
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        match &mut self.verdict {
            InputHookResponseVerdict::Allow(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            InputHookResponseVerdict::Deny(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            InputHookResponseVerdict::Transform(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
        }
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        match &mut self.verdict {
            InputHookResponseVerdict::Allow(verdict) => {
                verdict.evidence = Some(evidence);
            }
            InputHookResponseVerdict::Deny(verdict) => {
                verdict.evidence = Some(evidence);
            }
            InputHookResponseVerdict::Transform(verdict) => {
                verdict.evidence = Some(evidence);
            }
        }
        self
    }

    /// Attaches approver-facing metadata when this response carries a `Deny` verdict;
    /// leaves non-deny verdicts unchanged.
    pub fn with_approval(mut self, approval: JsonObject) -> Self {
        if let InputHookResponseVerdict::Deny(verdict) = &mut self.verdict {
            verdict.approval = Some(approval);
        }
        self
    }

    pub fn with_extension(
        mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Self, WireError> {
        self.extensions
            .get_or_insert_with(Extensions::new)
            .insert(key, value)?;
        Ok(self)
    }
}

impl PreModelHookResponse {
    /// Creates a response that allows the action.
    pub fn allow() -> Self {
        Self {
            verdict: PreModelHookResponseVerdict::Allow(Box::default()),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action.
    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            verdict: PreModelHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action as liftable by the approval seam (§9).
    pub fn escalate(reason: impl Into<String>) -> Self {
        Self {
            verdict: PreModelHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                approval: Some(JsonObject::new()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that proceeds with a replacement `messages` target.
    pub fn transform_messages(messages: Vec<Message>) -> Self {
        Self {
            verdict: PreModelHookResponseVerdict::Transform(Box::new(PreModelTransformVerdict {
                reason: None,
                message: None,
                warnings: None,
                evidence: None,
                result_labels: None,
                transform: PreModelHookTransform {
                    messages,
                    additional: BTreeMap::new(),
                },
                additional: BTreeMap::new(),
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        match &mut self.verdict {
            PreModelHookResponseVerdict::Allow(verdict) => {
                verdict.message = Some(message.into());
            }
            PreModelHookResponseVerdict::Deny(verdict) => {
                verdict.message = Some(message.into());
            }
            PreModelHookResponseVerdict::Transform(verdict) => {
                verdict.message = Some(message.into());
            }
        }
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        match &mut self.verdict {
            PreModelHookResponseVerdict::Allow(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            PreModelHookResponseVerdict::Deny(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            PreModelHookResponseVerdict::Transform(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
        }
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        match &mut self.verdict {
            PreModelHookResponseVerdict::Allow(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            PreModelHookResponseVerdict::Deny(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            PreModelHookResponseVerdict::Transform(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
        }
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        match &mut self.verdict {
            PreModelHookResponseVerdict::Allow(verdict) => {
                verdict.evidence = Some(evidence);
            }
            PreModelHookResponseVerdict::Deny(verdict) => {
                verdict.evidence = Some(evidence);
            }
            PreModelHookResponseVerdict::Transform(verdict) => {
                verdict.evidence = Some(evidence);
            }
        }
        self
    }

    /// Attaches approver-facing metadata when this response carries a `Deny` verdict;
    /// leaves non-deny verdicts unchanged.
    pub fn with_approval(mut self, approval: JsonObject) -> Self {
        if let PreModelHookResponseVerdict::Deny(verdict) = &mut self.verdict {
            verdict.approval = Some(approval);
        }
        self
    }

    pub fn with_extension(
        mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Self, WireError> {
        self.extensions
            .get_or_insert_with(Extensions::new)
            .insert(key, value)?;
        Ok(self)
    }
}

impl PostModelHookResponse {
    /// Creates a response that allows the action.
    pub fn allow() -> Self {
        Self {
            verdict: PostModelHookResponseVerdict::Allow(Box::default()),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action.
    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            verdict: PostModelHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action as liftable by the approval seam (§9).
    pub fn escalate(reason: impl Into<String>) -> Self {
        Self {
            verdict: PostModelHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                approval: Some(JsonObject::new()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that proceeds with a replacement `response` target.
    pub fn transform_response(response: Response) -> Self {
        Self {
            verdict: PostModelHookResponseVerdict::Transform(Box::new(PostModelTransformVerdict {
                reason: None,
                message: None,
                warnings: None,
                evidence: None,
                result_labels: None,
                transform: PostModelHookTransform {
                    response,
                    additional: BTreeMap::new(),
                },
                additional: BTreeMap::new(),
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        match &mut self.verdict {
            PostModelHookResponseVerdict::Allow(verdict) => {
                verdict.message = Some(message.into());
            }
            PostModelHookResponseVerdict::Deny(verdict) => {
                verdict.message = Some(message.into());
            }
            PostModelHookResponseVerdict::Transform(verdict) => {
                verdict.message = Some(message.into());
            }
        }
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        match &mut self.verdict {
            PostModelHookResponseVerdict::Allow(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            PostModelHookResponseVerdict::Deny(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            PostModelHookResponseVerdict::Transform(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
        }
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        match &mut self.verdict {
            PostModelHookResponseVerdict::Allow(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            PostModelHookResponseVerdict::Deny(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            PostModelHookResponseVerdict::Transform(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
        }
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        match &mut self.verdict {
            PostModelHookResponseVerdict::Allow(verdict) => {
                verdict.evidence = Some(evidence);
            }
            PostModelHookResponseVerdict::Deny(verdict) => {
                verdict.evidence = Some(evidence);
            }
            PostModelHookResponseVerdict::Transform(verdict) => {
                verdict.evidence = Some(evidence);
            }
        }
        self
    }

    /// Attaches approver-facing metadata when this response carries a `Deny` verdict;
    /// leaves non-deny verdicts unchanged.
    pub fn with_approval(mut self, approval: JsonObject) -> Self {
        if let PostModelHookResponseVerdict::Deny(verdict) = &mut self.verdict {
            verdict.approval = Some(approval);
        }
        self
    }

    pub fn with_extension(
        mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Self, WireError> {
        self.extensions
            .get_or_insert_with(Extensions::new)
            .insert(key, value)?;
        Ok(self)
    }
}

impl PreToolHookResponse {
    /// Creates a response that allows the action.
    pub fn allow() -> Self {
        Self {
            verdict: PreToolHookResponseVerdict::Allow(Box::default()),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action.
    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            verdict: PreToolHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action as liftable by the approval seam (§9).
    pub fn escalate(reason: impl Into<String>) -> Self {
        Self {
            verdict: PreToolHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                approval: Some(JsonObject::new()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that proceeds with a replacement `args` target.
    pub fn transform_args(args: JsonObject) -> Self {
        Self {
            verdict: PreToolHookResponseVerdict::Transform(Box::new(PreToolTransformVerdict {
                reason: None,
                message: None,
                warnings: None,
                evidence: None,
                result_labels: None,
                transform: PreToolHookTransform {
                    args,
                    additional: BTreeMap::new(),
                },
                additional: BTreeMap::new(),
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        match &mut self.verdict {
            PreToolHookResponseVerdict::Allow(verdict) => {
                verdict.message = Some(message.into());
            }
            PreToolHookResponseVerdict::Deny(verdict) => {
                verdict.message = Some(message.into());
            }
            PreToolHookResponseVerdict::Transform(verdict) => {
                verdict.message = Some(message.into());
            }
        }
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        match &mut self.verdict {
            PreToolHookResponseVerdict::Allow(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            PreToolHookResponseVerdict::Deny(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            PreToolHookResponseVerdict::Transform(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
        }
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        match &mut self.verdict {
            PreToolHookResponseVerdict::Allow(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            PreToolHookResponseVerdict::Deny(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            PreToolHookResponseVerdict::Transform(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
        }
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        match &mut self.verdict {
            PreToolHookResponseVerdict::Allow(verdict) => {
                verdict.evidence = Some(evidence);
            }
            PreToolHookResponseVerdict::Deny(verdict) => {
                verdict.evidence = Some(evidence);
            }
            PreToolHookResponseVerdict::Transform(verdict) => {
                verdict.evidence = Some(evidence);
            }
        }
        self
    }

    /// Attaches approver-facing metadata when this response carries a `Deny` verdict;
    /// leaves non-deny verdicts unchanged.
    pub fn with_approval(mut self, approval: JsonObject) -> Self {
        if let PreToolHookResponseVerdict::Deny(verdict) = &mut self.verdict {
            verdict.approval = Some(approval);
        }
        self
    }

    pub fn with_extension(
        mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Self, WireError> {
        self.extensions
            .get_or_insert_with(Extensions::new)
            .insert(key, value)?;
        Ok(self)
    }
}

impl PostToolHookResponse {
    /// Creates a response that allows the action.
    pub fn allow() -> Self {
        Self {
            verdict: PostToolHookResponseVerdict::Allow(Box::default()),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action.
    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            verdict: PostToolHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action as liftable by the approval seam (§9).
    pub fn escalate(reason: impl Into<String>) -> Self {
        Self {
            verdict: PostToolHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                approval: Some(JsonObject::new()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that proceeds with a replacement `value` target.
    pub fn transform_value(value: Json) -> Self {
        Self {
            verdict: PostToolHookResponseVerdict::Transform(Box::new(PostToolTransformVerdict {
                reason: None,
                message: None,
                warnings: None,
                evidence: None,
                result_labels: None,
                transform: PostToolHookTransform {
                    value,
                    additional: BTreeMap::new(),
                },
                additional: BTreeMap::new(),
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        match &mut self.verdict {
            PostToolHookResponseVerdict::Allow(verdict) => {
                verdict.message = Some(message.into());
            }
            PostToolHookResponseVerdict::Deny(verdict) => {
                verdict.message = Some(message.into());
            }
            PostToolHookResponseVerdict::Transform(verdict) => {
                verdict.message = Some(message.into());
            }
        }
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        match &mut self.verdict {
            PostToolHookResponseVerdict::Allow(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            PostToolHookResponseVerdict::Deny(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            PostToolHookResponseVerdict::Transform(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
        }
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        match &mut self.verdict {
            PostToolHookResponseVerdict::Allow(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            PostToolHookResponseVerdict::Deny(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            PostToolHookResponseVerdict::Transform(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
        }
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        match &mut self.verdict {
            PostToolHookResponseVerdict::Allow(verdict) => {
                verdict.evidence = Some(evidence);
            }
            PostToolHookResponseVerdict::Deny(verdict) => {
                verdict.evidence = Some(evidence);
            }
            PostToolHookResponseVerdict::Transform(verdict) => {
                verdict.evidence = Some(evidence);
            }
        }
        self
    }

    /// Attaches approver-facing metadata when this response carries a `Deny` verdict;
    /// leaves non-deny verdicts unchanged.
    pub fn with_approval(mut self, approval: JsonObject) -> Self {
        if let PostToolHookResponseVerdict::Deny(verdict) = &mut self.verdict {
            verdict.approval = Some(approval);
        }
        self
    }

    pub fn with_extension(
        mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Self, WireError> {
        self.extensions
            .get_or_insert_with(Extensions::new)
            .insert(key, value)?;
        Ok(self)
    }
}

impl OutputHookResponse {
    /// Creates a response that allows the action.
    pub fn allow() -> Self {
        Self {
            verdict: OutputHookResponseVerdict::Allow(Box::default()),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action.
    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            verdict: OutputHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action as liftable by the approval seam (§9).
    pub fn escalate(reason: impl Into<String>) -> Self {
        Self {
            verdict: OutputHookResponseVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                approval: Some(JsonObject::new()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that proceeds with a replacement `output` target.
    pub fn transform_output(output: Output) -> Self {
        Self {
            verdict: OutputHookResponseVerdict::Transform(Box::new(OutputTransformVerdict {
                reason: None,
                message: None,
                warnings: None,
                evidence: None,
                result_labels: None,
                transform: OutputHookTransform {
                    output,
                    additional: BTreeMap::new(),
                },
                additional: BTreeMap::new(),
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        match &mut self.verdict {
            OutputHookResponseVerdict::Allow(verdict) => {
                verdict.message = Some(message.into());
            }
            OutputHookResponseVerdict::Deny(verdict) => {
                verdict.message = Some(message.into());
            }
            OutputHookResponseVerdict::Transform(verdict) => {
                verdict.message = Some(message.into());
            }
        }
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        match &mut self.verdict {
            OutputHookResponseVerdict::Allow(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            OutputHookResponseVerdict::Deny(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            OutputHookResponseVerdict::Transform(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
        }
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        match &mut self.verdict {
            OutputHookResponseVerdict::Allow(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            OutputHookResponseVerdict::Deny(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            OutputHookResponseVerdict::Transform(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
        }
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        match &mut self.verdict {
            OutputHookResponseVerdict::Allow(verdict) => {
                verdict.evidence = Some(evidence);
            }
            OutputHookResponseVerdict::Deny(verdict) => {
                verdict.evidence = Some(evidence);
            }
            OutputHookResponseVerdict::Transform(verdict) => {
                verdict.evidence = Some(evidence);
            }
        }
        self
    }

    /// Attaches approver-facing metadata when this response carries a `Deny` verdict;
    /// leaves non-deny verdicts unchanged.
    pub fn with_approval(mut self, approval: JsonObject) -> Self {
        if let OutputHookResponseVerdict::Deny(verdict) = &mut self.verdict {
            verdict.approval = Some(approval);
        }
        self
    }

    pub fn with_extension(
        mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Self, WireError> {
        self.extensions
            .get_or_insert_with(Extensions::new)
            .insert(key, value)?;
        Ok(self)
    }
}

impl AgentShutdownHookResponse {
    /// Creates a response that allows the action.
    pub fn allow() -> Self {
        Self {
            verdict: NonTransformVerdict::Allow(Box::default()),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    /// Creates a response that denies the action.
    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            verdict: NonTransformVerdict::Deny(Box::new(DenyVerdict {
                reason: Some(reason.into()),
                ..DenyVerdict::default()
            })),
            extensions: None,
            additional: BTreeMap::new(),
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        match &mut self.verdict {
            NonTransformVerdict::Allow(verdict) => {
                verdict.message = Some(message.into());
            }
            NonTransformVerdict::Deny(verdict) => {
                verdict.message = Some(message.into());
            }
        }
        self
    }

    pub fn with_warning(mut self, warning: Warning) -> Self {
        match &mut self.verdict {
            NonTransformVerdict::Allow(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
            NonTransformVerdict::Deny(verdict) => {
                verdict.warnings.get_or_insert_with(Vec::new).push(warning);
            }
        }
        self
    }

    pub fn with_result_label(mut self, label: impl Into<String>) -> Self {
        match &mut self.verdict {
            NonTransformVerdict::Allow(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
            NonTransformVerdict::Deny(verdict) => {
                verdict
                    .result_labels
                    .get_or_insert_with(Vec::new)
                    .push(label.into());
            }
        }
        self
    }

    pub fn with_evidence(mut self, evidence: Evidence) -> Self {
        match &mut self.verdict {
            NonTransformVerdict::Allow(verdict) => {
                verdict.evidence = Some(evidence);
            }
            NonTransformVerdict::Deny(verdict) => {
                verdict.evidence = Some(evidence);
            }
        }
        self
    }

    pub fn with_extension(
        mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Self, WireError> {
        self.extensions
            .get_or_insert_with(Extensions::new)
            .insert(key, value)?;
        Ok(self)
    }
}

impl ApprovalRequest {
    /// Creates an approval resolution lifting the deny, echoing `context_identity` (§9).
    pub fn approve(&self) -> ApprovalResolution {
        self.approve_with(AllowVerdict::default())
    }

    /// Creates an approval resolution with a custom `AllowVerdict`, echoing `context_identity` (§9).
    pub fn approve_with(&self, verdict: AllowVerdict) -> ApprovalResolution {
        ApprovalResolution::Approve(Box::new(ApproveResolution {
            context_identity: self.context_identity.clone(),
            verdict,
            additional: BTreeMap::new(),
        }))
    }

    /// Creates a rejection resolution upholding the deny, echoing `context_identity` (§9).
    pub fn reject(&self, reason: impl Into<String>) -> ApprovalResolution {
        self.reject_with(DenyVerdict {
            reason: Some(reason.into()),
            ..DenyVerdict::default()
        })
    }

    /// Creates a rejection resolution with a custom `DenyVerdict`, echoing `context_identity` (§9).
    pub fn reject_with(&self, verdict: DenyVerdict) -> ApprovalResolution {
        ApprovalResolution::Reject(Box::new(RejectResolution {
            context_identity: self.context_identity.clone(),
            verdict,
            additional: BTreeMap::new(),
        }))
    }

    /// Creates an unresolved resolution when no approval decision was reached, echoing `context_identity` (§9).
    pub fn unresolved(&self) -> ApprovalResolution {
        ApprovalResolution::Unresolved(Box::new(UnresolvedResolution {
            context_identity: self.context_identity.clone(),
            additional: BTreeMap::new(),
        }))
    }
}
