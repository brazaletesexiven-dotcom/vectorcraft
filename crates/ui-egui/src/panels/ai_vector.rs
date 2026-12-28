//! Native AI controls. No request is sent on typing, model changes, opening or previewing.

use std::sync::Arc;

use craft::behavior::Mixed;
use craft::host::{PickRequest, Picked};
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Scroll, Show as _, ShowContainer as _};
use craft::ui::display::{Divider, Picture, PictureSize, Progress, Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::{ThumbAspect, ThumbSize};
use craft::ui::pickers::Select;
use craft::ui::sections::Section;
use craft::ui::text::{NumberField, TextField};
use egui::Ui;
use serde_json::{Value, json};
use vectorcraft_engine::ai_vector::{Format, OPENAI_MODELS, SecretString, options::Options};

use crate::VectorcraftApp;

pub const ID: &str = "artificialIntelligence";
/// Connection setup is a separate panel, not part of the creation form.
pub const CONNECTION_ID: &str = "aiConnection";

pub(crate) struct PanelState {
    options: Options,
    mode: String,
    method: String,
    loaded: Option<Vec<u8>>,
    loaded_name: String,
    use_file: bool,
    consent: bool,
    key_input: String,
    remember_key: bool,
    message: Option<String>,
    default_model: String,
    advanced: bool,
    connection_message: Option<String>,
    verification_job: Option<u64>,
    preview_job: Option<u64>,
    previews: Vec<(usize, Arc<egui::ColorImage>)>,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            options: Options::default(),
            mode: "text".into(),
            method: "faithful".into(),
            loaded: None,
            loaded_name: String::new(),
            use_file: false,
            consent: false,
            key_input: String::new(),
            remember_key: false,
            message: None,
            default_model: String::new(),
            advanced: false,
            connection_message: None,
            verification_job: None,
            preview_job: None,
            previews: Vec::new(),
        }
    }
}

fn choice(ui: &mut Ui, label: &'static str, value: &mut String, choices: &[(&str, &'static str)]) {
    let entries: Vec<_> = choices.iter().enumerate().map(|(i, (_, label))| Entry::new(i, tl!(label))).collect();
    let current = choices.iter().position(|(id, _)| *id == value.as_str());
    Field::new(tl!(label)).show(ui, |ui, _| {
        let selected = current.map_or(Mixed::Mixed, Mixed::Same);
        if let Some(index) = Select::new(tl!(label), Bind::given(selected), &entries).show(ui).events.committed().copied() {
            if let Some((id, _)) = choices.get(index) {
                *value = (*id).to_string();
            }
        }
    });
}

fn number(ui: &mut Ui, label: &'static str, value: &mut f64, min: f64, max: f64) {
    Field::new(tl!(label)).show(ui, |ui, _| {
        if let Some(next) =
            NumberField::new(tl!(label), Bind::given(Some(*value))).range(min..=max).show(ui).edit.events.committed().copied().flatten()
        {
            *value = next;
        }
    });
}

fn toggle(ui: &mut Ui, label: &'static str, value: &mut bool) {
    Checkbox::new(Bind::bound(value)).label(tl!(label)).show(ui);
}

fn run(app: &mut VectorcraftApp, command: &str, params: Value) {
    if let Err(error) = app.run(command, params) {
        app.ai_panel.message = Some(error.clone());
        app.status(error);
    }
}

/// Credential values never enter the preference draft or a registered command.
/// Save and Remove are explicit, immediate actions, like other external-settings pages.
pub fn credentials(app: &mut VectorcraftApp, ui: &mut Ui) {
    Text::new(tl!("OpenAI")).show(ui);
    Text::new(tl!("API keys are separate from preferences and documents. Save and Remove apply immediately.")).shade(Shade::Muted).show(ui);
    Field::new(tl!("API key")).show(ui, |ui, _| {
        TextField::new(tl!("API key"), Bind::bound(&mut app.ai_panel.key_input)).masked().show(ui);
    });
    toggle(ui, "Save in the system credential store", &mut app.ai_panel.remember_key);
    let vault = app.session.ai_credentials();
    if let Ok(vault) = vault.lock() {
        Text::new(crate::i18n::msg(vault.status()).to_string()).shade(Shade::Muted).show(ui);
    }
    let busy = app.session.ai_vector_busy();
    let (mut save, mut remove, mut verify) = (false, false, false);
    Row::new().wrap(true).show(ui, |ui, _| {
        save = Button::new(tl!("Save API key")).enabled(!busy && !app.ai_panel.key_input.is_empty()).show(ui).clicked();
        remove = Button::new(tl!("Remove API key")).enabled(!busy).show(ui).clicked();
        verify = Button::new(tl!("Verify connection")).enabled(!busy).show(ui).clicked();
    });
    if save {
        let key = SecretString::new(std::mem::take(&mut app.ai_panel.key_input));
        let vault = app.session.ai_credentials();
        let message = match vault.lock() {
            Ok(mut vault) => vault.set(key, app.ai_panel.remember_key).map(str::to_owned).unwrap_or_else(|e| e),
            Err(_) => "OpenAI credentials are unavailable".into(),
        };
        app.session.ai_credentials_changed();
        app.ai_panel.verification_job = None;
        app.ai_panel.connection_message = Some(message.clone());
        app.status(message);
    }
    if remove {
        app.ai_panel.key_input.clear();
        let vault = app.session.ai_credentials();
        let message = match vault.lock() {
            Ok(mut vault) => vault.clear().map(|_| "API key removed".to_string()).unwrap_or_else(|e| e),
            Err(_) => "OpenAI credentials are unavailable".into(),
        };
        app.session.ai_credentials_changed();
        app.ai_panel.verification_job = None;
        app.ai_panel.connection_message = Some(message.clone());
        app.status(message);
    }
    if verify {
        match app.run("aiVector.verify", json!({"confirm":true})) {
            Ok(value) => {
                app.ai_panel.verification_job = value["job"].as_u64();
                app.ai_panel.connection_message = Some("Checking connection…".into());
            }
            Err(error) => {
                app.ai_panel.connection_message = Some(error.clone());
                app.status(error);
            }
        }
    }
    Text::new(tl!("Verifying lists models without generating an image. It does not prove SVG access.")).shade(Shade::Muted).show(ui);
    if let Some(job) = app.ai_panel.verification_job {
        let status = app.run("aiVector.results", json!({})).unwrap_or(Value::Null);
        if status["job"].as_u64() == Some(job) && status["busy"].as_bool() == Some(false) {
            let message = if status["state"] == "done" && status["modelsChecked"] == true {
                if status["models"].as_array().is_some_and(|models| !models.is_empty()) {
                    Some("Connection verified. Supported image models are available.".to_string())
                } else {
                    Some("Connection verified. No supported image model was listed for this project.".to_string())
                }
            } else {
                status["error"].as_str().map(str::to_string)
            };
            if let Some(message) = message.filter(|message| app.ai_panel.connection_message.as_ref() != Some(message)) {
                app.ai_panel.connection_message = Some(message.clone());
                app.status(message);
            }
        }
    }
    if let Some(message) = &app.ai_panel.connection_message {
        Text::new(crate::i18n::msg(message).to_string()).show(ui);
    }
}

fn load_reference(app: &mut VectorcraftApp) {
    use crate::file_asks::{self, Owner};
    let request = PickRequest::open("ai-vector-reference").filter("PNG, JPEG, WebP", &["png", "jpg", "jpeg", "webp"]);
    file_asks::ask_while(
        app,
        request,
        Owner::Document,
        |_| true,
        |app, picked| {
            let limit = 20 * 1024 * 1024;
            let selected = match picked {
                Picked::Cancelled => return Ok(Value::Null),
                Picked::Failed(_) => {
                    app.ai_panel.message = Some("The image could not be selected".into());
                    return Ok(Value::Null);
                }
                Picked::Contents(files) => files.into_iter().next(),
                picked => {
                    let path = picked.first_path().ok_or("No reference image was selected")?;
                    let reader = app.services.read_head.as_ref().ok_or("A bounded file reader is unavailable")?;
                    let bytes = reader(&path.to_string_lossy(), limit + 1)?;
                    let name = path.file_name().map(|v| v.to_string_lossy().into_owned()).unwrap_or_default();
                    Some((name, bytes))
                }
            };
            if let Some((name, bytes)) = selected {
                if bytes.len() > limit
                    || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                        || bytes.starts_with(&[0xff, 0xd8, 0xff])
                        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")))
                {
                    app.ai_panel.message = Some("Choose a PNG, JPEG or WebP image of at most 20 MiB".into());
                } else {
                    app.ai_panel.loaded = Some(bytes);
                    app.ai_panel.loaded_name = name;
                    app.ai_panel.use_file = true;
                    app.ai_panel.message = Some("Reference loaded locally; nothing has been sent to OpenAI".into());
                }
            }
            Ok(Value::Null)
        },
    );
}

fn generate(app: &mut VectorcraftApp) {
    let panel = &app.ai_panel;
    let mut options = panel.options.clone();
    options.faithful = panel.mode == "image" && panel.method == "faithful";
    if options.faithful {
        options.prompt.clear();
        options.proposals = 1;
    }
    let mut params = json!({"options":options,"consent":panel.consent});
    if panel.mode == "image" {
        if panel.use_file {
            let Some(bytes) = &panel.loaded else {
                app.ai_panel.message = Some("Load a reference image first".into());
                return;
            };
            params["imageBase64"] = json!(vectorcraft_format::base64_encode(bytes));
        } else {
            params["useSelection"] = json!(true);
        }
    }
    app.ai_panel.message = None;
    run(app, "aiVector.generate", params);
}

/// A dedicated, independently dockable connection window. Merely opening it sends nothing.
pub fn show_connection(app: &mut VectorcraftApp, ui: &mut Ui) {
    Stack::new().id_salt(CONNECTION_ID).label(tl!("AI Connection")).fill().scroll(Scroll::vertical()).show(ui, |ui, _| {
        Text::new(tl!("Configure and verify the connection here. Creation tools are in the separate Artificial Intelligence panel."))
            .shade(Shade::Muted)
            .show(ui);
        credentials(app, ui);
    });
}

#[derive(Clone, Copy)]
enum CreationAction {
    Generate,
    Cancel,
}

struct FooterState {
    busy: bool,
    done: bool,
    faithful: bool,
    ready: bool,
}

/// The action bar stays outside the scrolling settings, so a long form cannot hide Generate.
fn creation_footer(ui: &mut Ui, state: &FooterState, consent: &mut bool) -> Option<CreationAction> {
    if state.faithful {
        Text::new(tl!("Local tracing: no OpenAI request or API charge.")).shade(Shade::Muted).show(ui);
    } else {
        toggle(ui, "I authorize this OpenAI request", consent);
        Text::new(tl!("Generation sends instructions and any reference to OpenAI and may incur API charges, once per proposal."))
            .shade(Shade::Muted)
            .show(ui);
    }
    let enabled = !state.busy && state.ready && (state.faithful || *consent);
    let mut action = None;
    Row::new().wrap(true).show(ui, |ui, _| {
        if Button::new(tl!("Generate")).enabled(enabled).show(ui).clicked() {
            action = Some(CreationAction::Generate);
        }
        if Button::new(tl!("Regenerate")).enabled(enabled && state.done).show(ui).clicked() {
            action = Some(CreationAction::Generate);
        }
        if Button::new(tl!("Cancel")).enabled(state.busy || state.done).show(ui).clicked() {
            action = Some(CreationAction::Cancel);
        }
    });
    action
}

pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    if app.ai_panel.default_model != app.session.prefs.ai_openai_model {
        app.ai_panel.default_model = app.session.prefs.ai_openai_model.clone();
        app.ai_panel.options.model = app.ai_panel.default_model.clone();
    }
    let status = app.run("aiVector.results", json!({})).unwrap_or(Value::Null);
    let image_mode = app.ai_panel.mode == "image";
    let faithful = image_mode && app.ai_panel.method == "faithful";
    let ready = app.session.active().is_some()
        && if image_mode { !app.ai_panel.use_file || app.ai_panel.loaded.is_some() } else { !app.ai_panel.options.prompt.trim().is_empty() };
    let state = FooterState { busy: status["busy"].as_bool() == Some(true), done: status["state"] == "done", faithful, ready };
    let mut consent = app.ai_panel.consent;
    let mut action = None;
    Stack::new()
        .id_salt(ID)
        .label(tl!("Artificial Intelligence"))
        .fill()
        .scroll(Scroll::vertical())
        .footer(|ui, _| action = creation_footer(ui, &state, &mut consent))
        .show(ui, |ui, _| {
            if Button::new(tl!("AI Connection…")).show(ui).clicked() {
                run(app, "window.panel", json!({"panel": CONNECTION_ID}));
            }
            creation_settings(app, ui, &status);
            if let Some(message) = &app.ai_panel.message {
                Text::new(crate::i18n::msg(message).to_string()).show(ui);
            }
            // A verification result belongs to the connection panel, not the artwork workflow.
            if status["job"].as_u64() != app.ai_panel.verification_job {
                if let Some(error) = status["error"].as_str() {
                    Text::new(crate::i18n::msg(error).to_string()).show(ui);
                }
            }
            if state.busy {
                let done = status["progress"][0].as_f64().unwrap_or(0.0);
                let total = status["progress"][1].as_f64().unwrap_or(1.0).max(1.0);
                Progress::new((done / total).clamp(0.0, 1.0) as f32).label(tl!("Processing vector artwork")).show(ui);
                Text::new(tl!("Cancel discards results. A submitted OpenAI request may still be billed.")).shade(Shade::Muted).show(ui);
            }
            show_results(app, ui, &status);
        });
    app.ai_panel.consent = consent;
    match action {
        Some(CreationAction::Generate) => generate(app),
        Some(CreationAction::Cancel) => run(app, "aiVector.cancel", json!({})),
        None => {}
    }
    if state.busy {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn creation_settings(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    let busy = status["busy"].as_bool() == Some(true);
    choice(ui, "Tool", &mut app.ai_panel.mode, &[("text", "Text to vector"), ("image", "Image to vector")]);
    let image_mode = app.ai_panel.mode == "image";
    if image_mode {
        choice(ui, "Method", &mut app.ai_panel.method, &[("faithful", "Faithful local tracing"), ("intelligent", "Intelligent reconstruction")]);
        toggle(ui, "Use a loaded file instead of the selected image", &mut app.ai_panel.use_file);
        if Button::new(tl!("Load reference image…")).enabled(!busy).show(ui).clicked() {
            load_reference(app);
        }
        if app.ai_panel.use_file {
            Text::new(app.ai_panel.loaded_name.clone()).show(ui);
        }
        Text::new(tl!("The original image is preserved.")).shade(Shade::Muted).show(ui);
    }
    let faithful = image_mode && app.ai_panel.method == "faithful";
    if !faithful {
        Field::new(tl!("Instructions")).show(ui, |ui, _| {
            TextField::new(tl!("Instructions"), Bind::bound(&mut app.ai_panel.options.prompt)).lines(3).show(ui);
        });
        if !image_mode && app.ai_panel.options.prompt.trim().is_empty() {
            Text::new(tl!("Describe what you want to create before generating.")).shade(Shade::Muted).show(ui);
        }
        let checked = status["modelsChecked"].as_bool() == Some(true);
        let models: Vec<_> = OPENAI_MODELS
            .iter()
            .filter(|id| !checked || status["models"].as_array().is_some_and(|a| a.iter().any(|v| v.as_str() == Some(**id))))
            .map(|id| (*id, *id))
            .collect();
        choice(ui, "Model", &mut app.ai_panel.options.model, &models);
        let mut route = if app.ai_panel.options.format == Format::Svg { "svg" } else { "png" }.to_string();
        choice(ui, "Output route", &mut route, &[("svg", "Direct SVG"), ("png", "PNG and local tracing")]);
        app.ai_panel.options.format = if route == "svg" { Format::Svg } else { Format::Png };
    }
    toggle(ui, "Monochrome printing", &mut app.ai_panel.options.monochrome_print);
    if app.ai_panel.options.monochrome_print {
        app.ai_panel.options.gradients = false;
        app.ai_panel.options.color = "blackAndWhite".into();
    } else {
        choice(
            ui,
            "Color mode",
            &mut app.ai_panel.options.color,
            &[("blackAndWhite", "Black and white"), ("monochrome", "Monochrome"), ("multicolor", "Multicolor")],
        );
    }
    let mut open = app.ai_panel.advanced;
    Section::new(tl!("Advanced options")).open(Bind::bound(&mut open)).show(ui, |ui, _| {
        advanced_settings(app, ui, faithful, image_mode);
    });
    app.ai_panel.advanced = open;
}

fn advanced_settings(app: &mut VectorcraftApp, ui: &mut Ui, faithful: bool, image_mode: bool) {
    if !faithful {
        choice(
            ui,
            "Graphic type",
            &mut app.ai_panel.options.kind,
            &[("icon", "Icon"), ("logo", "Logo"), ("illustration", "Illustration"), ("pattern", "Pattern"), ("decoration", "Decorative element")],
        );
        choice(ui, "Detail", &mut app.ai_panel.options.detail, &[("low", "Low"), ("medium", "Medium"), ("high", "High")]);
        choice(
            ui,
            "Quality",
            &mut app.ai_panel.options.quality,
            &[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Extra high"), ("max", "Maximum")],
        );
        let mut count = f64::from(app.ai_panel.options.proposals);
        number(ui, "Proposals (separate requests)", &mut count, 1.0, 4.0);
        app.ai_panel.options.proposals = count.round().clamp(1.0, 4.0) as u8;
        number(ui, "Minimum generated stroke width", &mut app.ai_panel.options.line_width, 0.1, 20.0);
        if !app.ai_panel.options.monochrome_print {
            toggle(ui, "Allow gradients", &mut app.ai_panel.options.gradients);
        }
        toggle(ui, "Transparent background", &mut app.ai_panel.options.transparent);
        Text::new(tl!("Creative controls are prompt instructions. SVG access depends on the OpenAI project.")).shade(Shade::Muted).show(ui);
    }
    if image_mode || app.ai_panel.options.format == Format::Png {
        number(ui, "Reference fidelity (%)", &mut app.ai_panel.options.fidelity, 0.0, 100.0);
        number(ui, "Simplification (%)", &mut app.ai_panel.options.simplification, 0.0, 100.0);
        number(ui, "Curve smoothing (%)", &mut app.ai_panel.options.smoothing, 0.0, 100.0);
        let mut colors = f64::from(app.ai_panel.options.colors);
        number(ui, "Colors", &mut colors, 2.0, 64.0);
        app.ai_panel.options.colors = colors.round() as u32;
        let mut noise = f64::from(app.ai_panel.options.noise);
        number(ui, "Noise threshold (pixels)", &mut noise, 0.0, 1000.0);
        app.ai_panel.options.noise = noise.round() as u32;
        toggle(ui, "Remove background", &mut app.ai_panel.options.remove_background);
    }
    toggle(ui, "Ask to preserve reference proportions", &mut app.ai_panel.options.preserve_proportions);
    if app.ai_panel.options.monochrome_print {
        Text::new(tl!("Technical checks do not certify printer output or the thickness of filled shapes.")).shade(Shade::Muted).show(ui);
    }
}

fn show_results(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    if let Some(usage) = status["usage"].as_array() {
        for item in usage {
            if let Some(total) = item["total_tokens"].as_u64() {
                Text::new(format!("{} {total}", tl!("Reported total tokens:"))).shade(Shade::Muted).show(ui);
            }
        }
    }
    if status["state"] == "done" {
        let job = status["job"].as_u64().unwrap_or(0);
        if app.ai_panel.preview_job != Some(job) {
            app.ai_panel.previews.clear();
            for index in 0..4 {
                let doc = app.session.ai_vector_preview(index).map(|a| a.document.clone());
                if let Some(doc) = doc {
                    let ctx = ui.ctx().clone();
                    if let Some(image) = crate::dialogs::import_pdf::render_preview(app, &ctx, &doc) {
                        app.ai_panel.previews.push((index, image));
                    }
                }
            }
            app.ai_panel.preview_job = Some(job);
        }
        if app.session.ai_vector_preview(0).is_some() {
            Divider::horizontal().show(ui);
            Text::new(tl!("Compare proposals before inserting")).show(ui);
            let previews = app.ai_panel.previews.clone();
            for (index, image) in previews {
                let label = format!("{} {}", tl!("Proposal"), index + 1);
                let aspect = image.size[0] as f32 / image.size[1].max(1) as f32;
                Picture::new(label, ui.scope_id().with(("ai-vector-preview", job, index)).value(), move || image.as_ref().clone())
                    .aspect(ThumbAspect::from_ratio(aspect))
                    .extent(PictureSize::Thumb(ThumbSize::Large))
                    .show(ui);
                if let Some(report) = status["variations"][index]["report"].as_object() {
                    if let Some(warnings) = report.get("warnings").and_then(Value::as_array) {
                        for warning in warnings.iter().filter_map(Value::as_str) {
                            Text::new(crate::i18n::msg(warning).to_string()).shade(Shade::Muted).show(ui);
                        }
                    }
                }
                if Button::new(tl!("Insert in document")).id_salt(("ai-insert", job, index)).show(ui).clicked() {
                    run(app, "aiVector.insert", json!({"job":job,"index":index}));
                }
            }
        }
    } else {
        app.ai_panel.preview_job = None;
        app.ai_panel.previews.clear();
    }
}

#[cfg(test)]
mod tests;
