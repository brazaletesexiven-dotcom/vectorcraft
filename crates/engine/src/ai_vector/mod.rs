//! AI artwork orchestration, independent of egui and the print subsystem.
//! See docs/ai-vector-design.md. Requests never insert art or replace a source image.

pub mod credentials;
pub mod options;
pub mod runtime;
pub mod svg;
#[cfg(test)]
mod tests;

impl crate::Session {
    /// Credentials remain outside command parameters, documents, preferences and journal entries.
    pub fn ai_credentials(&self) -> Arc<std::sync::Mutex<credentials::Credentials>> {
        Arc::clone(&self.ai_vector.credentials)
    }

    /// Provider seam for embedders and offline tests.
    pub fn set_ai_generator(&mut self, generator: Arc<dyn Generator>) -> Result<(), String> {
        if self.ai_vector.worker.is_some() {
            return Err("An AI request is still running".into());
        }
        self.ai_vector.generator = Some(generator);
        Ok(())
    }

    /// A replaced key invalidates the previous account model list.
    pub fn ai_credentials_changed(&mut self) {
        self.ai_vector.models.clear();
        self.ai_vector.models_checked = false;
    }

    pub fn ai_vector_busy(&self) -> bool {
        self.ai_vector.worker.is_some()
    }

    pub fn ai_vector_preview(&self, index: usize) -> Option<&svg::Artwork> {
        if self.ai_vector.state != "done" || self.active().map(|s| s.uid) != self.ai_vector.document {
            return None;
        }
        self.ai_vector.artwork.get(index)
    }

    /// Poll without I/O on the UI thread; closing the owning document discards its work.
    pub fn poll_ai_vector(&mut self) -> Option<String> {
        if self.ai_vector.document.is_some_and(|uid| !self.documents().iter().any(|d| d.uid == uid)) {
            self.ai_vector.cancel();
            self.ai_vector.document = None;
        }
        let before = self.ai_vector.state;
        self.ai_vector.poll();
        (before != self.ai_vector.state).then(|| {
            self.ai_vector.error.clone().unwrap_or_else(|| match self.ai_vector.state {
                "done" => "Vector artwork is ready to review; nothing has been inserted".into(),
                "connected" => "OpenAI connection checked. Model listing does not verify SVG access".into(),
                _ => "AI request finished".into(),
            })
        })
    }
}

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub use craft_ai_images::{Format, MODELS as OPENAI_MODELS, SecretString};
use craft_ai_images::{ImageTransport, Usage, raster_mime};
use options::Options;
use svg::Artwork;

/// Provider seam: another implementation can be registered without changing commands or panels.
pub trait Generator: Send + Sync {
    fn generate(
        &self,
        options: &Options,
        image: Option<Vec<u8>>,
        canceled: &AtomicBool,
        progress: &(dyn Fn(u64, u64) + Sync),
        record_usage: &(dyn Fn(Usage) + Sync),
    ) -> Result<Generated, String>;
    fn models(&self) -> Result<Vec<String>, String>;
}

pub struct Generated {
    pub artwork: Vec<Artwork>,
    pub usage: Vec<Usage>,
}

pub struct OpenAiGenerator {
    pub transport: Arc<dyn ImageTransport>,
    pub credentials: Arc<std::sync::Mutex<credentials::Credentials>>,
}

impl Generator for OpenAiGenerator {
    fn generate(
        &self,
        options: &Options,
        image: Option<Vec<u8>>,
        canceled: &AtomicBool,
        progress: &(dyn Fn(u64, u64) + Sync),
        record_usage: &(dyn Fn(Usage) + Sync),
    ) -> Result<Generated, String> {
        let key: SecretString = self.credentials.lock().map_err(|_| "OpenAI credentials are unavailable")?.key()?;
        let request = options.request(image).map_err(|e| e.to_string())?;
        let mut generated = Generated { artwork: Vec::new(), usage: Vec::new() };
        for proposal in 0..options.proposals {
            if canceled.load(Ordering::Relaxed) {
                return Err(canceled_message());
            }
            progress(u64::from(proposal), u64::from(options.proposals));
            let output = self.transport.send(&key, &request, canceled).map_err(|e| e.to_string())?;
            // Usage is retained as it arrives, including when vector validation fails later.
            if let Some(usage) = output.usage {
                record_usage(usage.clone());
                generated.usage.push(usage);
            }
            let svg = if output.format == Format::Svg { output.bytes } else { trace_svg(&output.bytes, options, canceled, &|_, _| {})? };
            let mut artwork = svg::validate(&svg, options)?;
            if request.reference.is_some() {
                artwork.report.warnings.push(
                    "Generative reconstruction can change text, proportions and design details; compare with the source before insertion".into(),
                );
            }
            generated.artwork.push(artwork);
        }
        progress(u64::from(options.proposals), u64::from(options.proposals));
        if canceled.load(Ordering::Relaxed) {
            return Err(canceled_message());
        }
        Ok(generated)
    }

    fn models(&self) -> Result<Vec<String>, String> {
        let key = self.credentials.lock().map_err(|_| "OpenAI credentials are unavailable")?.key()?;
        self.transport.models(&key).map_err(|e| e.to_string())
    }
}

pub fn canceled_message() -> String {
    "Canceled; no result was inserted. A submitted request may still be billed".into()
}

/// Existing Image Trace engine; no new vectorizer, executable or runtime is required.
pub fn trace_svg(bytes: &[u8], options: &Options, canceled: &AtomicBool, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<Vec<u8>, String> {
    raster_mime(bytes).map_err(|e| e.to_string())?;
    if canceled.load(Ordering::Relaxed) {
        return Err(canceled_message());
    }
    let info = craft_image_codecs::inspect_raster(bytes).map_err(|_| "Invalid raster image header")?.ok_or("Unsupported raster image header")?;
    if u64::from(info.width) * u64::from(info.height) > 16_777_216 {
        return Err("Use an image of at most 16 megapixels for AI artwork".into());
    }
    let raster = vectorcraft_trace::Raster::decode(bytes).map_err(|_| "The source image could not be decoded safely")?;
    if u64::from(raster.width) * u64::from(raster.height) > 16_777_216 {
        return Err("Use an image of at most 16 megapixels for AI artwork".into());
    }
    let params = vectorcraft_trace::TraceParams {
        mode: if options.monochrome_print || options.color == "blackAndWhite" {
            vectorcraft_trace::Mode::BlackAndWhite
        } else if options.color == "monochrome" {
            vectorcraft_trace::Mode::Grayscale
        } else {
            vectorcraft_trace::Mode::Color
        },
        colors: options.colors,
        noise: options.noise,
        paths: options.fidelity * (1.0 - options.simplification / 100.0),
        corners: 100.0 - options.smoothing,
        ignore_white: options.remove_background || options.monochrome_print,
        ignore_background: options.remove_background && !options.monochrome_print,
        gradients: false,
        fills: true,
        strokes: false,
        ..Default::default()
    };
    let traced = vectorcraft_trace::trace_watched(&raster, &params, 250_000, &|done, total| {
        progress(done, total);
        !canceled.load(Ordering::Relaxed)
    })
    .map_err(|_| {
        if canceled.load(Ordering::Relaxed) { canceled_message() } else { "The local trace failed or exceeded its geometry allowance".into() }
    })?;
    if traced.paths.is_empty() {
        return Err("The image trace produced no vector paths; adjust the trace options".into());
    }
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",
        raster.width, raster.height, raster.width, raster.height
    );
    for path in traced.paths {
        let [r, g, b] = path.color;
        let data = vectorcraft_svg::source::source_path_data(&path.path);
        out.push_str(&format!("<path fill=\"#{r:02x}{g:02x}{b:02x}\" fill-rule=\"evenodd\" d=\"{data}\"/>"));
        if out.len() > svg::MAX_SVG_BYTES {
            return Err("The traced SVG exceeds the allowed size; simplify the image".into());
        }
    }
    out.push_str("</svg>");
    Ok(out.into_bytes())
}

pub fn faithful(options: &Options, image: &[u8], canceled: &AtomicBool, progress: &(dyn Fn(u64, u64) + Sync)) -> Result<Generated, String> {
    options.check(true).map_err(|e| e.to_string())?;
    let bytes = trace_svg(image, options, canceled, progress)?;
    Ok(Generated { artwork: vec![svg::validate(&bytes, options)?], usage: Vec::new() })
}
