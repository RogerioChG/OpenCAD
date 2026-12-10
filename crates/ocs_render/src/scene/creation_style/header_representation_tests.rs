use super::*;

fn fixture() -> (Document, DimStyle, Handle, Handle) {
    let mut doc = Document::new();
    let mut style = doc.dim_styles.iter().next().unwrap().clone();
    style.dimltex_handle = Handle::NULL;
    style.dimltex1_handle = Handle::NULL;
    style.dimltex2_handle = Handle::NULL;
    let byblock = doc.line_types.iter().find(|line| line.name.eq_ignore_ascii_case("ByBlock")).unwrap().handle;
    let continuous = doc.line_types.iter().find(|line| line.name.eq_ignore_ascii_case("Continuous")).unwrap().handle;
    write_header_dim_vars(&mut doc, &style);
    (doc, style, byblock, continuous)
}

#[test]
fn valid_explicit_byblock_pairs_are_preserved_without_changing_other_header_fields() {
    let (mut doc, style, byblock, _) = fixture();
    doc.header.dim_linetype_handle = byblock;
    doc.header.dim_linetype_name = "ByBlock".into();
    doc.header.dim_linetype1_handle = byblock;
    doc.header.dim_linetype1_name = "ByBlock".into();
    doc.header.dim_linetype2_handle = byblock;
    doc.header.dim_linetype2_name = "ByBlock".into();
    let before = doc.header.clone();
    write_header_dim_vars(&mut doc, &style);
    assert_eq!(doc.header, before);
}

#[test]
fn orphans_conflicting_names_and_real_linetypes_are_not_treated_as_byblock() {
    let (mut doc, mut style, byblock, continuous) = fixture();
    for (handle, name) in [
        (Handle::new(u64::MAX), "ByBlock"),
        (byblock, "Continuous"),
        (continuous, "Continuous"),
    ] {
        doc.header.dim_linetype_handle = handle;
        doc.header.dim_linetype_name = name.into();
        write_header_dim_vars(&mut doc, &style);
        assert_eq!(doc.header.dim_linetype_handle, Handle::NULL);
        assert_eq!(doc.header.dim_linetype_name, "");
    }
    doc.header.dim_linetype_handle = byblock;
    doc.header.dim_linetype_name = "ByBlock".into();
    style.dimltex_handle = continuous;
    write_header_dim_vars(&mut doc, &style);
    assert_eq!(doc.header.dim_linetype_handle, continuous);
    assert_eq!(doc.header.dim_linetype_name, "Continuous");
}
