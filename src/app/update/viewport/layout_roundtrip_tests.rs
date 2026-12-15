use super::*;
use document::EntityType;

fn round_trip(mut app: OpenCADStudio, path: &std::path::Path) -> OpenCADStudio {
    let saved = app.automation_op(
        &serde_json::json!({"op":"save","path":path,"target_version":"AC1032"}).to_string(),
    );
    assert_eq!(saved["ok"], true, "{saved}");
    drop(app);
    let mut app = OpenCADStudio::new_for_test();
    let doc = crate::io::load_file(path).unwrap();
    let caches = crate::scene::build_derived_caches_with_progress(&doc, &|_| {}, None);
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    app.file_jobs.opening = Some(crate::app::OpenProgress {
        id: 7,
        name: name.clone(),
        source_path: Some(path.to_owned()),
        size_bytes: 0,
        state: std::sync::Arc::new(crate::io::OpenProgressState::new(
            crate::app::OPEN_PHASE_CACHING,
        )),
        started: std::time::Instant::now(),
        recovery_error: None,
        recovery_read_stats: None,
        fingerprint: None,
    });
    let _ = app.on_file_opened(name, path.to_owned(), doc, caches, None);
    app
}

fn snapshot(app: &OpenCADStudio) -> Vec<f64> {
    let scene = &app.tabs[app.active_tab].scene;
    let s = &scene.session;
    let (_, layout) = s.find_layout(|n| n == "Layout1").unwrap();
    let cam = scene.view_state.camera.borrow();
    assert_eq!(s.current_layout, "Layout1");
    assert_eq!(layout.min_limits, (0., 0.));
    assert_eq!(layout.max_limits, (297., 210.));
    assert_eq!(
        (
            s.document.header.paper_space_limits_max.x,
            s.document.header.paper_space_limits_max.y
        ),
        layout.max_limits
    );
    let mut values = vec![cam.target.x, cam.target.y, f64::from(cam.ortho_size()) * 2.];
    let mut vps = s
        .document
        .entities()
        .filter_map(|e| match e {
            EntityType::Viewport(v) if v.common.owner_handle == layout.block_record => Some(v),
            _ => None,
        })
        .collect::<Vec<_>>();
    vps.sort_by_key(|vp| vp.id);
    assert_eq!(vps.len(), 2);
    assert_eq!((vps[0].id, vps[0].width, vps[0].height), (1, 297., 210.));
    assert_eq!(vps[1].id, 2);
    for vp in vps {
        values.extend([
            vp.id as f64,
            vp.width,
            vp.height,
            vp.center.x,
            vp.center.y,
            vp.view_height,
            vp.view_target.x + vp.view_center.x,
            vp.view_target.y + vp.view_center.y,
        ]);
    }
    values
}

#[test]
fn first_sheet_round_trip_after_dxf() {
    for switch in [false, true] {
        for ext in ["dxf", "dwg"] {
            let dir = tempfile::tempdir().unwrap();
            let mut app = OpenCADStudio::new_for_test();
            let _ = app.automation_op(r#"{"op":"new"}"#);
            let i = app.active_tab;
            app.tabs[i].scene.session.document.header.insertion_units = 4;
            let mut line = document::entities::Line::new();
            line.end = document::types::Vector3::new(90., 36., 0.);
            app.tabs[i].scene.add_entity(EntityType::Line(line));
            app = round_trip(app, &dir.path().join("model.dxf"));
            let _ = app.on_layout_switch("Layout1".into());
            let mut before = snapshot(&app);
            assert_eq!(before[..3], [148.5, 105., 231.]);
            if switch {
                let _ = app.on_layout_switch("Model".into());
                let _ = app.on_layout_switch("Layout1".into());
                assert_close(&before, &snapshot(&app));
            }
            for cycle in 1..=2 {
                app = round_trip(app, &dir.path().join(format!("sheet{cycle}.{ext}")));
                assert_close(&before, &snapshot(&app));
                if cycle == 1 {
                    // Detecta um reenquadramento indevido mesmo quando os limites da folha são válidos.
                    let scene = &mut app.tabs[app.active_tab].scene;
                    scene.view_state.camera.borrow_mut().target.x += 10.;
                    scene.sync_camera_to_document();
                    before = snapshot(&app);
                }
            }
        }
    }
}

fn assert_close(expected: &[f64], actual: &[f64]) {
    assert_eq!(expected.len(), actual.len());
    assert!(
        expected
            .iter()
            .zip(actual)
            .all(|(a, b)| (a - b).abs() < 1e-5),
        "{expected:?} vs {actual:?}"
    );
}
