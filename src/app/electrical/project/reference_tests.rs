//! O comando do projeto deve respeitar o modo herdado e o da folha, sem
//! perder o passo e a origem configurados no desenho.
use super::*;

#[test]
fn f2d_project_iec_grid_override_and_cross_sheet_refs() {
    let (_dir, mut app) = fixture(2);
    let task = app.project_command("AEPROJECTPROPERTIES", "");
    drive(&mut app, task);
    let form = app.palettes.electrical.project.state.form.as_mut().unwrap();
    for (key, value) in [("OCS_IEC", "1"), ("IEC_INST", "U"), ("IEC_LOC", "P"), ("OCS_REFMODE", "X")] {
        form.fields.iter_mut().find(|f| f.key == key).unwrap().value = value.into();
    }
    let task = app.project_submit();
    drive(&mut app, task);
    let first = app.palettes.electrical.project.session.as_ref().unwrap().manifest.sheets[0]
        .id
        .to_string();
    app.palettes.electrical.project.state.selected = Some(first);
    let task = app.project_command("AESHEETPROPERTIES", "");
    drive(&mut app, task);
    let form = app.palettes.electrical.project.state.form.as_mut().unwrap();
    form.fields.iter_mut().find(|f| f.key == "OCS_REFMODE").unwrap().value = "XY".into();
    let task = app.project_submit();
    drive(&mut app, task);
    let saved = app.palettes.electrical.project.session.as_ref().unwrap().clone();
    let mut doc = saved_document(&saved, 0);
    let mut settings = drawing::read(&doc).schematic.settings;
    settings.grid.dx = 25.;
    settings.grid.origin = p(5., 8.);
    let pairs = settings.to_pairs().into_iter().collect();
    drawings::apply_settings(&mut doc, &pairs);
    let bytes = ocs_save::serialize_document(&doc, "dwg").unwrap();
    run(saved.repo.write(&saved.manifest.sheets[0].path, &bytes, None, false)).unwrap();
    let task = app.project_update_drawings_options(true, true, true, false, 1, None);
    drive(&mut app, task);
    assert!(
        app.palettes.electrical.project.error.is_none(),
        "{:?}",
        app.palettes.electrical.project.error
    );
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    let first = drawing::read(&saved_document(session, 0));
    let second = drawing::read(&saved_document(session, 1));
    assert_eq!(first.schematic.settings.grid.origin, p(5., 8.));
    assert_eq!(first.schematic.settings.grid.dx, 25.);
    assert_eq!(first.schematic.components[0].tag, "=U+P-K3A");
    assert_eq!(second.schematic.components[0].tag, "=U+P-K3A");
    assert_eq!(first.schematic.components[0].xref, "=U+P-K3A 2-2");
    assert_eq!(second.schematic.components[0].xref, "=U+P-K3A 1-3A");
    assert!(first.wire_numbers.iter().any(|n| n.text == "3A"));
    let task = app.project_undo(false);
    drive(&mut app, task);
    let session = app.palettes.electrical.project.session.as_ref().unwrap();
    assert_eq!(drawing::read(&saved_document(session, 0)).schematic.components[0].tag, "CR100");
}
