//! Offline fixtures: no HTTP client or real OS credentials are invoked here.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use craft_ai_images::{Format, ImageError, ImageOutput, ImageRequest, ImageTransport, SecretString, Usage};
use serde_json::json;

use super::*;
use credentials::{CredentialBackend, Credentials};

#[derive(Default)]
struct Vault {
    value: Mutex<Option<SecretString>>,
    fail: AtomicBool,
}

impl CredentialBackend for Vault {
    fn read(&self) -> Result<Option<SecretString>, String> {
        if self.fail.load(Ordering::Relaxed) {
            return Err("unavailable".into());
        }
        Ok(self.value.lock().unwrap().clone())
    }
    fn write(&self, value: &SecretString) -> Result<(), String> {
        if self.fail.load(Ordering::Relaxed) {
            return Err("unavailable".into());
        }
        *self.value.lock().unwrap() = Some(value.clone());
        Ok(())
    }
    fn remove(&self) -> Result<(), String> {
        if self.fail.load(Ordering::Relaxed) {
            return Err("unavailable".into());
        }
        *self.value.lock().unwrap() = None;
        Ok(())
    }
}

#[test]
fn credentials_use_memory_on_store_failure_and_failed_deletion_does_not_reload() {
    let backend = Arc::new(Vault::default());
    let mut vault = Credentials::with_backend(backend.clone());
    vault.set(SecretString::new("synthetic-key-never-valid"), true).unwrap();
    let mut reopened = Credentials::with_backend(backend.clone());
    assert_eq!(reopened.key().unwrap().expose(), "synthetic-key-never-valid");
    backend.fail.store(true, Ordering::Relaxed);
    assert!(reopened.clear().is_err());
    backend.fail.store(false, Ordering::Relaxed);
    assert!(reopened.key().is_err(), "a deletion error must not silently reload the remaining stored key");
    backend.fail.store(true, Ordering::Relaxed);
    let message = vault.set(SecretString::new("replacement-fixture-key"), true).unwrap();
    assert!(message.contains("memory"));
    assert_eq!(vault.key().unwrap().expose(), "replacement-fixture-key");
    assert!(!format!("{:?}", vault.key().unwrap()).contains("replacement-fixture-key"));
}

const ART: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'><path fill='#000' d='M2 2h15v15z'/></svg>";

struct Transport {
    calls: AtomicU64,
    output: Vec<u8>,
    fail: bool,
    cancel_after_first: bool,
}

impl ImageTransport for Transport {
    fn models(&self, _: &SecretString) -> Result<Vec<String>, ImageError> {
        Ok(vec![OPENAI_MODELS[0].to_string()])
    }
    fn send(&self, _: &SecretString, request: &ImageRequest, canceled: &AtomicBool) -> Result<ImageOutput, ImageError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        assert_eq!(request.format, Format::Svg);
        if self.fail {
            return Err(ImageError::Forbidden);
        }
        if self.cancel_after_first {
            canceled.store(true, Ordering::Relaxed);
        }
        Ok(ImageOutput { bytes: self.output.clone(), format: Format::Svg, usage: Some(Usage { total_tokens: Some(7), ..Default::default() }) })
    }
}

fn provider(transport: Arc<Transport>) -> OpenAiGenerator {
    let mut vault = Credentials::with_backend(Arc::new(Vault::default()));
    vault.set(SecretString::new("synthetic-provider-key"), false).unwrap();
    OpenAiGenerator { transport, credentials: Arc::new(Mutex::new(vault)) }
}

#[test]
fn canceled_or_rejected_variants_never_retry_or_fall_back_and_keep_reported_usage() {
    let options = Options { prompt: "An original leaf symbol".into(), proposals: 3, ..Default::default() };
    let transport = Arc::new(Transport { calls: AtomicU64::new(0), output: ART.to_vec(), fail: false, cancel_after_first: true });
    let usage = Mutex::new(Vec::new());
    let result = provider(transport.clone()).generate(&options, None, &AtomicBool::new(false), &|_, _| {}, &|u| usage.lock().unwrap().push(u));
    assert!(result.is_err());
    assert_eq!(transport.calls.load(Ordering::Relaxed), 1, "cancellation prevents later paid variants");
    assert!(!usage.lock().unwrap().is_empty(), "reported usage remains available even when a canceled result is discarded");
    let transport = Arc::new(Transport { calls: AtomicU64::new(0), output: Vec::new(), fail: true, cancel_after_first: false });
    assert!(provider(transport.clone()).generate(&options, None, &AtomicBool::new(false), &|_, _| {}, &|_| {}).is_err());
    assert_eq!(transport.calls.load(Ordering::Relaxed), 1, "a rejected SVG request does not retry as PNG");
}

#[test]
fn a_canceled_worker_blocks_replacement_until_its_response_is_discarded() {
    let mut state = runtime::State::default();
    let (sender, receiver) = std::sync::mpsc::channel();
    state.worker = Some(runtime::Worker {
        receiver,
        stop: Arc::new(AtomicBool::new(false)),
        progress: Arc::new([AtomicU64::new(0), AtomicU64::new(1)]),
        usage: Arc::new(Mutex::new(Vec::new())),
    });
    state.cancel();
    assert!(state.snapshot()["busy"].as_bool().unwrap());
    sender
        .send(runtime::Finished::Art(Ok(Generated { artwork: vec![svg::validate(ART, &Options::default()).unwrap()], usage: Vec::new() })))
        .ok()
        .unwrap();
    state.poll();
    assert!(state.worker.is_none() && state.artwork.is_empty());
    assert_eq!(state.state, "canceled", "a late successful response cannot restore canceled results");
}

#[test]
fn inserting_reviewed_art_preserves_original_objects_clipboard_and_undo_redo() {
    let mut s = crate::Session::new();
    s.execute("file.new", &json!({"width":100,"height":100})).unwrap();
    s.execute("shape.rectangle", &json!({"x":2,"y":2,"width":5,"height":5})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    let original = s.doc().unwrap().doc.clone();
    let clipboard = s.clipboard.svg();
    s.ai_vector.document = Some(s.doc().unwrap().uid);
    s.ai_vector.job = 1;
    s.ai_vector.state = "done";
    s.ai_vector.artwork = vec![svg::validate(ART, &Options::default()).unwrap()];
    let result = s.execute("aiVector.insert", &json!({"job":1,"index":0})).unwrap();
    assert!(!result["ids"].as_array().unwrap().is_empty());
    assert_eq!(s.clipboard.svg(), clipboard, "insertion must not replace the user's clipboard");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(vectorcraft_svg::export(&s.doc().unwrap().doc, &Default::default()), vectorcraft_svg::export(&original, &Default::default()));
    s.execute("edit.redo", &json!({})).unwrap();
    for id in result["ids"].as_array().unwrap().iter().filter_map(serde_json::Value::as_u64) {
        assert!(s.doc().unwrap().doc.node(vectorcraft_doc::NodeId(id)).is_some());
    }
    assert!(s.execute("aiVector.insert", &json!({"job":2,"index":0})).is_err(), "a replaced job is refused");
}

#[test]
fn faithful_monochrome_trace_makes_paths_without_changing_source_bytes() {
    let raster =
        vectorcraft_trace::Raster::from_fn(24, 24, |x, y| if x > 5 && x < 18 && y > 5 && y < 18 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
    let bytes = raster.encode_png();
    let before = bytes.clone();
    let options = Options { faithful: true, monochrome_print: true, noise: 0, ..Default::default() };
    let result = faithful(&options, &bytes, &AtomicBool::new(false), &|_, _| {}).unwrap();
    assert_eq!(bytes, before);
    assert!(!result.artwork.is_empty() && result.artwork.iter().all(|a| a.document.images.is_empty() && a.report.solid_black_and_white));
}
