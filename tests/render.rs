//! Paints every supported kind. `EGUI_MERMAID_SHOTS=DIR cargo test` saves a PNG.
#[path = "../examples/demo.rs"]
#[allow(dead_code)]
mod demo;

use egui_kittest::kittest::Queryable;

#[test]
fn demo_paints() {
    let mut cache = egui_commonmark::CommonMarkCache::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::Vec2::new(720.0, 1170.0)).wgpu().build_ui(move |ui| {
        egui_mermaid::markdown(ui, &mut cache, demo::TEXT);
    });
    h.run();
    assert_eq!(h.query_all_by_label("Copy Mermaid source").count(), 4);
    if let Ok(dir) = std::env::var("EGUI_MERMAID_SHOTS") {
        h.render().unwrap().save(std::path::Path::new(&dir).join("demo.png")).unwrap();
    }
}

#[test]
fn unsupported_kind_is_reported() {
    let mut h = egui_kittest::Harness::builder().build_ui(|ui| {
        assert_eq!(egui_mermaid::diagram(ui, "sankey-beta\nA,B,1").unwrap_err(), "sankey-beta");
    });
    h.run();
}

#[test]
fn sequence_arrowless_messages_draw_no_arrowhead() {
    fn triangles(shape: &egui::Shape) -> usize {
        match shape {
            egui::Shape::Path(p) if p.closed && p.points.len() == 3 => 1,
            egui::Shape::Vec(v) => v.iter().map(triangles).sum(),
            _ => 0,
        }
    }
    let count = |source: &str| -> usize {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                egui_mermaid::diagram(ui, source).unwrap();
            });
        });
        out.textures_delta.clear();
        out.shapes.iter().map(|s| triangles(&s.shape)).sum()
    };
    assert_eq!(count("sequenceDiagram\nA->B: plain\nB-->A: dashed"), 0);
    assert_eq!(count("sequenceDiagram\nA->>B: arrow\nB-->>A: dashed"), 2);
}

#[test]
fn repeated_diagram_calls_get_distinct_ids() {
    let mut h = egui_kittest::Harness::builder().with_size(egui::Vec2::new(400.0, 300.0)).build_ui(|ui| {
        let a = egui_mermaid::diagram(ui, "flowchart LR\nA --> B").unwrap();
        let b = egui_mermaid::diagram(ui, "flowchart LR\nA --> B").unwrap();
        assert_ne!(a.id, b.id);
    });
    h.run();
}

#[test]
fn pie_chart_expands_for_long_legend_labels() {
    let mut h = egui_kittest::Harness::builder().with_size(egui::Vec2::new(1200.0, 400.0)).build_ui(|ui| {
        let short = egui_mermaid::diagram(ui, "pie\n\"A\" : 1").unwrap();
        let long = egui_mermaid::diagram(ui, "pie\n\"A very long slice description that would clip at 560 px wide\" : 1").unwrap();
        assert!(long.rect.width() > 560.0 && long.rect.width() > short.rect.width());
    });
    h.run();
}

#[test]
fn diagram_caches_layout_across_frames() {
    let mut h = egui_kittest::Harness::builder().with_size(egui::Vec2::new(600.0, 300.0)).build_ui(|ui| {
        let r = egui_mermaid::diagram(ui, "flowchart LR\nA --> B").unwrap();
        assert!(r.rect.width() > 0.0);
    });
    h.run();
    h.run();
}

#[test]
fn new_diagram_kinds_paint() {
    let diagrams = [
        "timeline\n  title Releases\n  2025 : Alpha\n  2026 : Beta",
        "quadrantChart\n  title Matrix\n  x-axis Low --> High\n  y-axis Low --> High\n  A: [0.3, 0.7]",
        "xychart-beta\n  title Revenue\n  x-axis [Q1, Q2]\n  y-axis 0 --> 100\n  bar [40, 80]\n  line [30, 90]",
        "kanban\n  Todo\n    t1[Docs]@{ assigned: 'Ada', priority: 'High' }",
    ];
    let mut h = egui_kittest::Harness::builder().with_size(egui::Vec2::new(800.0, 1200.0)).build_ui(move |ui| {
        for src in diagrams {
            let r = egui_mermaid::diagram(ui, src).unwrap();
            assert!(r.rect.width() > 0.0 && r.rect.height() > 0.0);
        }
    });
    h.run();
}
