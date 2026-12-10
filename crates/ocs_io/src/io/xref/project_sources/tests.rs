use super::*;

fn source(path: &str, tag: u8) -> ProjectSource {
    ProjectSource {
        path: path.into(),
        bytes: Arc::new(vec![tag; 4]),
    }
}
fn set(registry: &mut Registry, ns: &str, paths: &[&str]) -> ProjectSourceSet {
    registry
        .replace(
            ns,
            &format!("opfs/{ns}"),
            paths
                .iter()
                .enumerate()
                .map(|(i, p)| source(p, i as u8))
                .collect(),
            ProjectSourceLimits::default(),
        )
        .unwrap()
}
fn outcome(marker: &str) -> document::ReadOutcome {
    let mut doc = document::Document::new();
    doc.header.fingerprint_guid = marker.into();
    document::ReadOutcome::new(doc, document::ReadStats::default())
}
fn refs(paths: &[&str]) -> document::Document {
    let mut doc = document::Document::new();
    for (i, path) in paths.iter().enumerate() {
        let mut br = document::tables::BlockRecord::new(&format!("Ref{i}"));
        br.flags.is_xref = true;
        br.xref_path = (*path).into();
        doc.block_records.add(br).unwrap();
    }
    doc
}

#[test]
fn twenty_sources_and_same_basename_in_two_dirs_and_projects_remain_distinct() {
    let mut r = Registry::default();
    let sources = (0..20)
        .map(|i| source(&format!("d{i}/plan.dwg"), i))
        .collect();
    let a = r
        .replace("A", "opfs/A", sources, ProjectSourceLimits::default())
        .unwrap();
    let b = set(&mut r, "B", &["d0/plan.dwg"]);
    for i in 0..20 {
        assert_eq!(
            r.snapshot(&a.key(&format!("d{i}/plan.dwg")).unwrap())
                .unwrap()
                .bytes[0],
            i
        );
    }
    assert_ne!(a.key("d0/plan.dwg").unwrap(), b.key("d0/plan.dwg").unwrap());
    assert_eq!(r.namespaces["A"].sources.len(), 20);
    assert_eq!(r.namespaces["B"].sources.len(), 1);
}

#[test]
fn exact_case_and_unicode_are_not_legacy_aliases() {
    let mut r = Registry::default();
    let s = set(
        &mut r,
        "case",
        &["Plan.dwg", "plan.dwg", "é.dwg", "e\u{301}.dwg"],
    );
    for (i, path) in ["Plan.dwg", "plan.dwg", "é.dwg", "e\u{301}.dwg"]
        .iter()
        .enumerate()
    {
        assert_eq!(r.snapshot(&s.key(path).unwrap()).unwrap().bytes[0], i as u8);
    }
    assert!(r.snapshot(&s.key("PLAN.dwg").unwrap()).is_err());
}

#[test]
fn nested_relative_windows_separators_and_root_siblings_resolve() {
    let mut r = Registry::default();
    let s = set(
        &mut r,
        "nested",
        &["sheets/a.dwg", "refs/sub/b.dwg", "refs/c.dwg"],
    );
    let a = s.key("sheets/a.dwg").unwrap();
    let b = resolve_key(r"..\refs/sub/./b.dwg", &a.virtual_base_dir())
        .unwrap()
        .unwrap();
    assert_eq!(b, s.key("refs/sub/b.dwg").unwrap());
    let c = resolve_key("../c.dwg", &b.virtual_base_dir())
        .unwrap()
        .unwrap();
    assert_eq!(c, s.key("refs/c.dwg").unwrap());
    assert_eq!(
        r.resolve_registered("../refs/c.dwg", "opfs/nested/sheets")
            .unwrap(),
        Some(c.virtual_path())
    );
    assert_eq!(
        r.resolve_registered("opfs/nested/refs/c.dwg", "").unwrap(),
        Some(c.virtual_path())
    );
}

#[test]
fn invalid_qualified_paths_never_request_legacy_fallback() {
    let mut r = Registry::default();
    let s = set(&mut r, "safe", &["dir/a.dwg"]);
    let base = s.key("dir/a.dwg").unwrap().virtual_base_dir();
    for raw in [
        "../../outside.dwg",
        r"C:\outside\a.dwg",
        r"\\server\a.dwg",
        "/a.dwg",
        "https://server/a.dwg",
        "a\0.dwg",
    ] {
        assert!(resolve_key(raw, &base).is_err(), "{raw:?}");
    }
    for raw in [
        "/__ocs_project_xref__bad/a.dwg",
        "__ocs_project_xref__/safe/1/a.dwg",
        "/__ocs_project_xref__/safe/0/a.dwg",
        "/__ocs_project_xref__/safe/01/a.dwg",
        "/__ocs_project_xref__/safe/1/dir/../a.dwg",
        "opfs/unknown/a.dwg",
    ] {
        assert!(r.resolve_registered(raw, "").is_err(), "{raw}");
    }
    assert_eq!(
        r.resolve_registered("a.dwg", "bare-directory").unwrap(),
        None
    );
    assert!(r.resolve_registered("a.dwg", "opfs/closed").is_err());
}

#[test]
fn invalid_batch_preserves_generation_bytes_and_pending_parse() {
    let mut r = Registry::default();
    let s = set(&mut r, "atomic", &["a.dwg"]);
    let key = s.key("a.dwg").unwrap();
    let snapshot = r.snapshot(&key).unwrap();
    r.cache_parsed(&snapshot, outcome("original")).unwrap();
    let invalid = vec![
        vec![source("../escape.dwg", 9)],
        vec![source("a.dwg", 1), source("./a.dwg", 2)],
        vec![],
    ];
    for batch in invalid {
        assert!(r
            .replace(
                "atomic",
                "opfs/atomic",
                batch,
                ProjectSourceLimits::default()
            )
            .is_err());
    }
    let limit = ProjectSourceLimits {
        max_bytes: 1,
        ..Default::default()
    };
    assert!(r
        .replace("atomic", "opfs/atomic", vec![source("a.dwg", 9)], limit)
        .is_err());
    assert_eq!(r.generation, s.generation);
    assert!(Arc::ptr_eq(
        &r.snapshot(&key).unwrap().bytes,
        &snapshot.bytes
    ));
    assert_eq!(
        r.take_parsed(&key)
            .unwrap()
            .unwrap()
            .document
            .header
            .fingerprint_guid,
        "original"
    );
}

#[test]
fn capacity_not_length_is_charged_and_arc_is_shared() {
    let mut r = Registry::default();
    let mut bytes = Vec::with_capacity(100);
    bytes.push(7);
    let bytes = Arc::new(bytes);
    let limits = ProjectSourceLimits {
        max_bytes: 2,
        ..Default::default()
    };
    assert!(r
        .replace(
            "capacity",
            "opfs/capacity",
            vec![ProjectSource {
                path: "a.dwg".into(),
                bytes: bytes.clone()
            }],
            limits
        )
        .is_err());
    let s = r
        .replace(
            "capacity",
            "opfs/capacity",
            vec![ProjectSource {
                path: "a.dwg".into(),
                bytes: bytes.clone(),
            }],
            Default::default(),
        )
        .unwrap();
    assert!(Arc::ptr_eq(
        &r.snapshot(&s.key("a.dwg").unwrap()).unwrap().bytes,
        &bytes
    ));
    assert_eq!(r.namespaces["capacity"].bytes, bytes.capacity());
}

#[test]
fn replacement_invalidates_parsed_and_refuses_late_worker_result() {
    let mut r = Registry::default();
    let old = set(&mut r, "replace", &["a.dwg"]);
    let old_key = old.key("a.dwg").unwrap();
    let stale = r.snapshot(&old_key).unwrap();
    r.cache_parsed(&stale, outcome("old")).unwrap();
    let new = set(&mut r, "replace", &["a.dwg"]);
    let key = new.key("a.dwg").unwrap();
    assert!(r.snapshot(&old_key).is_err());
    assert!(r.take_parsed(&key).unwrap().is_none());
    let fresh = r.snapshot(&key).unwrap();
    r.cache_parsed(&fresh, outcome("new")).unwrap();
    assert!(r.cache_parsed(&stale, outcome("late")).is_err());
    assert_eq!(
        r.take_parsed(&key)
            .unwrap()
            .unwrap()
            .document
            .header
            .fingerprint_guid,
        "new"
    );
    assert!(r.take_parsed(&key).unwrap().is_none(), "parse is one-shot");
}

#[test]
fn clear_drops_owned_bytes_and_parse_and_cannot_revive_old_keys() {
    let mut r = Registry::default();
    let old = set(&mut r, "clear", &["a.dwg"]);
    let key = old.key("a.dwg").unwrap();
    let snapshot = r.snapshot(&key).unwrap();
    let weak = Arc::downgrade(&snapshot.bytes);
    r.cache_parsed(&snapshot, outcome("old")).unwrap();
    drop(snapshot);
    r.clear("clear");
    assert!(weak.upgrade().is_none());
    assert!(r.snapshot(&key).is_err());
    assert!(r.take_parsed(&key).is_err());
    assert!(r.resolve_registered("a.dwg", "opfs/clear").is_err());
    let new = set(&mut r, "clear", &["a.dwg"]);
    assert_ne!(old.generation, new.generation);
    assert!(r.snapshot(&key).is_err());
    r.clear("clear");
    r.clear("clear");
}

#[test]
fn display_binding_and_namespace_crossing_are_rejected() {
    let mut r = Registry::default();
    let a = set(&mut r, "A", &["a.dwg"]);
    let b = set(&mut r, "B", &["a.dwg"]);
    let key = a.key("a.dwg").unwrap();
    assert!(r.validate_display(&key, "opfs/A/a.dwg").is_ok());
    for wrong in [
        "opfs/B/a.dwg",
        "opfs/A/./a.dwg",
        "/__ocs_project_xref__/A/1/a.dwg",
    ] {
        assert!(r.validate_display(&key, wrong).is_err());
    }
    assert!(b.display_path(&key).is_err());
    assert!(r
        .resolve_registered(
            &b.key("a.dwg").unwrap().virtual_path(),
            &key.virtual_base_dir()
        )
        .is_err());
    assert!(r.resolve_registered("opfs/B/a.dwg", "opfs/A").is_err());
    assert!(r
        .replace(
            "overlap",
            "opfs/A/sub",
            vec![source("a.dwg", 9)],
            Default::default()
        )
        .is_err());
}

#[test]
fn global_and_local_budgets_reject_without_evicting_other_namespaces() {
    let mut r = Registry {
        max_namespaces: 2,
        max_global_bytes: 8,
        max_global_parsed_weight: 4,
        ..Default::default()
    };
    let a = set(&mut r, "A", &["a.dwg"]);
    let b = set(&mut r, "B", &["b.dwg"]);
    assert!(r
        .replace("C", "opfs/C", vec![source("c.dwg", 9)], Default::default())
        .is_err());
    assert!(r
        .replace(
            "A",
            "opfs/A",
            vec![source("a.dwg", 9), source("x.dwg", 9)],
            Default::default()
        )
        .is_err());
    let aa = r.snapshot(&a.key("a.dwg").unwrap()).unwrap();
    let bb = r.snapshot(&b.key("b.dwg").unwrap()).unwrap();
    r.cache_parsed(&aa, outcome("A")).unwrap();
    assert!(r.cache_parsed(&bb, outcome("B")).is_err());
    assert_eq!(
        r.take_parsed(&aa.key)
            .unwrap()
            .unwrap()
            .document
            .header
            .fingerprint_guid,
        "A"
    );
    assert_eq!(r.snapshot(&bb.key).unwrap().bytes[0], 0);
}

#[test]
fn parsed_count_and_proxy_weight_limit_preserve_previous_entry() {
    let mut r = Registry::default();
    let limits = ProjectSourceLimits {
        max_parsed: 1,
        max_parsed_weight: 4,
        ..Default::default()
    };
    let s = r
        .replace(
            "parsed",
            "opfs/parsed",
            vec![source("a.dwg", 1), source("b.dwg", 2)],
            limits,
        )
        .unwrap();
    let a = r.snapshot(&s.key("a.dwg").unwrap()).unwrap();
    let b = r.snapshot(&s.key("b.dwg").unwrap()).unwrap();
    r.cache_parsed(&a, outcome("A")).unwrap();
    assert!(r.cache_parsed(&b, outcome("B")).is_err());
    assert_eq!(
        r.take_parsed(&a.key)
            .unwrap()
            .unwrap()
            .document
            .header
            .fingerprint_guid,
        "A"
    );
    r.cache_parsed(&b, outcome("B")).unwrap();
    assert_eq!(r.namespaces["parsed"].parsed_weight, 4);
}

#[test]
fn source_count_namespace_and_path_limits_are_explicit() {
    let mut r = Registry::default();
    for ns in ["", "../ns", "ns/a", "ns:a"] {
        assert!(r
            .replace(
                ns,
                "opfs/root",
                vec![source("a.dwg", 0)],
                Default::default()
            )
            .is_err());
    }
    let limits = ProjectSourceLimits {
        max_sources: 1,
        ..Default::default()
    };
    assert!(r
        .replace(
            "one",
            "opfs/one",
            vec![source("a.dwg", 0), source("b.dwg", 0)],
            limits
        )
        .is_err());
    let mut sources = Vec::new();
    for i in 0..257 {
        sources.push(source(&format!("{i}.dwg"), 0));
    }
    assert!(r
        .replace("many", "opfs/many", sources, Default::default())
        .is_err());
    assert!(relative_path("", &"a".repeat(MAX_PATH_BYTES + 1), false).is_err());
    assert!(r.namespaces.is_empty());
}

#[test]
fn planner_prepares_nested_resources_once_and_uses_each_owner_base() {
    let mut r = Registry::default();
    let s = set(
        &mut r,
        "plan",
        &["sheets/root.dwg", "refs/sub/a.dwg", "refs/b.dwg"],
    );
    let root = s.key("sheets/root.dwg").unwrap();
    let mut p = ProjectPreparation::new(root.clone());
    p.add_document(&root, &refs(&["../refs/sub/a.dwg", "../refs/sub/a.dwg"]))
        .unwrap();
    let a = p.next_source().unwrap();
    assert_eq!(a.relative_path(), "refs/sub/a.dwg");
    p.add_document(&a, &refs(&["../b.dwg"])).unwrap();
    let b = p.next_source().unwrap();
    assert_eq!(b.relative_path(), "refs/b.dwg");
    p.add_document(&b, &refs(&[])).unwrap();
    assert!(p.next_source().is_none());
    assert!(p.finish().is_ok());
}

#[test]
fn planner_refuses_cycles_escape_unsupported_formats_and_explosive_occurrences() {
    let mut r = Registry::default();
    let s = set(&mut r, "graph", &["root.dwg"]);
    let key = s.key("root.dwg").unwrap();
    for path in ["../escape.dwg", "model.ifc"] {
        let mut p = ProjectPreparation::new(key.clone());
        assert!(p.add_document(&key, &refs(&[path])).is_err());
    }
    let mut cycle = ProjectPreparation::new(key.clone());
    cycle.add_document(&key, &refs(&["root.dwg"])).unwrap();
    assert!(cycle.next_source().is_none());
    assert!(cycle.finish().unwrap_err().contains("Circular"));
    let many = vec!["a.dwg"; 1024];
    let mut p = ProjectPreparation::new(key.clone());
    p.add_document(&key, &refs(&many)).unwrap();
    assert!(p.finish().is_err());
    let many = vec!["a.dwg"; 1025];
    let mut p = ProjectPreparation::new(key.clone());
    assert!(p.add_document(&key, &refs(&many)).is_err());
}

#[test]
fn planner_refuses_excess_depth_and_missing_qualified_source_never_matches_bare() {
    let mut r = Registry::default();
    let s = set(&mut r, "depth", &["0.dwg"]);
    let root = s.key("0.dwg").unwrap();
    let mut p = ProjectPreparation::new(root);
    for i in 0..18 {
        let key = s.key(&format!("{i}.dwg")).unwrap();
        p.add_document(&key, &refs(&[&format!("{}.dwg", i + 1)]))
            .unwrap();
    }
    assert!(p.finish().is_err());
    assert!(r.resolve_registered("missing.dwg", "opfs/depth").is_err());
}

#[test]
fn presentation_paths_and_diagnostics_use_real_opfs_root_without_changing_locator() {
    let mut r = Registry::default();
    let s = set(&mut r, "display", &["d/a.dwg"]);
    let key = s.key("d/a.dwg").unwrap();
    let virtual_path = key.virtual_path();
    assert_eq!(
        r.display_virtual(&virtual_path).unwrap(),
        "opfs/display/d/a.dwg"
    );
    assert_eq!(
        r.display_message(&virtual_path, &format!("Cannot read {virtual_path}"))
            .unwrap(),
        "Cannot read opfs/display/d/a.dwg"
    );
    assert_eq!(key.relative_path(), "d/a.dwg");
    assert!(r.resolve_registered("opfs://unknown/a.dwg", "").is_err());
}

#[test]
fn homonymous_project_sources_keep_distinct_bytes_and_parses_across_replace_and_clear() {
    let mut r = Registry::default();
    let a = r.replace("A", "opfs/A", vec![source("dir/plan.dwg", 11)], Default::default()).unwrap();
    let b = r.replace("B", "opfs/B", vec![source("dir/plan.dwg", 22)], Default::default()).unwrap();
    let akey = a.key("dir/plan.dwg").unwrap();
    let bkey = b.key("dir/plan.dwg").unwrap();
    let aa = r.snapshot(&akey).unwrap();
    let bb = r.snapshot(&bkey).unwrap();
    r.cache_parsed(&aa, outcome("A-original")).unwrap();
    r.cache_parsed(&bb, outcome("B-original")).unwrap();
    assert_eq!(aa.bytes.as_slice(), &[11; 4]);
    assert_eq!(bb.bytes.as_slice(), &[22; 4]);
    let b2 = r.replace("B", "opfs/B", vec![source("dir/plan.dwg", 33)], Default::default()).unwrap();
    assert!(r.cache_parsed(&bb, outcome("B-late")).is_err());
    assert_eq!(r.snapshot(&b2.key("dir/plan.dwg").unwrap()).unwrap().bytes.as_slice(), &[33; 4]);
    r.clear("B");
    assert_eq!(r.snapshot(&akey).unwrap().bytes.as_slice(), &[11; 4]);
    assert_eq!(r.take_parsed(&akey).unwrap().unwrap().document.header.fingerprint_guid, "A-original");
    assert!(r.snapshot(&bkey).is_err());
}
