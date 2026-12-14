//! Ressalvas do B9: a navegação sincroniza a paleta e preserva o estado salvo.
use super::*;

fn abrir(app: &mut OpenCADStudio, session: &Session, folha: usize) -> usize {
    let task = app.project_open_sheet(&session.manifest.sheets[folha].id.to_string());
    drive(app, task);
    app.active_tab
}

fn pulso(app: &mut OpenCADStudio) {
    let task = app.on_tick(iced::time::Instant::now());
    drive(app, task);
}

#[test]
fn b9_navegacao_e_zoom_do_painel_atualizam_o_estado_da_paleta_propriedades() {
    let (_dir, mut app) = fixture(4);
    let session = app.palettes.electrical.project.session.clone().unwrap();
    // Inclui a primeira abertura e a volta para uma folha já aberta.
    for passo in 0..5 {
        let task = app.project_command(
            if passo == 0 { "AESURF" } else { "AESURFCONT" },
            if passo == 0 { "CR100" } else { "" },
        );
        drive(&mut app, task);
        let i = app.active_tab;
        let key = drawing::read(&app.tabs[i].scene.session.document)
            .schematic
            .components[0]
            .key;
        let handle = document::Handle::new(key);
        let panel = &app.tabs[i].properties;
        assert_eq!(
            panel.source_handles,
            vec![handle],
            "a paleta deve acompanhar a ocorrência {passo}"
        );
        assert_ne!(panel.title, crate::t!("No selection").as_ref());
        assert!(
            !panel.sections.is_empty(),
            "as propriedades do componente devem estar disponíveis"
        );
    }
    let i = abrir(&mut app, &session, 0);
    let key = drawing::read(&app.tabs[i].scene.session.document)
        .schematic
        .components[0]
        .key;
    // Uma seleção anterior não deve transformar o destino em seleção múltipla.
    let outro = app.tabs[i]
        .scene
        .session
        .document
        .entities()
        .find(|e| e.common().handle.value() != key)
        .unwrap()
        .common()
        .handle;
    app.tabs[i].scene.session.deselect_all();
    app.tabs[i].scene.select_entities(&[outro]);
    app.refresh_properties();
    app.electrical(i, Request::ZoomTo(key));
    assert_eq!(
        app.tabs[i].properties.source_handles,
        vec![document::Handle::new(key)]
    );
    assert_ne!(
        app.tabs[i].properties.title,
        crate::t!("No selection").as_ref()
    );
}

#[test]
fn b9_ciclo_e_zoom_do_painel_nao_sujam_folhas_nem_bloqueiam_aexref() {
    let (_dir, mut app) = fixture(4);
    let session = app.palettes.electrical.project.session.clone().unwrap();
    let mut bases = BTreeMap::new();
    for folha in 0..4 {
        let i = abrir(&mut app, &session, folha);
        pulso(&mut app);
        assert!(!app.tabs[i].dirty);
        bases.insert(
            app.tabs[i].id,
            ocs_save::serialize_document(&app.tabs[i].scene.session.document, "dwg").unwrap(),
        );
    }
    for passo in 0..5 {
        let task = app.project_command(
            if passo == 0 { "AESURF" } else { "AESURFCONT" },
            if passo == 0 { "CR100" } else { "" },
        );
        drive(&mut app, task);
        let i = app.active_tab;
        let camera = app.tabs[i].scene.epochs.camera_generation;
        pulso(&mut app);
        assert_eq!(app.tabs[i].scene.epochs.camera_generation, camera);
        assert!(
            !app.tabs[i].dirty,
            "navegar e receber o pulso não pode sujar a folha, passo {passo}"
        );
        assert_eq!(
            ocs_save::serialize_document(&app.tabs[i].scene.session.document, "dwg").unwrap(),
            bases[&app.tabs[i].id],
            "navegar não deve reescrever o conteúdo residente"
        );
        let key = drawing::read(&app.tabs[i].scene.session.document)
            .schematic
            .components[0]
            .key;
        app.electrical(i, Request::ZoomTo(key));
        pulso(&mut app);
        assert!(
            !app.tabs[i].dirty,
            "Zoom em também deve preservar a folha salva"
        );
        assert!(!app.project_has_dirty(&session));
    }
    let task = app.project_references(false).unwrap();
    drive(&mut app, task);
    assert!(
        app.palettes.electrical.project.error.is_none(),
        "AEXREF deve executar: {:?}",
        app.palettes.electrical.project.error
    );

    let i = app.active_tab;
    let key = drawing::read(&app.tabs[i].scene.session.document)
        .schematic
        .components[0]
        .key;
    // Um zoom genérico anterior, ainda sem pulso, continua exigindo salvar.
    app.tabs[i].scene.fit_all();
    app.electrical(i, Request::ZoomTo(key));
    assert!(app.tabs[i].dirty);
    let task = app.project_save_all();
    drive(&mut app, task);
    assert!(!app.tabs[i].dirty);
    // E um zoom genérico posterior continua sendo observado pelo pulso.
    app.tabs[i].scene.fit_all();
    pulso(&mut app);
    assert!(app.tabs[i].dirty);
    let task = app.project_save_all();
    drive(&mut app, task);
    assert!(!app.tabs[i].dirty);
    app.electrical(
        i,
        Request::EditComponent {
            key,
            values: vec![("DESC1".into(), "Edição pendente".into())],
        },
    );
    app.electrical(i, Request::ZoomTo(key));
    pulso(&mut app);
    assert!(
        app.tabs[i].dirty,
        "aproximar não pode limpar uma edição pendente"
    );
    assert!(app.project_has_dirty(&session));
    let task = app.project_references(false).unwrap();
    drive(&mut app, task);
    assert!(
        app.command_line.last_error.is_some(),
        "AEXREF ainda deve recusar conteúdo não salvo"
    );
}
