//! Application controls become instructions, not undocumented OpenAI parameters.

use craft_ai_images::{Format, ImageError, ImageRequest};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub prompt: String,
    pub model: String,
    pub format: Format,
    pub quality: String,
    pub kind: String,
    pub detail: String,
    pub color: String,
    pub line_width: f64,
    pub gradients: bool,
    pub transparent: bool,
    pub proposals: u8,
    pub monochrome_print: bool,
    pub faithful: bool,
    pub fidelity: f64,
    pub simplification: f64,
    pub smoothing: f64,
    pub colors: u32,
    pub noise: u32,
    pub remove_background: bool,
    pub preserve_proportions: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            model: "gpt-image-2.6-flare".into(),
            format: Format::Svg,
            quality: "medium".into(),
            kind: "icon".into(),
            detail: "medium".into(),
            color: "blackAndWhite".into(),
            line_width: 1.0,
            gradients: false,
            transparent: true,
            proposals: 1,
            monochrome_print: false,
            faithful: false,
            fidelity: 75.0,
            simplification: 25.0,
            smoothing: 25.0,
            colors: 6,
            noise: 5,
            remove_background: true,
            preserve_proportions: true,
        }
    }
}

impl Options {
    pub fn check(&self, image: bool) -> Result<(), ImageError> {
        let percent = |v: f64| v.is_finite() && (0.0..=100.0).contains(&v);
        if !(1..=4).contains(&self.proposals)
            || !self.line_width.is_finite()
            || !(0.1..=20.0).contains(&self.line_width)
            || !percent(self.fidelity)
            || !percent(self.simplification)
            || !percent(self.smoothing)
            || !(2..=64).contains(&self.colors)
            || self.noise > 1000
            || !["icon", "logo", "illustration", "pattern", "decoration"].contains(&self.kind.as_str())
            || !["low", "medium", "high"].contains(&self.detail.as_str())
            || !["blackAndWhite", "monochrome", "multicolor"].contains(&self.color.as_str())
            || self.prompt.len() > 12_000
            || (!self.faithful && self.prompt.trim().is_empty() && !image)
            || (self.faithful && (!image || self.proposals != 1 || !self.prompt.trim().is_empty()))
        {
            return Err(ImageError::InvalidRequest);
        }
        if !self.faithful
            && (!super::OPENAI_MODELS.contains(&self.model.as_str())
                || !["auto", "low", "medium", "high", "xhigh", "max"].contains(&self.quality.as_str())
                || (self.format == Format::Svg && !self.model.starts_with("gpt-image-2.6-")))
        {
            return Err(ImageError::InvalidRequest);
        }
        Ok(())
    }

    pub fn instructions(&self) -> String {
        let mut text = format!(
            "Create an original {} as editable static vector artwork. Detail: {}. Color mode: {}. Minimum stroke width: {} points (1/72 inch); use physical pt units when needed. {} {}. Use ordinary SVG paths, shapes and editable text; presentation attributes, no CSS classes, scripts, external resources, filters, embedded images or animation. Keep the composition within the viewBox. User instructions:\n{}",
            self.kind,
            self.detail,
            self.color,
            self.line_width,
            if self.gradients && !self.monochrome_print { "Gradients allowed." } else { "No gradients or shadows." },
            if self.transparent { "Transparent background" } else { "White background" },
            self.prompt,
        );
        text.push_str(&format!(
            "\nUse at most {} colors. Reference fidelity: {}%. Simplification: {}%. Curve smoothing: {}%. Remove isolated specks and noise. {}",
            self.colors,
            self.fidelity,
            self.simplification,
            self.smoothing,
            if self.remove_background { "Remove the background." } else { "Keep the requested background." }
        ));
        if self.preserve_proportions {
            text.push_str("\nPreserve the proportions of the reference image; do not stretch the design.");
        }
        if self.monochrome_print {
            text.push_str("\nMonochrome printing: use solid black ink only, on white or transparent background. Strong clear contours, bold lines, no gray tones, shadows or gradients. Simplify small details for small printed graphics. Do not claim printer certification.");
        }
        text
    }

    pub fn request(&self, image: Option<Vec<u8>>) -> Result<ImageRequest, ImageError> {
        self.check(image.is_some())?;
        Ok(ImageRequest {
            model: self.model.clone(),
            prompt: self.instructions(),
            format: self.format,
            quality: self.quality.clone(),
            reference: image,
            transparent: self.transparent,
        })
    }
}
