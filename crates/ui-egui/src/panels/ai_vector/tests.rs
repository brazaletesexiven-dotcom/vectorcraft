use super::*;
use egui::accesskit::Node;
use egui::{Pos2, Rect, Vec2};
use vectorcraft_engine::Session;

fn app() -> VectorcraftApp {
    let mut app = VectorcraftApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 120, "height": 90})).unwrap();
    app
}

fn panel_nodes(app: &mut VectorcraftApp, ctx: &egui::Context, draw: fn(&mut VectorcraftApp, &mut Ui)) -> Vec<Node> {
    let mut nodes = Vec::new();
    for frame in 0..4 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(520.0, 420.0))),
            time: Some(frame as f64 * 0.1),
            ..Default::default()
        };
        let out = crate::testing::part_frame(app, ctx, raw, draw);
        if let Some(update) = out.platform_output.accesskit_update {
            nodes = update.nodes.into_iter().map(|(_, node)| node).collect();
        }
    }
    nodes
}

#[test]
fn expanding_creation_options_keeps_generate_inside_a_short_panel() {
    let mut app = app();
    app.ai_panel.mode = "image".into();
    app.ai_panel.method = "intelligent".into();
    let ctx = crate::testing::ui_context();
    ctx.enable_accesskit();
    for expanded in [false, true] {
        app.ai_panel.advanced = expanded;
        let nodes = panel_nodes(&mut app, &ctx, show);
        let generate = nodes.iter().find(|node| node.label() == Some("Generate")).expect("the primary action is exposed");
        let bounds = generate.bounds().expect("the primary action has geometry");
        assert!(bounds.y0 >= 0.0 && bounds.y1 <= 420.0, "settings scroll above the visible action bar");
        assert!(!nodes.iter().any(|node| node.label() == Some("API key")), "creation never embeds the credential form");
        assert!(!app.session.ai_vector_busy(), "opening or expanding the panel starts no request");
    }
}

#[test]
fn connection_setup_is_independent_of_the_creation_form() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    ctx.enable_accesskit();
    let nodes = panel_nodes(&mut app, &ctx, show_connection);
    assert!(nodes.iter().any(|node| node.label() == Some("API key")));
    assert!(nodes.iter().any(|node| node.label() == Some("Verify connection")));
    assert!(!nodes.iter().any(|node| node.label() == Some("Generate")), "verification cannot accidentally trigger generation");
    assert!(!app.session.ai_vector_busy(), "connection setup sends nothing until explicitly requested");
}
