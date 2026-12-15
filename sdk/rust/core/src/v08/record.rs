// Copyright (c) Microsoft. All rights reserved.

use super::composition::Outcome;
use super::wire::{decode, Members, WireResult};
use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, MutexGuard};

const MAX_REENTRANT_SINK_DELIVERIES: usize = 16;

struct ActiveDelivery {
    emitter_addr: usize,
    pending: VecDeque<InterceptionRecord>,
    overflow: Option<RecordBuffer>,
}

thread_local! {
    static ACTIVE_DELIVERIES: RefCell<Vec<ActiveDelivery>> = const { RefCell::new(Vec::new()) };
}

struct DeliveryScope(usize);

enum DeliveryEntry {
    Outer(DeliveryScope),
    Queued,
    /// Thread-local storage is already torn down: bypass the sink and retain in
    /// the buffer directly without risking self-deadlock on `record_delivery`.
    TlsUnavailable,
}

impl DeliveryScope {
    /// Enters an outer delivery scope for `emitter_addr`, queues a same-thread
    /// re-entrant record up to [`MAX_REENTRANT_SINK_DELIVERIES`] (deferring any
    /// further burst records into a bounded `overflow` buffer so FIFO emission
    /// order is preserved), or falls back to [`DeliveryEntry::TlsUnavailable`]
    /// during thread teardown.
    fn enter_or_enqueue(
        emitter_addr: usize,
        record: &InterceptionRecord,
        buffer_limit: Option<Option<u64>>,
    ) -> DeliveryEntry {
        match ACTIVE_DELIVERIES.try_with(|active| {
            let mut active = active.borrow_mut();
            if let Some(entry) = active
                .iter_mut()
                .rev()
                .find(|e| e.emitter_addr == emitter_addr)
            {
                if entry.overflow.is_none() && entry.pending.len() < MAX_REENTRANT_SINK_DELIVERIES {
                    entry.pending.push_back(record.clone());
                } else if let Some(limit) = buffer_limit {
                    entry
                        .overflow
                        .get_or_insert_with(|| RecordBuffer::new(limit))
                        .push(record.clone());
                }
                DeliveryEntry::Queued
            } else {
                active.push(ActiveDelivery {
                    emitter_addr,
                    pending: VecDeque::new(),
                    overflow: None,
                });
                DeliveryEntry::Outer(Self(emitter_addr))
            }
        }) {
            Ok(entry) => entry,
            Err(_) => DeliveryEntry::TlsUnavailable,
        }
    }

    fn pop_pending(&self) -> Option<InterceptionRecord> {
        ACTIVE_DELIVERIES
            .try_with(|active| {
                let mut active = active.borrow_mut();
                active
                    .iter_mut()
                    .rev()
                    .find(|e| e.emitter_addr == self.0)
                    .and_then(|e| e.pending.pop_front())
            })
            .ok()
            .flatten()
    }

    fn take_overflow(&self) -> Option<RecordBuffer> {
        ACTIVE_DELIVERIES
            .try_with(|active| {
                let mut active = active.borrow_mut();
                active
                    .iter_mut()
                    .rev()
                    .find(|e| e.emitter_addr == self.0)
                    .and_then(|e| e.overflow.take())
            })
            .ok()
            .flatten()
    }
}

impl Drop for DeliveryScope {
    fn drop(&mut self) {
        let _ = ACTIVE_DELIVERIES.try_with(|active| {
            let mut active = active.borrow_mut();
            if let Some(pos) = active.iter().rposition(|e| e.emitter_addr == self.0) {
                active.remove(pos);
            }
        });
    }
}

pub(super) struct RecordBuffer {
    records: VecDeque<InterceptionRecord>,
    max_buffered: Option<u64>,
    dropped: u64,
}

impl RecordBuffer {
    pub(super) fn new(max_buffered: Option<u64>) -> Self {
        // Never preallocate `max_buffered` (it may be up to 2^53 - 1).
        Self {
            records: VecDeque::new(),
            max_buffered,
            dropped: 0,
        }
    }

    fn push(&mut self, record: InterceptionRecord) {
        if let Some(limit) = self.max_buffered {
            while (self.records.len() as u64) >= limit {
                self.records.pop_front();
                self.dropped = self.dropped.saturating_add(1);
            }
        }
        self.records.push_back(record);
    }
}

fn truncate(message: &str) -> String {
    if message.len() <= 256 {
        return message.into();
    }
    let mut end = 256 - '…'.len_utf8();
    while !message.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &message[..end])
}

fn project(v: &HookVerdict) -> VerdictProjection {
    VerdictProjection {
        decision: v.decision.clone(),
        reason: v.reason.clone(),
        message: v.message.as_deref().map(truncate),
        warnings: (!v.warnings.is_empty()).then(|| {
            v.warnings
                .iter()
                .map(|w| WarningProjection {
                    reason: w.reason.clone(),
                    message: w.message.as_deref().map(truncate),
                    additional: Members::new(),
                })
                .collect()
        }),
        evidence: v.evidence.as_ref().map(|e| Evidence {
            artefact: e.artefact.clone(),
            verification_pointers: e.verification_pointers.clone(),
            additional: Members::new(),
        }),
        result_labels: (!v.result_labels.is_empty()).then(|| v.result_labels.clone()),
        approval: v.is_liftable.then(|| ApprovalPresence {
            additional: Members::new(),
        }),
        additional: Members::new(),
    }
}

fn swallow_unwind(f: impl FnOnce()) {
    if let Err(payload) = catch_unwind(AssertUnwindSafe(f)) {
        // Free ordinary panic payloads; only forget a nested panic whose own `Drop` panics.
        if let Err(nested) = catch_unwind(AssertUnwindSafe(move || drop(payload))) {
            std::mem::forget(nested);
        }
    }
}

fn is_valid_w3c_hex_id(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        && value.bytes().any(|b| b != b'0')
}

impl HookEmitter {
    pub(super) fn record(
        &self,
        point: OpenInterceptionPoint,
        fields: &Members,
        outcome: &Outcome,
        input_identity: Option<String>,
        enforced_identity: Option<String>,
        registered: usize,
    ) -> InterceptionRecord {
        let profile = &self.config.profile;
        let trace = fields
            .get("trace")
            .and_then(|j| decode::<Members>(j).ok())
            .and_then(|m| {
                let trace_id = m
                    .get("trace_id")
                    .and_then(|j| decode::<String>(j).ok())
                    .filter(|s| is_valid_w3c_hex_id(s, 32));
                let span_id = m
                    .get("span_id")
                    .and_then(|j| decode::<String>(j).ok())
                    .filter(|s| is_valid_w3c_hex_id(s, 16));
                (trace_id.is_some() || span_id.is_some()).then(|| Trace {
                    trace_id,
                    span_id,
                    additional: Members::new(),
                })
            });
        let record = InterceptionRecord {
            interception_point: point,
            mode: self.config.mode.clone(),
            verdict: project(&outcome.verdict),
            input_identity,
            enforced_identity,
            identity_provider: self.provider_name.clone(),
            timestamp: fields
                .get("timestamp")
                .and_then(|j| decode::<String>(j).ok())
                .filter(|s| is_valid_rfc3339_datetime(s)),
            trace,
            decided_by: Some(outcome.decided_by.map(|i| i as u64)),
            composition: InterceptionRecordComposition {
                profile: profile.clone(),
                on_approval: (*profile == CompositionProfile::SequentialFirstDeny)
                    .then(|| self.config.on_approval.clone()),
                on_disagreement: (*profile == CompositionProfile::ParallelUnanimous)
                    .then(|| self.config.conflict.clone()),
                on_transform_conflict: (*profile == CompositionProfile::ParallelStrictest)
                    .then(|| self.config.conflict.clone()),
                additional: Members::new(),
            },
            verdicts: (*profile != CompositionProfile::SequentialFirstDeny
                || !outcome.slots.is_empty())
            .then(|| outcome.slots.clone()),
            fold_truncated: outcome.truncated,
            resolved_by: outcome.resolved_by.clone(),
            interceptors_registered: registered as u64,
            additional: Members::new(),
        };
        // Serialize sink delivery + buffer retention across concurrent emissions
        // without holding `record_sink` or `record_buffer` across the callback.
        // Same-thread re-entrant records (e.g., a sink calling `record_host_failure`)
        // are queued and drained FIFO by the outermost call after its sink returns,
        // preventing self-deadlock, unbounded recursion, and order inversion.
        // Any in-flight `Arc<Sink>` handles are dropped *after* buffer retention
        // and *outside* the delivery lock inside `catch_unwind`.
        let emitter_addr = self as *const Self as usize;
        let scope = match DeliveryScope::enter_or_enqueue(
            emitter_addr,
            &record,
            self.config.record_buffer_limit,
        ) {
            DeliveryEntry::Outer(scope) => scope,
            DeliveryEntry::Queued => return record,
            DeliveryEntry::TlsUnavailable => {
                if let Some(mut buffer) = self.record_buffer() {
                    buffer.push(record.clone());
                }
                return record;
            }
        };
        let mut used_sinks = Vec::new();
        {
            let _delivery = self
                .record_delivery
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let mut current = record.clone();
            let mut sink_deliveries = 0usize;
            loop {
                if sink_deliveries <= MAX_REENTRANT_SINK_DELIVERIES {
                    let sink = self
                        .record_sink
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .as_ref()
                        .cloned();
                    if let Some(sink) = sink {
                        swallow_unwind(|| {
                            let _ = sink(&current);
                        });
                        used_sinks.push(sink);
                    }
                    sink_deliveries += 1;
                }
                if let Some(mut buffer) = self.record_buffer() {
                    buffer.push(current);
                }
                match scope.pop_pending() {
                    Some(next) => current = next,
                    None => break,
                }
            }
            if let Some(overflow) = scope.take_overflow() {
                if let Some(mut buffer) = self.record_buffer() {
                    buffer.dropped = buffer.dropped.saturating_add(overflow.dropped);
                    for item in overflow.records {
                        buffer.push(item);
                    }
                }
            }
        }
        drop(scope);
        for sink in used_sinks {
            swallow_unwind(|| drop(sink));
        }
        record
    }

    fn record_buffer(&self) -> Option<MutexGuard<'_, RecordBuffer>> {
        self.record_buffer
            .as_ref()
            .map(|buffer| buffer.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Configured finite limit. Returns `None` for disabled or unbounded retention.
    pub fn max_buffered_records(&self) -> Option<u64> {
        self.record_buffer().and_then(|buffer| buffer.max_buffered)
    }

    /// Snapshot of currently buffered interception records in emission order.
    pub fn buffered_records(&self) -> Vec<InterceptionRecord> {
        self.record_buffer()
            .map(|buffer| buffer.records.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Drains and returns all currently buffered interception records (§7.7.7).
    pub fn drain_buffered_records(&self) -> Vec<InterceptionRecord> {
        self.record_buffer()
            .map(|mut buffer| buffer.records.drain(..).collect())
            .unwrap_or_default()
    }

    /// Number of oldest buffered records evicted due to `max_buffered` cap.
    pub fn dropped_records(&self) -> u64 {
        self.record_buffer().map_or(0, |buffer| buffer.dropped)
    }

    /// Replaces the record delivery sink (allowed even on a sealed emitter, §7.7.7).
    ///
    /// Sinks run synchronously, one record at a time per emitter, in buffer
    /// retention order. Waiting for an in-flight sink blocks the calling thread
    /// (including async runtime workers), so keep callbacks fast and non-blocking
    /// (offload slow I/O via `try_send`) and never wait on another thread or lock
    /// held by code that emits or records on this emitter. Same-thread re-entrant
    /// records are queued FIFO up to 16 re-entrant sink calls per emission;
    /// overflow and thread-teardown records skip the sink and are retained when
    /// buffering is enabled. Sink errors and panics are contained; any replaced
    /// sink is dropped outside the sink lock.
    pub fn set_record_sink(
        &self,
        sink: impl Fn(&InterceptionRecord) -> WireResult<()> + Send + Sync + 'static,
    ) {
        let old = self
            .record_sink
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .replace(Arc::new(sink));
        drop(old);
    }

    /// Removes the record delivery sink (allowed even on a sealed emitter, §7.7.7).
    ///
    /// Any previous sink is dropped after releasing the sink lock.
    pub fn clear_record_sink(&self) {
        let old = self
            .record_sink
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        drop(old);
    }
}
