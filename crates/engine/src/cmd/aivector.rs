//! Registered AI jobs. Generation and preview do not mutate the document.

use crate::Clipboard;
use serde_json::{Value, json};

use super::{CommandSpec, Result, Session, always, bad, cmd, has_doc};
use crate::ai_vector::options::Options;

fn results(s: &mut Session, _: &Value) -> Result<Value> {
    Ok(s.ai_vector.snapshot())
}

fn generate(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "aiVector.generate";
    if s.replaying() || s.script_running() || s.batch_stash.is_some() {
        return Err(bad(C, "AI generation cannot run from replayed steps, scripts or a transactional batch"));
    }
    let options: Options =
        serde_json::from_value(p.get("options").cloned().unwrap_or_else(|| json!({}))).map_err(|_| bad(C, "Invalid AI generation options"))?;
    if p.get("useSelection").is_some_and(|v| !v.is_boolean()) {
        return Err(bad(C, "useSelection must be true or false"));
    }
    if p.get("imageBase64").is_some() && (p.get("id").is_some() || p.get("useSelection").and_then(Value::as_bool) == Some(true)) {
        return Err(bad(C, "Choose a loaded image or the document selection, not both"));
    }
    if !options.faithful && s.ai_vector.models_checked && !s.ai_vector.models.contains(&options.model) {
        return Err(bad(C, "The selected model was not listed for this OpenAI project; choose an available model or verify the connection again"));
    }
    let (image, source) = if p.get("imageBase64").is_some() {
        let text = p.get("imageBase64").and_then(Value::as_str).ok_or_else(|| bad(C, "imageBase64 must be encoded raster bytes"))?;
        if text.len() > craft_ai_images::MAX_IMAGE_BYTES.div_ceil(3) * 4 {
            return Err(bad(C, "The source image exceeds the allowed size"));
        }
        let bytes = vectorcraft_format::base64_decode(text).ok_or_else(|| bad(C, "Invalid raster image encoding"))?;
        craft_ai_images::raster_mime(&bytes).map_err(|e| bad(C, e.to_string()))?;
        (Some(bytes), None)
    } else if p.get("id").is_some() || p.get("useSelection").and_then(Value::as_bool) == Some(true) {
        let (id, image, bytes) = super::conceptvector::source(s, C, p)?;
        if bytes.len() > craft_ai_images::MAX_IMAGE_BYTES {
            return Err(bad(C, "The source image exceeds the allowed size"));
        }
        (Some(bytes.as_ref().clone()), Some((id, image, bytes)))
    } else {
        (None, None)
    };
    options.check(image.is_some()).map_err(|e| bad(C, e.to_string()))?;
    if !options.faithful && p.get("consent").and_then(Value::as_bool) != Some(true) {
        return Err(bad(C, "Confirm sending the prompt and any reference image to OpenAI and accepting API charges"));
    }
    let document = s.doc()?.uid;
    let job = s.ai_vector.start(Some(options), image).map_err(|e| bad(C, e))?;
    s.ai_vector.document = Some(document);
    s.ai_vector.source = source;
    Ok(json!({"job":job,"state":"running"}))
}

fn verify(s: &mut Session, p: &Value) -> Result<Value> {
    if s.replaying() || s.script_running() || s.batch_stash.is_some() || p.get("confirm").and_then(Value::as_bool) != Some(true) {
        return Err(bad("aiVector.verify", "Explicitly confirm the OpenAI connection check"));
    }
    let job = s.ai_vector.start(None, None).map_err(|e| bad("aiVector.verify", e))?;
    s.ai_vector.document = None;
    s.ai_vector.source = None;
    Ok(json!({"job":job,"state":"running","generation":false}))
}

fn cancel(s: &mut Session, _: &Value) -> Result<Value> {
    if s.replaying() || s.script_running() || s.batch_stash.is_some() {
        return Err(bad("aiVector.cancel", "AI cancellation cannot run from replayed steps, scripts or a transactional batch"));
    }
    s.ai_vector.cancel();
    Ok(s.ai_vector.snapshot())
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    const C: &str = "aiVector.insert";
    s.ai_vector.poll();
    if s.replaying() || s.ai_vector.document != Some(s.doc()?.uid) || s.ai_vector.state != "done" {
        return Err(bad(C, "Generate and review a result in the active document first"));
    }
    if p.get("job").and_then(Value::as_u64) != Some(s.ai_vector.job) {
        return Err(bad(C, "The AI result was replaced; review the current job"));
    }
    if let Some((id, image, bytes)) = &s.ai_vector.source {
        let doc = &s.doc()?.doc;
        let source = doc.node(*id).filter(|_| doc.is_editable(*id));
        let same_image = source.is_some_and(|n| match &n.kind {
            vectorcraft_doc::NodeKind::Image(i) => i.as_ref() == image,
            _ => n.children().and_then(|n| n.first()).is_some_and(|n| matches!(&n.kind, vectorcraft_doc::NodeKind::Image(i) if i.as_ref() == image)),
        });
        if !same_image || !doc.images.get(&image.key).is_some_and(|b| b.bytes.as_ref() == bytes.as_ref()) {
            return Err(bad(C, "The source image changed or became unavailable; generate again"));
        }
    }
    let index = p.get("index").and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok()).ok_or_else(|| bad(C, "Choose one result index"))?;
    let artwork = s.ai_vector.artwork.get(index).ok_or_else(|| bad(C, "No result at that index"))?;
    let clip = Clipboard::from_document(&artwork.document);
    if clip.is_empty() {
        return Err(bad(C, "The result has no editable vector objects"));
    }
    let state = s.doc()?;
    let active = state.active_artboard.or(state.doc.opened_artboard);
    let board = state
        .doc
        .artboards
        .iter()
        .find(|a| Some(a.id) == active)
        .or_else(|| state.doc.artboards.first())
        .ok_or_else(|| bad(C, "No active artboard"))?;
    let center = board.rect.center();
    super::edit::place_clip(s, &clip, center)
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "aiVector.generate", "Generate Vector Artwork", [], None,
            "{options?: {prompt?,model?,format?:svg|png,quality?,kind?,detail?,color?,lineWidth?,gradients?,transparent?,proposals?:1-4,monochromePrint?,faithful?,fidelity?,simplification?,smoothing?,colors?,noise?,removeBackground?,preserveProportions?},useSelection?:bool,id?:image,imageBase64?:encoded PNG/JPEG/WebP,consent?:bool} start a background job without changing the document; consent:true is required for paid OpenAI requests; faithful local tracing requires an image and no prompt; no automatic retries or fallback; → {job,state}", has_doc, generate),
        cmd!(query "aiVector.results", "Vector Artwork Results", [], None,
            "{} → {job,state,busy,progress,error,models,svgAccess,variations,usage} transient job metadata and validation reports; never credentials, prompts, image bytes or generated SVG", always, results),
        cmd!(query "aiVector.verify", "Verify OpenAI Connection", [], None,
            "{confirm:true} explicitly list available documented image models using GET /v1/models; no generation; this does not prove SVG access → {job,state,generation:false}", always, verify),
        cmd!(query "aiVector.cancel", "Cancel Vector Artwork", [], None,
            "{} cancel and discard results; an already submitted request may still be billed; another request is blocked until its worker ends → job metadata", always, cancel),
        cmd!(
            "aiVector.insert",
            "Insert Vector Artwork",
            [],
            None,
            "{job,index} insert one reviewed result in the active artboard as editable art, preserving proportions, source image and clipboard; one undo step; reject a replaced job, inactive document or changed source → paste result",
            has_doc,
            insert
        ),
    ]
}
