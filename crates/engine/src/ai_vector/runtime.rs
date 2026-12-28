//! One bounded background request per session. Canceled workers remain tracked until they end.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

use craft_ai_images::Usage;
use serde_json::{Value, json};

use super::{Generated, Generator, credentials::Credentials, options::Options, svg::Artwork};

pub enum Finished {
    Art(Result<Generated, String>),
    Models(Result<Vec<String>, String>),
}

pub struct Worker {
    pub receiver: Receiver<Finished>,
    pub stop: Arc<AtomicBool>,
    pub progress: Arc<[AtomicU64; 2]>,
    pub usage: Arc<Mutex<Vec<Usage>>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Runtime-only; never serialized, put in document snapshots, or recorded as preferences.
pub struct State {
    pub credentials: Arc<Mutex<Credentials>>,
    pub generator: Option<Arc<dyn Generator>>,
    pub worker: Option<Worker>,
    pub job: u64,
    pub document: Option<u64>,
    pub source: Option<(vectorcraft_doc::NodeId, vectorcraft_doc::ImageObject, Arc<Vec<u8>>)>,
    pub state: &'static str,
    pub error: Option<String>,
    pub artwork: Vec<Artwork>,
    pub usage: Vec<Usage>,
    pub models: Vec<String>,
    pub models_checked: bool,
}

impl Default for State {
    fn default() -> Self {
        let credentials = Arc::new(Mutex::new(Credentials::default()));
        #[cfg(not(target_arch = "wasm32"))]
        let generator: Option<Arc<dyn Generator>> =
            Some(Arc::new(super::OpenAiGenerator { credentials: Arc::clone(&credentials), transport: Arc::new(craft_ai_images::OpenAiImages) }));
        #[cfg(target_arch = "wasm32")]
        let generator = None;
        Self {
            credentials,
            generator,
            worker: None,
            job: 0,
            document: None,
            source: None,
            state: "idle",
            error: None,
            artwork: Vec::new(),
            usage: Vec::new(),
            models: Vec::new(),
            models_checked: false,
        }
    }
}

impl State {
    pub fn poll(&mut self) {
        let Some(worker) = &self.worker else { return };
        let received = worker.receiver.try_recv();
        if matches!(received, Err(TryRecvError::Empty)) {
            return;
        }
        let canceled = worker.stop.load(Ordering::Relaxed);
        if let Ok(usage) = worker.usage.lock() {
            self.usage = usage.clone();
        }
        self.worker = None;
        if canceled {
            self.artwork.clear();
            self.state = "canceled";
            return;
        }
        match received {
            Ok(Finished::Art(Ok(result))) => {
                self.artwork = result.artwork;
                self.state = "done";
            }
            Ok(Finished::Models(Ok(models))) => {
                self.models = models;
                self.models_checked = true;
                self.state = "connected";
            }
            Ok(Finished::Art(Err(error)) | Finished::Models(Err(error))) => {
                self.error = Some(error);
                self.state = "failed";
            }
            Err(_) => {
                self.error = Some("The AI worker ended without returning a result".into());
                self.state = "failed";
            }
        }
    }

    pub fn snapshot(&mut self) -> Value {
        self.poll();
        if let Some(worker) = &self.worker {
            if let Ok(usage) = worker.usage.lock() {
                self.usage = usage.clone();
            }
        }
        let progress = self.worker.as_ref().map(|w| [w.progress[0].load(Ordering::Relaxed), w.progress[1].load(Ordering::Relaxed)]);
        json!({"job":self.job,"state":self.state,"busy":self.worker.is_some(),"progress":progress,
            "error":self.error,"models":self.models,"modelsChecked":self.models_checked,"svgAccess":"unverifiedUntilGeneration",
            "variations":self.artwork.iter().enumerate().map(|(i,a)| json!({"index":i,"report":a.report})).collect::<Vec<_>>(),"usage":self.usage})
    }

    pub fn cancel(&mut self) {
        if let Some(worker) = &self.worker {
            worker.stop.store(true, Ordering::Relaxed);
        }
        self.artwork.clear();
        self.state = "canceled";
        self.error = Some(super::canceled_message());
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn start(&mut self, options: Option<Options>, image: Option<Vec<u8>>) -> Result<u64, String> {
        self.poll();
        if self.worker.is_some() {
            return Err(craft_ai_images::ImageError::Busy.to_string());
        }
        let generator = self.generator.clone().ok_or("No AI provider is configured")?;
        let job = self.job.checked_add(1).ok_or("The session has exhausted its AI job identifiers")?;
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Arc::new([AtomicU64::new(0), AtomicU64::new(1)]);
        let (sender, receiver) = std::sync::mpsc::channel();
        let canceled = Arc::clone(&stop);
        let counts = Arc::clone(&progress);
        let usage = Arc::new(Mutex::new(Vec::new()));
        let received_usage = Arc::clone(&usage);
        std::thread::Builder::new()
            .name("vectorcraft-ai-vector".into())
            .spawn(move || {
                let update = |done: u64, total: u64| {
                    counts[0].store(done, Ordering::Relaxed);
                    counts[1].store(total, Ordering::Relaxed);
                };
                let task = crate::guard::catch_panic(|| match options {
                    None => Finished::Models(generator.models()),
                    Some(options) => {
                        let result = if options.faithful {
                            image
                                .as_deref()
                                .ok_or_else(|| "Select or load a raster image first".to_string())
                                .and_then(|bytes| super::faithful(&options, bytes, &canceled, &update))
                        } else {
                            generator.generate(&options, image, &canceled, &update, &|usage| {
                                if let Ok(mut list) = received_usage.lock() {
                                    list.push(usage);
                                }
                            })
                        };
                        Finished::Art(result)
                    }
                })
                .unwrap_or_else(|_| Finished::Art(Err("The AI worker failed; no result was inserted".into())));
                let _ = sender.send(task);
            })
            .map_err(|_| "Could not start the AI worker")?;
        self.job = job;
        self.artwork.clear();
        self.usage.clear();
        self.error = None;
        self.state = "running";
        self.worker = Some(Worker { receiver, stop, progress, usage });
        Ok(job)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn start(&mut self, _options: Option<Options>, _image: Option<Vec<u8>>) -> Result<u64, String> {
        Err("This AI integration requires the desktop application; use the existing offline Concept to Vector panel on the web".into())
    }
}
