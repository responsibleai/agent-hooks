// Copyright (c) Microsoft. All rights reserved.

use crate::Result;
use agent_hooks::v08::*;
use serde_json::{value::RawValue, Value};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) type Loaded = std::result::Result<HookEmitter, DeclarationError>;

struct DocumentFile(PathBuf);
impl DocumentFile {
    fn create(text: &str) -> std::io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "agent-hooks-ctk-{}-{}.json",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                result => {
                    let mut file = result?;
                    let guard = Self(path);
                    file.write_all(text.as_bytes())?;
                    return Ok(guard);
                }
            }
        }
    }
}
impl Drop for DocumentFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn equivalent(a: &Loaded, b: &Loaded) -> bool {
    match (a, b) {
        (Ok(a), Ok(b)) => {
            a.declaration().unwrap().canonical_json() == b.declaration().unwrap().canonical_json()
        }
        (Err(a), Err(b)) => a.code == b.code,
        _ => false,
    }
}

fn typed(raw: &RawValue, json: &Loaded) -> Result<Option<HostDeclaration>> {
    let error = match serde_json::from_str(raw.get()) {
        Ok(d) => return Ok(Some(d)),
        Err(e) => e,
    };
    let mut document = Json::from_raw_str(raw.get())?.to_value()?;
    // The Rust model encodes `spec` as a literal, not a writable field. Only
    // waive this path when fixing that one field makes the whole document typed.
    if document.get("spec").and_then(Value::as_str) != Some(SPEC_VERSION)
        && matches!(json, Err(e) if e.code == DeclarationErrorCode::SpecUnsupported)
    {
        document["spec"] = SPEC_VERSION.into();
        serde_json::from_str::<HostDeclaration>(&serde_json::to_string(&document)?)?;
        return Ok(None);
    }
    // max_buffered is representable as a u64 even when the generated wire
    // decoder rejects its range. Construct that exact typed value and exercise
    // the typed loader too; a wire decode failure is NOT a successful proof.
    if let Some(slot) = document.pointer_mut("/configuration/records/max_buffered") {
        if let Some(n) = slot
            .as_u64()
            .filter(|n| !(1..=MAX_SAFE_INTEGER).contains(n))
        {
            *slot = Value::Null;
            let mut d: HostDeclaration = serde_json::from_str(&serde_json::to_string(&document)?)?;
            d.configuration
                .as_mut()
                .unwrap()
                .records
                .as_mut()
                .unwrap()
                .max_buffered = Some(Some(n));
            return Ok(Some(d));
        }
    }
    Err(format!("typed declaration unexpectedly failed to deserialize: {error}").into())
}

pub(crate) fn load_paths(
    raw: &RawValue,
    registry: &HostRegistry,
) -> Result<Vec<(&'static str, Loaded)>> {
    let json = HookEmitter::from_declaration_str(raw.get(), registry);
    let document = DocumentFile::create(raw.get())?;
    let file = HookEmitter::from_declaration_file(&document.0, registry);
    if !equivalent(&json, &file) {
        return Err("JSON/file declaration forms or refusal classes differ".into());
    }
    let typed = typed(raw, &json)?.map(|d| HookEmitter::from_declaration(&d, registry));
    let mut paths = vec![("JSON", json), ("file", file)];
    if let Some(typed) = typed {
        if !equivalent(&paths[0].1, &typed) {
            return Err("JSON/typed declaration forms or refusal classes differ".into());
        }
        paths.push(("typed", typed));
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn a_single_divergent_loader_fails_the_proof() {
        let doc = RawValue::from_string(
            r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"probe","kind":"ctk.probe"}]}"#.into(),
        )
        .unwrap();
        for (refuse_call, path) in [(2, "file"), (3, "typed")] {
            let calls = AtomicUsize::new(0);
            let registry = HostRegistry::for_conformance(HostSurface::buffered())
                .add_kind("ctk.probe", move |_| {
                    if calls.fetch_add(1, Ordering::SeqCst) + 1 == refuse_call {
                        Err(())
                    } else {
                        Ok(|_: RawHookCall| async { RawHookOutcome::Failed })
                    }
                })
                .unwrap();
            let err = load_paths(&doc, &registry).unwrap_err();
            assert!(err.to_string().contains(path), "{err}");
        }
    }
}
