//! Strict AI-output policy layered over the existing bounded XML and SVG importers.
//! This is intentionally narrower than general SVG import: unsupported content is an error.

use craft_xml::{Doctype, El, Limits, Options as XmlOptions};
use serde::Serialize;
use vectorcraft_color::Paint;
use vectorcraft_doc::{Document, NodeKind, appearance::AppearanceItem};

use super::options::Options;

pub const MAX_SVG_BYTES: usize = 2 * 1024 * 1024;
const MAX_NODES: usize = 20_000;

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub objects: usize,
    pub width_pt: f64,
    pub height_pt: f64,
    pub minimum_stroke_pt: Option<f64>,
    pub solid_black_and_white: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone)]
pub struct Artwork {
    pub document: Document,
    pub svg: String,
    pub report: Report,
}

const ELEMENTS: &[&str] = &[
    "svg",
    "g",
    "defs",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "clipPath",
    "linearGradient",
    "radialGradient",
    "stop",
    "use",
    "text",
    "tspan",
    "textPath",
    "title",
    "desc",
];
const ATTRS: &[&str] = &[
    "id",
    "d",
    "points",
    "x",
    "y",
    "x1",
    "x2",
    "y1",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "fx",
    "fy",
    "fr",
    "width",
    "height",
    "viewBox",
    "preserveAspectRatio",
    "transform",
    "fill",
    "fill-rule",
    "fill-opacity",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "opacity",
    "clip-path",
    "clip-rule",
    "clipPathUnits",
    "gradientUnits",
    "gradientTransform",
    "spreadMethod",
    "offset",
    "stop-color",
    "stop-opacity",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "text-anchor",
    "dominant-baseline",
    "letter-spacing",
    "word-spacing",
    "dx",
    "dy",
    "rotate",
    "startOffset",
    "textLength",
    "lengthAdjust",
];

fn local_reference(value: &str) -> bool {
    value.strip_prefix('#').is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b)))
}

fn property(name: &str, value: &str, mono: bool) -> Result<(), String> {
    if !ATTRS.contains(&name) {
        return Err("The SVG uses an unsupported attribute or CSS property".into());
    }
    let lower = value.to_ascii_lowercase();
    if lower.contains('\\') || lower.contains('@') || lower.contains("javascript:") || lower.contains("data:") {
        return Err("The SVG contains an unsafe value".into());
    }
    if lower.contains("url") {
        let id = value.trim().strip_prefix("url(").and_then(|v| v.strip_suffix(')')).map(str::trim);
        if !id.is_some_and(local_reference) {
            return Err("The SVG references an external or unsupported resource".into());
        }
    }
    if mono && name.ends_with("opacity") {
        let opacity = value.trim().parse::<f64>().map_err(|_| "The monochrome SVG has an unsupported opacity")?;
        if opacity != 0.0 && opacity != 1.0 {
            return Err("Monochrome printing requires solid ink without partial opacity".into());
        }
    }
    Ok(())
}

fn element(el: &El, options: &Options) -> Result<(), String> {
    let mono = options.monochrome_print;
    if !ELEMENTS.contains(&el.name.as_str()) {
        return Err("The SVG contains unsupported content, scripts, filters or raster images".into());
    }
    if mono && ["linearGradient", "radialGradient"].contains(&el.name.as_str()) {
        return Err("Monochrome printing does not allow gradients".into());
    }
    if !options.gradients && ["linearGradient", "radialGradient"].contains(&el.name.as_str()) {
        return Err("This result contains gradients although they were disabled".into());
    }
    for (name, value) in &el.attrs {
        match name.as_str() {
            "xmlns" if value == "http://www.w3.org/2000/svg" => {}
            "xmlns:xlink" if value == "http://www.w3.org/1999/xlink" => {}
            "xml:space" if ["default", "preserve"].contains(&value.as_str()) => {}
            "href" | "xlink:href" if local_reference(value) => {}
            "style" => {
                for declaration in value.split(';').map(str::trim).filter(|v| !v.is_empty()) {
                    let (key, val) = declaration.split_once(':').ok_or("The SVG has an invalid inline style")?;
                    property(key.trim(), val.trim(), mono)?;
                }
            }
            _ => property(name, value, mono)?,
        }
    }
    for child in &el.children {
        if matches!(child, craft_xml::Node::Text(text) | craft_xml::Node::CData(text) if text.len() > 16_000) {
            return Err("The SVG contains too much text for a generated graphic".into());
        }
        if let craft_xml::Node::El(child) = child {
            element(child, options)?;
        }
    }
    Ok(())
}

pub fn validate(bytes: &[u8], options: &Options) -> Result<Artwork, String> {
    if bytes.is_empty() || bytes.len() > MAX_SVG_BYTES {
        return Err("The SVG exceeds the allowed size".into());
    }
    let limits = Limits {
        max_input: MAX_SVG_BYTES,
        max_depth: 64,
        max_nodes: MAX_NODES * 2,
        max_elements: MAX_NODES,
        max_attrs: 64,
        max_attrs_total: MAX_NODES * 16,
    };
    let root = XmlOptions { limits, doctype: Doctype::Reject, ..XmlOptions::default() }
        .strict()
        .parse(bytes)
        .map_err(|_| "The SVG is invalid or exceeds the XML limits")?;
    if root.name != "svg" || root.attr("xmlns") != Some("http://www.w3.org/2000/svg") {
        return Err("The result is not a standalone SVG document".into());
    }
    element(&root, options)?;
    let svg = root.to_xml();
    // No file reader and no folder: generated SVG never resolves a local file.
    let (document, warnings) = vectorcraft_svg::import_within(&svg, &vectorcraft_svg::ImportOptions::default(), MAX_NODES)
        .map_err(|_| "The SVG could not be imported as editable artwork")?;
    if !document.images.is_empty() {
        return Err("Raster content is not an editable vector result".into());
    }
    let bounds = document.artboards.first().map(|a| a.rect).ok_or("The SVG has no valid page size")?;
    if ![bounds.x0, bounds.y0, bounds.x1, bounds.y1].into_iter().all(f64::is_finite)
        || bounds.width() <= 0.0
        || bounds.height() <= 0.0
        || bounds.width().max(bounds.height()) > 20_000.0
    {
        return Err("The SVG dimensions are invalid or exceed the allowed size".into());
    }
    let mut report = Report { width_pt: bounds.width(), height_pt: bounds.height(), solid_black_and_white: true, warnings, ..Report::default() };
    let mut nodes: Vec<_> = document.layers.iter().map(|n| n.as_ref()).collect();
    let mut anchors = 0usize;
    while let Some(node) = nodes.pop() {
        nodes.extend(node.children().into_iter().flatten().map(|n| n.as_ref()));
        if matches!(node.kind, NodeKind::Image(_)) {
            return Err("Raster content is not a vector result".into());
        }
        if let NodeKind::Path { path, .. } = &node.kind {
            anchors = anchors.saturating_add(path.anchor_count());
            if anchors > 250_000
                || path.anchors().any(|(_, _, a)| {
                    [a.p, a.h_in, a.h_out].into_iter().any(|p| !p.x.is_finite() || !p.y.is_finite() || p.x.abs().max(p.y.abs()) > 20_000.0)
                })
            {
                return Err("The SVG exceeds the vector geometry allowance".into());
            }
        }
        if options.monochrome_print && node.opacity != 0.0 && node.opacity != 1.0 {
            return Err("Monochrome printing requires solid object opacity".into());
        }
        if let Some(b) = node.geometric_bounds() {
            if ![b.x0, b.y0, b.x1, b.y1].into_iter().all(|v| v.is_finite() && v.abs() <= 20_000.0) {
                return Err("The SVG geometry exceeds the allowed size".into());
            }
            let painted = node.appearance.fill_paint() != Paint::None || node.appearance.stroke_paint() != Paint::None;
            if !node.is_layer()
                && node.children().is_none()
                && node.visible
                && node.opacity > 0.0
                && painted
                && !matches!(node.kind, NodeKind::Path { clipping: true, .. })
            {
                report.objects += 1;
            }
        }
        for item in &node.appearance.items {
            let paint = match item {
                AppearanceItem::Fill(fill) => &fill.paint,
                AppearanceItem::Stroke(stroke) => {
                    if stroke.paint != Paint::None {
                        if !stroke.width.is_finite() || stroke.width <= 0.0 {
                            return Err("The SVG has an invalid stroke width".into());
                        }
                        report.minimum_stroke_pt = Some(report.minimum_stroke_pt.map_or(stroke.width, |v| v.min(stroke.width)));
                    }
                    &stroke.paint
                }
            };
            if *paint == Paint::None {
                continue;
            }
            let ink = paint.color().map(|c| c.to_rgba8(1.0));
            if !matches!(ink, Some([0, 0, 0, 255] | [255, 255, 255, 255])) {
                report.solid_black_and_white = false;
            }
        }
    }
    if report.objects == 0 {
        return Err("The SVG has no editable vector objects".into());
    }
    if options.monochrome_print {
        if !report.solid_black_and_white {
            return Err("The monochrome result contains colors or non-solid paints".into());
        }
        if report.minimum_stroke_pt.is_some_and(|w| w < options.line_width) {
            return Err("The result contains strokes thinner than the requested minimum".into());
        }
        report.warnings.push("Stroke widths are checked; the thickness of filled shapes and physical printer output are not certified".into());
    }
    if report.warnings.len() > 16 {
        report.warnings.truncate(16);
    }
    Ok(Artwork { document, svg, report })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsafe_or_raster_svg_is_refused_before_import() {
        for content in [
            "<script/>",
            "<image href='data:image/png;base64,AA=='/>",
            "<foreignObject/>",
            "<use href='https://example.invalid/x.svg#p'/>",
            "<path onclick='x()' d='M0 0h10v10z'/>",
            "<path fill='url(https://example.invalid)' d='M0 0h10v10z'/>",
        ] {
            let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'>{content}</svg>");
            assert!(validate(svg.as_bytes(), &Options::default()).is_err());
        }
    }
    #[test]
    fn editable_paths_are_kept_and_monochrome_checks_real_paints() {
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'><path fill='#000000' d='M1 1h10v10z'/></svg>";
        let mut options = Options { monochrome_print: true, ..Options::default() };
        let art = validate(svg, &options).unwrap();
        assert!(art.report.objects > 0 && art.document.images.is_empty());
        let colored = String::from_utf8(svg.to_vec()).unwrap().replace("#000000", "#ff0000");
        assert!(validate(colored.as_bytes(), &options).is_err());
        options.monochrome_print = false;
        assert!(validate(colored.as_bytes(), &options).is_ok());
    }
}
