use super::*;
use document::entities::table::{CellStyle, CellStylePropertyFlags as P};
use document::entities::Table;
use document::types::Vector3;

fn authored(scene: &Scene, handle: Handle) -> Table {
    match scene.session.document.get_entity(handle) {
        Some(EntityType::Table(table)) => (**table).clone(),
        _ => panic!("expected TABLE"),
    }
}

fn table(scene: &mut Scene, row_height: f64) -> Handle {
    let document = &mut scene.session.document;
    let mut style = document::tables::TextStyle::new("OCS_TABLE_REPLAY_TEST");
    style.handle = document.allocate_handle();
    style.font_file = "txt".into();
    let style_handle = style.handle;
    document.text_styles.add(style).unwrap();
    let mut table = Table::new(Vector3::ZERO, 1, 1);
    table.set_cell_text(0, 0, "Quantidade");
    table.set_uniform_column_width(12.0);
    table.set_uniform_row_height(row_height);
    let mut base = CellStyle::new();
    base.property_flags = P::TEXT_HEIGHT | P::TEXT_STYLE;
    base.text_height = 2.5;
    base.text_style_handle = Some(style_handle);
    table.base_style = Some(base);
    document
        .add_entity(EntityType::Table(Box::new(table)))
        .unwrap()
}

fn assert_authoring_kept(mut after: Table, before: &Table) {
    after.block_name = before.block_name.clone();
    after.block_record_handle = before.block_record_handle;
    after.common.raw_record = before.common.raw_record.clone();
    assert_eq!(&after, before);
}

#[test]
fn replay_invalidates_without_fitting_rows_or_creating_picture() {
    let mut scene = Scene::new();
    let handle = table(&mut scene, 0.5);
    let before = authored(&scene, handle);
    let count = scene.session.document.entities().count();
    for _ in 0..3 {
        scene.bump_restored_entities_with_block_deps(&[(handle, ChangeKind::Modified)], &[], &[]);
        assert_eq!(authored(&scene, handle), before);
        assert_eq!(scene.session.document.entities().count(), count);
    }
}

#[test]
fn derived_refresh_keeps_rows_and_recorder_never_observes_flattened_styles() {
    let mut scene = Scene::new();
    let handle = table(&mut scene, 9.166666507720947);
    let before = authored(&scene, handle);
    let recorder = scene.session.document.begin_entity_change_recording();
    assert!(scene.refresh_derived_tables(&[handle, handle]));
    scene.session.document.end_entity_change_recording();
    let images = recorder.take_before_images();
    let recorded = images
        .iter()
        .find(|(id, _)| *id == handle)
        .unwrap()
        .1
        .as_ref()
        .unwrap();
    assert_eq!(
        recorded.as_ref(),
        &EntityType::Table(Box::new(before.clone()))
    );
    let after = authored(&scene, handle);
    assert_authoring_kept(after.clone(), &before);
    assert!(after.block_record_handle.is_none());
    let block = scene
        .session
        .document
        .block_records
        .get(&after.block_name)
        .unwrap();
    assert!(!block.entity_handles.is_empty());
    let texts: Vec<_> = block
        .entity_handles
        .iter()
        .filter_map(|handle| match scene.session.document.get_entity(*handle) {
            Some(EntityType::MText(text)) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].height, 2.5);
    assert_eq!(texts[0].style, "OCS_TABLE_REPLAY_TEST");
    let count = scene.session.document.entities().count();
    let table_before_noop = scene.session.document.get_entity_arc(handle).unwrap();
    assert!(!scene.refresh_derived_tables(&[handle]));
    assert_eq!(scene.session.document.entities().count(), count);
    assert!(Arc::ptr_eq(
        &table_before_noop,
        &scene.session.document.get_entity_arc(handle).unwrap()
    ));
}

#[test]
fn normal_table_edit_retains_auto_fit_and_effective_base_text_height() {
    let mut scene = Scene::new();
    let handle = table(&mut scene, 0.5);
    scene.bump_entities_with_block_deps(&[(handle, ChangeKind::Modified)], &[], &[], false);
    let actual = authored(&scene, handle);
    assert!(
        actual.rows[0].height > 0.5,
        "normal authoring must still fit wrapped text"
    );
    assert_eq!(actual.base_style.as_ref().unwrap().text_height, 2.5);
    let block = scene
        .session
        .document
        .block_records
        .get(&actual.block_name)
        .unwrap();
    let texts: Vec<_> = block
        .entity_handles
        .iter()
        .filter_map(|handle| match scene.session.document.get_entity(*handle) {
            Some(EntityType::MText(text)) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].height, 2.5);
    assert_eq!(texts[0].style, "OCS_TABLE_REPLAY_TEST");
}
