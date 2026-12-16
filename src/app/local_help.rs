//! Manual local. Os destinos do Markdown passam exclusivamente pelo catálogo embutido.
use super::{Message, ModalKind, OpenCADStudio};
use crate::ui::message::HelpMsg;
use iced::widget::{
    button, column, container, markdown, operation, row, scrollable, text, text_input, Id,
};
use iced::{Element, Fill, Task};
use ocs_commands::help::{lookup, Page, PAGES};
use std::fmt::Write;

const SEARCH: &str = "local-help-search";
const BODY: &str = "local-help-body";
const PAGE_SIZE: usize = 30;

pub(super) struct Help {
    query: String,
    offset: usize,
    page: Option<&'static Page>,
    content: markdown::Content,
    /// O diálogo em janela própria sobre o qual a ajuda é desenhada (F2-05).
    /// Desenhada na janela principal, ela ficaria atrás do formulário.
    over: Option<ModalKind>,
    /// O espaço do artigo com a moldura do modal: [`HELP_PAGE`], ou menos
    /// quando a tela não comporta a janela com ele (F2-05).
    page_size: iced::Size,
    /// Onde estava a janela do diálogo antes de a ajuda a mover para caber
    /// na tela (coordenadas lógicas), para voltar ao fechar.
    restore_at: Option<(iced::window::Id, iced::Point)>,
}

/// Espaço que a ajuda pede à janela do diálogo: o artigo (800 × 580) com a
/// moldura do modal.
const HELP_PAGE: iced::Size = iced::Size::new(840.0, 660.0);
/// A moldura do modal em volta do artigo, dentro de [`HELP_PAGE`].
const HELP_CHROME: iced::Size = iced::Size::new(40.0, 80.0);
/// Folga entre a janela com a ajuda e a borda do monitor.
const SCREEN_MARGIN: f32 = 24.0;
/// O menor artigo que ainda se lê; abaixo disso a janela fica maior que a tela.
const HELP_MIN: iced::Size = iced::Size::new(420.0, 300.0);

fn kind(page: &Page) -> String {
    if page.variable {
        crate::tr!("local-help", "variable")
    } else {
        crate::tr!("local-help", "command")
    }
}

fn article(page: &Page, language: &str) -> String {
    let source = page.source(language);
    let (fields, body) = source
        .strip_prefix("---\n")
        .and_then(|s| s.split_once("\n---\n"))
        .unwrap_or(("", source));
    let mut out = format!("# {}\n\n{}\n\n", page.name, kind(page));
    let mut related = "";
    for line in fields.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let title = match key {
            "summary" => {
                let _ = writeln!(out, "{value}\n");
                continue;
            }
            "related" => {
                related = value;
                continue;
            }
            "ribbon" => crate::tr!("local-help", "ribbon"),
            "type" => crate::tr!("local-help", "type"),
            "saved" => crate::tr!("local-help", "saved"),
            "default" => crate::tr!("local-help", "default"),
            _ => continue,
        };
        let _ = writeln!(out, "**{title}**  {value}\n");
    }
    out.push_str(body);
    if !related.is_empty() {
        let _ = writeln!(out, "\n\n## {}\n", crate::tr!("local-help", "related"));
        for name in related.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            let _ = write!(out, "[{name}]({name})   ");
        }
    }
    out
}

impl Help {
    fn matching(&self) -> Vec<&'static Page> {
        let query = self.query.trim().to_ascii_uppercase();
        let mut result: Vec<_> = PAGES.iter().filter(|p| p.name.contains(&query)).collect();
        result.sort_by_key(|p| (p.name != query, !p.name.starts_with(&query)));
        result
    }

    fn view<'a>(&'a self, theme: &'a iced::Theme) -> Element<'a, Message> {
        let search = text_input(&crate::tr!("local-help", "search"), &self.query)
            .id(SEARCH)
            .on_input(|s| Message::Help(HelpMsg::Search(s)))
            .on_submit(Message::Help(HelpMsg::First));
        let controls = row![
            button(text(crate::tr!("local-help", "index")))
                .on_press(Message::Help(HelpMsg::Search(String::new()))),
            search
        ]
        .spacing(10)
        .align_y(iced::Center);
        let body: Element<'a, Message> = if self.page.is_some() {
            markdown::view(
                self.content.items(),
                markdown::Settings::with_text_size(15, theme),
            )
            .map(|target| Message::Help(HelpMsg::Open(target)))
        } else {
            let matches = self.matching();
            let mut list = column![].spacing(5);
            if matches.is_empty() {
                list = list.push(text(crate::tr!("local-help", "empty")));
            } else {
                let pages = matches.len().div_ceil(PAGE_SIZE);
                let current = self.offset / PAGE_SIZE;
                list = list.push(
                    row![
                        button(text(crate::tr!("local-help", "previous"))).on_press_maybe(
                            (current > 0)
                                .then(|| Message::Help(HelpMsg::Index(self.offset - PAGE_SIZE)))
                        ),
                        text(format!("{} / {pages}", current + 1)),
                        button(text(crate::tr!("local-help", "next"))).on_press_maybe(
                            (current + 1 < pages)
                                .then(|| Message::Help(HelpMsg::Index(self.offset + PAGE_SIZE)))
                        )
                    ]
                    .spacing(12)
                    .align_y(iced::Center),
                );
                for page in matches.into_iter().skip(self.offset).take(PAGE_SIZE) {
                    let suffix = if page.variable {
                        "-System-Variable"
                    } else {
                        "-Command"
                    };
                    list = list.push(
                        button(row![text(page.name).width(Fill), text(kind(page))])
                            .width(Fill)
                            .style(button::secondary)
                            .on_press(Message::Help(HelpMsg::Open(format!(
                                "{}{suffix}",
                                page.name
                            )))),
                    );
                }
            }
            list.into()
        };
        column![
            controls,
            scrollable(container(body).width(Fill).padding([4, 16]))
                .id(BODY)
                .height(Fill)
        ]
        .spacing(12)
        .width(self.page_size.width - HELP_CHROME.width)
        .height(self.page_size.height - HELP_CHROME.height)
        .into()
    }
}

impl OpenCADStudio {
    pub(super) fn open_help(&mut self, topic: Option<&str>) -> Task<Message> {
        let page = topic.and_then(lookup);
        let source = page
            .map(|p| article(p, &crate::i18n::active_language_tag()))
            .unwrap_or_default();
        // Trocar de artigo mantém a janela em que a ajuda já está.
        let previous = self.local_help.as_ref().map(|h| h.over);
        let host = match previous {
            Some(over) => over.and_then(|kind| self.help_window(kind).map(|id| (kind, id))),
            None => self.help_host(),
        };
        let (page_size, restore_at) = self
            .local_help
            .as_ref()
            .map_or((HELP_PAGE, None), |h| (h.page_size, h.restore_at));
        self.local_help = Some(Help {
            query: String::new(),
            offset: 0,
            page,
            content: markdown::Content::parse(&source),
            over: host.map(|(kind, _)| kind),
            page_size,
            restore_at,
        });
        let mut tasks = vec![operation::focus(Id::new(SEARCH)), reset_scroll()];
        if let (Some((_, id)), None) = (host, previous) {
            // O formulário cede a frente: a ajuda é desenhada na janela dele,
            // que cresce para caber o artigo, sem passar da tela (onde está a
            // janela e o tamanho do monitor chegam em `HelpMsg::Fit`), e
            // recebe o foco.
            tasks.push(
                iced::window::position(id).then(move |at| {
                    iced::window::monitor_size(id).map(move |monitor| Message::Help(HelpMsg::Fit(id, at, monitor)))
                }),
            );
            tasks.push(iced::window::gain_focus(id));
        }
        Task::batch(tasks)
    }

    /// F2-05: a janela do diálogo cresce para a ajuda até o tamanho do
    /// monitor (com folga) e, se preciso, é movida para caber inteira. Sem
    /// gerenciador de janelas ninguém mais a reposicionaria.
    fn fit_help_window(
        &mut self,
        id: iced::window::Id,
        at: Option<iced::Point>,
        monitor: Option<iced::Size>,
    ) -> Task<Message> {
        let Some(kind) = self.local_help.as_ref().and_then(|h| h.over) else {
            return Task::none();
        };
        if self.help_window(kind) != Some(id) {
            return Task::none();
        }
        let frame = super::tool_windows::window_frame(kind);
        let mut page = HELP_PAGE;
        if let Some(m) = monitor.filter(|m| m.width > 0.0 && m.height > 0.0) {
            page.width = page.width.min(m.width - 2.0 * SCREEN_MARGIN - frame).max(HELP_MIN.width);
            page.height = page.height.min(m.height - 2.0 * SCREEN_MARGIN - frame).max(HELP_MIN.height);
        }
        if let Some(help) = self.local_help.as_mut() {
            help.page_size = page;
        }
        let resize = self.fit_tool_window_page(kind, Some(page));
        let (Some(at), Some(m)) = (at, monitor) else {
            return resize;
        };
        let Some(window) = self.windows.os_windows.iter_mut().find(|w| w.id == id) else {
            return resize;
        };
        // A janela já maior que a tela (de uma ajuda anterior, ou de outro
        // monitor) também é limitada a ela.
        let (w, h) = (
            window.placement.w.min((m.width - 2.0 * SCREEN_MARGIN).max(HELP_MIN.width + frame)),
            window.placement.h.min((m.height - 2.0 * SCREEN_MARGIN).max(HELP_MIN.height + frame)),
        );
        let shrink = (w < window.placement.w || h < window.placement.h).then(|| {
            window.placement.w = w;
            window.placement.h = h;
            iced::window::resize(id, iced::Size::new(w, h))
        });
        let resize = Task::batch([resize, shrink.unwrap_or_else(Task::none)]);
        // O monitor que contém o canto da janela (monitores lado a lado).
        let origin = iced::Point::new((at.x / m.width).floor() * m.width, (at.y / m.height).floor() * m.height);
        let fit = |pos: f32, start: f32, span: f32, size: f32| {
            let low = start + SCREEN_MARGIN;
            let high = start + span - SCREEN_MARGIN - size;
            if high < low { low } else { pos.clamp(low, high) }
        };
        let to = iced::Point::new(fit(at.x, origin.x, m.width, w), fit(at.y, origin.y, m.height, h));
        if (to.x - at.x).abs() < 0.5 && (to.y - at.y).abs() < 0.5 {
            return resize;
        }
        let scale = if window.scale.is_finite() && window.scale > 0.0 { window.scale } else { 1.0 };
        window.placement.x = to.x * scale;
        window.placement.y = to.y * scale;
        if let Some(help) = self.local_help.as_mut() {
            help.restore_at.get_or_insert((id, at));
        }
        Task::batch([resize, iced::window::move_to(id, to)])
    }

    /// Se a tecla da janela própria do diálogo `kind` é da ajuda: F1 sempre;
    /// Esc quando a ajuda está sobre esse diálogo.
    pub(super) fn help_takes_key(&self, kind: ModalKind, key: &str) -> bool {
        key == "F1" || (key == "ESCAPE" && self.local_help.as_ref().is_some_and(|h| h.over == Some(kind)))
    }

    /// F1 com o foco no formulário abre a ajuda sobre ele (o caso normal);
    /// Esc com a ajuda aberta fecha só a ajuda.
    pub(super) fn help_window_key(&mut self, id: iced::window::Id, key: &str) -> Task<Message> {
        if key == "ESCAPE" {
            return self.update_help(HelpMsg::Close);
        }
        self.windows.focused_window = Some(id);
        let topic = self.help_context();
        self.open_help(topic.as_deref())
    }

    /// A janela própria do diálogo `kind`, se ele estiver numa.
    fn help_window(&self, kind: ModalKind) -> Option<iced::window::Id> {
        self.windows
            .os_windows
            .iter()
            .find(|w| w.content == super::tool_windows::Detached::Tool(kind))
            .map(|w| w.id)
    }

    /// O diálogo em janela própria que está à frente: o da janela focada,
    /// o que tem o teclado ou, por último, o mais recente do desenho ativo.
    fn help_host(&self) -> Option<(ModalKind, iced::window::Id)> {
        if let Some(focused) = self.windows.focused_window {
            if let Some(w) = self.windows.os_windows.iter().find(|w| w.id == focused) {
                if let super::tool_windows::Detached::Tool(kind) = w.content {
                    return Some((kind, w.id));
                }
            }
        }
        for kind in [self.active_modal, self.tool_ui.tool_focus, self.windows.keyboard_tool]
            .into_iter()
            .flatten()
        {
            if let Some(id) = self.help_window(kind) {
                return Some((kind, id));
            }
        }
        let tab = self.tabs.get(self.active_tab).map(|t| t.id);
        self.tool_ui
            .tool_windows
            .iter()
            .rev()
            .filter(|t| t.tab.is_none() || t.tab == tab)
            .find_map(|t| self.help_window(t.kind).map(|id| (t.kind, id)))
    }

    /// Desenha a ajuda sobre o diálogo `kind` na janela própria dele.
    pub(super) fn local_help_over<'a>(
        &'a self,
        kind: ModalKind,
        base: Element<'a, Message>,
    ) -> Element<'a, Message> {
        match self.local_help.as_ref() {
            Some(help) if help.over == Some(kind) => crate::ui::modal::modal(
                base,
                crate::tr!("local-help"),
                help.view(&self.theme.active_theme),
                Message::Help(HelpMsg::Close),
                iced::Vector::ZERO,
                crate::ui::modal::ModalOptions::NOTICE,
            ),
            _ => base,
        }
    }

    pub(super) fn update_help(&mut self, msg: HelpMsg) -> Task<Message> {
        let Some(help) = self.local_help.as_mut() else {
            return Task::none();
        };
        match msg {
            HelpMsg::Close => {
                let closed = self.local_help.take();
                let over = closed.as_ref().and_then(|h| h.over);
                // A janela do diálogo volta ao tamanho e ao lugar que tinha,
                // com o foco nela.
                let mut tasks = vec![over.map_or_else(Task::none, |kind| self.fit_tool_window_page(kind, None))];
                if let Some((id, at)) = closed.and_then(|h| h.restore_at) {
                    if let Some(window) = self.windows.os_windows.iter_mut().find(|w| w.id == id) {
                        let scale = if window.scale.is_finite() && window.scale > 0.0 { window.scale } else { 1.0 };
                        window.placement.x = at.x * scale;
                        window.placement.y = at.y * scale;
                        tasks.push(iced::window::move_to(id, at));
                    }
                }
                if let Some(id) = over.and_then(|kind| self.help_window(kind)) {
                    self.windows.focused_window = Some(id);
                    tasks.push(iced::window::gain_focus(id));
                }
                tasks.push(if self.active_modal.is_some() || over.is_some() {
                    self.unfocus_widgets()
                } else {
                    self.focus_cmd_input()
                });
                return Task::batch(tasks);
            }
            HelpMsg::Fit(id, at, monitor) => return self.fit_help_window(id, at, monitor),
            HelpMsg::Open(name) => return self.open_help(Some(&name)),
            HelpMsg::Search(query) => {
                help.query = query;
                help.offset = 0;
                help.page = None;
            }
            HelpMsg::Index(offset) => {
                help.page = None;
                help.offset = offset;
            }
            HelpMsg::First => {
                if help.page.is_none() {
                    if let Some(page) = help.matching().first() {
                        let name = page.name;
                        return self.open_help(Some(name));
                    }
                }
            }
        }
        reset_scroll()
    }

    pub(super) fn with_local_help<'a>(
        &'a self,
        base: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let Some(help) = self.local_help.as_ref() else {
            return base;
        };
        // Sobre um diálogo em janela própria, a ajuda fica só lá.
        if help.over.is_some_and(|kind| self.help_window(kind).is_some()) {
            return base;
        }
        crate::ui::modal::modal(
            base,
            crate::tr!("local-help"),
            help.view(&self.theme.active_theme),
            Message::Help(HelpMsg::Close),
            self.modal_frame.modal_offset,
            crate::ui::modal::ModalOptions::NOTICE,
        )
    }
}

fn reset_scroll() -> Task<Message> {
    operation::scroll_to(Id::new(BODY), scrollable::AbsoluteOffset { x: 0., y: 0. })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::command_line::CommandLineMsg;
    use crate::ui::window::shortcuts::ShortcutMsg;

    #[test]
    fn f1_opens_the_active_command_without_cancelling_it() {
        for name in ["OCMSETUP", "OCMCOPY", "AEWIRE", "LINE"] {
            let mut app = OpenCADStudio::new_for_test();
            let _ = app.automation_op(r#"{"op":"new"}"#);
            let i = app.active_tab;
            if name == "OCMCOPY" {
                let session = &mut app.tabs[i].scene.session;
                session.document.header.insertion_units = 4;
                ocs_session::mechanical::apply_metric_profile(session).unwrap();
                let h = session
                    .document
                    .add_entity(document::EntityType::Line(document::entities::Line::new()))
                    .unwrap();
                ocs_session::mechanical::reference_part(
                    session,
                    &[h],
                    ocs_session::mechanical::PartInput {
                        code: "P1".into(),
                        ..Default::default()
                    },
                )
                .unwrap();
            }
            let _ = app.dispatch_command(name);
            assert_eq!(app.help_context().as_deref(), Some(name));
            let _ = app.update(Message::Shortcut(ShortcutMsg::Pressed("F1".into())));
            let help = app.local_help.as_ref().expect(name);
            assert_eq!(help.page.unwrap().name, name);
            assert!(matches!(
                help.content.items().first(),
                Some(markdown::Item::Heading(..))
            ));
            assert!(
                help.content
                    .items()
                    .iter()
                    .any(|it| matches!(it, markdown::Item::List { .. })),
                "{name}"
            );
            if name == "LINE" {
                assert!(help
                    .content
                    .items()
                    .iter()
                    .any(|it| matches!(it, markdown::Item::Table { .. })));
            }
            let _ = app.view_main();
            let _ = app.update(Message::CommandLine(CommandLineMsg::Escape));
            assert!(app.local_help.is_none());
            assert_eq!(app.tabs[i].active_cmd.as_ref().unwrap().name(), name);
        }
    }

    #[test]
    fn local_help_index_search_and_related_topics() {
        let mut app = OpenCADStudio::new_for_test();
        let _ = app.dispatch_command("HELP L");
        assert_eq!(app.local_help.as_ref().unwrap().page.unwrap().name, "LINE");
        let _ = app.update(Message::Help(HelpMsg::Close));
        let _ = app.dispatch_command("HELP NOSUCHTOPIC");
        assert!(app.local_help.as_ref().unwrap().page.is_none());
        let _ = app.update(Message::Help(HelpMsg::Search("osmode".into())));
        let _ = app.update(Message::Help(HelpMsg::First));
        let page = app.local_help.as_ref().unwrap().page.unwrap();
        assert_eq!(page.name, "OSMODE");
        assert!(page.variable);
        assert!(article(page, "en-US").contains("[OSNAP](OSNAP)"));
        let _ = app.update(Message::Help(HelpMsg::Open("OSNAP-Command".into())));
        assert_eq!(app.local_help.as_ref().unwrap().page.unwrap().name, "OSNAP");
        let _ = app.update(Message::Help(HelpMsg::Open("https://example.org".into())));
        assert!(app.local_help.as_ref().unwrap().page.is_none());
    }

    /// F2-05: com um diálogo na sua janela própria, F1 desenha a ajuda nessa
    /// janela (à frente do formulário), que cresce e volta ao tamanho ao fechar.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn help_opens_in_front_of_a_dialog_in_its_own_window() {
        use crate::ui::messages::ModalMsg;
        let mut app = OpenCADStudio::new_for_test();
        app.automation_op(r#"{"op":"new"}"#);
        app.windows.main_window = Some(iced::window::Id::unique());
        app.active_modal = Some(ModalKind::About);
        let _ = app.update_root(Message::Noop);
        let _ = app.update_root(Message::ToolWindow(
            ModalKind::About,
            Box::new(Message::Modal(ModalMsg::ContentResized(iced::Size::new(400.0, 300.0)))),
        ));
        let window = app.windows.os_windows.first().copied().expect("janela própria");
        let before = (window.placement.w, window.placement.h);
        app.windows.focused_window = app.windows.main_window;
        let _ = app.open_help(Some("AESYNCWIRETYPE"));
        assert_eq!(app.local_help.as_ref().unwrap().over, Some(ModalKind::About));
        // Onde está a janela e o monitor chegam do iced; sem eles, o tamanho
        // cheio da ajuda.
        let _ = app.update_help(HelpMsg::Fit(window.id, None, None));
        let grown = app.windows.os_windows.iter().find(|w| w.id == window.id).unwrap().placement;
        assert!(grown.w >= HELP_PAGE.width && grown.h >= HELP_PAGE.height, "{grown:?}");
        // O artigo está na janela do diálogo.
        let view = app.os_window_view(window.id).unwrap();
        let mut ui = iced_test::simulator::Simulator::with_size(
            iced::Settings::default(),
            (grown.w, grown.h),
            view,
        );
        assert!(ui.find(Id::new(SEARCH)).is_ok(), "a ajuda deve estar sobre o diálogo");
        drop(ui);
        // Trocar de artigo mantém a mesma janela.
        let _ = app.update_help(HelpMsg::Open("AELIVEUPDATE".into()));
        assert_eq!(app.local_help.as_ref().unwrap().over, Some(ModalKind::About));
        let _ = app.update_help(HelpMsg::Close);
        assert!(app.local_help.is_none());
        let back = app.windows.os_windows.iter().find(|w| w.id == window.id).unwrap().placement;
        assert_eq!((back.w, back.h), before);
        // Sem diálogo em janela própria, a ajuda continua na janela principal.
        let _ = app.update_root(Message::OsWindow(crate::ui::messages::OsWindowMsg::Key(window.id, "ESCAPE".into())));
        let _ = app.open_help(Some("AESYNCWIRETYPE"));
        assert_eq!(app.local_help.as_ref().unwrap().over, None);
    }

    /// F2-05: F1 com o foco no formulário (janela própria) abre a ajuda; a
    /// janela cresce só até a tela (Xvfb 1600 × 960, sem gerenciador de
    /// janelas) e é movida para caber inteira; Esc fecha a ajuda, devolve o
    /// tamanho e o lugar do formulário e o foco a ele.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn f2ad_help_from_a_dialog_window_fits_the_screen_and_esc_gives_the_form_back() {
        use crate::ui::messages::{ModalMsg, OsWindowMsg};
        let mut app = OpenCADStudio::new_for_test();
        app.automation_op(r#"{"op":"new"}"#);
        app.windows.main_window = Some(iced::window::Id::unique());
        app.active_modal = Some(ModalKind::About);
        let _ = app.update_root(Message::Noop);
        let _ = app.update_root(Message::ToolWindow(
            ModalKind::About,
            Box::new(Message::Modal(ModalMsg::ContentResized(iced::Size::new(400.0, 300.0)))),
        ));
        let id = app.windows.os_windows.first().expect("janela própria").id;
        {
            let w = app.windows.os_windows.iter_mut().find(|w| w.id == id).unwrap();
            w.scale = 1.0;
            w.placement.x = 496.0;
            w.placement.y = 307.0;
            w.placement.w = 669.0;
            w.placement.h = 381.0;
        }
        let at = iced::Point::new(496.0, 307.0);
        let monitor = iced::Size::new(1600.0, 960.0);
        // F1 na janela do formulário (não na principal) abre a ajuda sobre ele.
        app.windows.focused_window = Some(id);
        let _ = app.update_root(Message::OsWindow(OsWindowMsg::Key(id, "F1".into())));
        let help = app.local_help.as_ref().expect("F1 no formulário abre a ajuda");
        assert_eq!(help.over, Some(ModalKind::About));
        let _ = app.update_help(HelpMsg::Fit(id, Some(at), Some(monitor)));
        let p = app.windows.os_windows.iter().find(|w| w.id == id).unwrap().placement;
        assert!(p.x >= SCREEN_MARGIN && p.y >= SCREEN_MARGIN, "{p:?}");
        assert!(p.x + p.w <= monitor.width - SCREEN_MARGIN + 0.5, "{p:?}");
        assert!(p.y + p.h <= monitor.height - SCREEN_MARGIN + 0.5, "{p:?}");
        // Em 1600 × 960 o artigo cabe inteiro; a janela é que foi movida.
        let page = app.local_help.as_ref().unwrap().page_size;
        assert_eq!(page, HELP_PAGE);
        assert!(p.y < 307.0, "{p:?}");
        // Uma tela pequena: a janela ainda fica dentro dela.
        let _ = app.update_help(HelpMsg::Fit(id, Some(iced::Point::new(p.x, p.y)), Some(iced::Size::new(1024.0, 700.0))));
        let q = app.windows.os_windows.iter().find(|w| w.id == id).unwrap().placement;
        assert!(q.x + q.w <= 1024.0 - SCREEN_MARGIN + 0.5 && q.y + q.h <= 700.0 - SCREEN_MARGIN + 0.5, "{q:?}");
        let page = app.local_help.as_ref().unwrap().page_size;
        assert!(page.height < HELP_PAGE.height && page.height + super::super::tool_windows::window_frame(ModalKind::About) <= q.h + 0.5);
        // Esc na janela fecha a ajuda e devolve o formulário como estava.
        app.windows.focused_window = app.windows.main_window;
        let _ = app.update_root(Message::OsWindow(OsWindowMsg::Key(id, "ESCAPE".into())));
        assert!(app.local_help.is_none());
        assert!(app.windows.os_windows.iter().any(|w| w.id == id), "Esc fecha só a ajuda");
        assert!(app.tool_ui.tool_windows.iter().any(|t| t.kind == ModalKind::About));
        let back = app.windows.os_windows.iter().find(|w| w.id == id).unwrap().placement;
        assert_eq!((back.x, back.y, back.w, back.h), (496.0, 307.0, 669.0, 381.0));
        assert_eq!(app.windows.focused_window, Some(id), "o foco volta ao formulário");
    }

    /// F2-12: F1 num formulário do painel Gerenciador de projetos elétricos
    /// (sem comando ativo nem janela própria) abre o artigo do comando do
    /// formulário, não o índice.
    #[test]
    fn f2ad_f1_in_a_project_manager_form_opens_its_command() {
        for name in [
            "AEPROJECTPROPERTIES",
            "AESHEETPROPERTIES",
            "AENEWSHEET",
            "AENEWPROJECT",
            "AECOPYPROJECT",
            "AEPROJUPDATE",
            "AEIMPORTWDP",
            "AEPLACEFUNCTION",
            "AESURF",
        ] {
            let mut app = OpenCADStudio::new_for_test();
            app.palettes.electrical.project.state.form = Some(crate::ui::window::electrical_project::Form {
                command: name.into(),
                title: name.into(),
                fields: vec![],
                tabs: vec![],
                page: 0,
            });
            assert!(app.tabs[app.active_tab].active_cmd.is_none());
            let _ = app.update(Message::Shortcut(ShortcutMsg::Pressed("F1".into())));
            let help = app.local_help.as_ref().expect(name);
            assert_eq!(help.page.map(|p| p.name), Some(name), "{name}");
        }
    }
}
