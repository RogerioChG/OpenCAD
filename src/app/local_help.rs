//! Manual local. Os destinos do Markdown passam exclusivamente pelo catálogo embutido.
use super::{Message, OpenCADStudio};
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
}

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
        .width(800)
        .height(580)
        .into()
    }
}

impl OpenCADStudio {
    pub(super) fn open_help(&mut self, topic: Option<&str>) -> Task<Message> {
        let page = topic.and_then(lookup);
        let source = page
            .map(|p| article(p, &crate::i18n::active_language_tag()))
            .unwrap_or_default();
        self.local_help = Some(Help {
            query: String::new(),
            offset: 0,
            page,
            content: markdown::Content::parse(&source),
        });
        Task::batch([operation::focus(Id::new(SEARCH)), reset_scroll()])
    }

    pub(super) fn update_help(&mut self, msg: HelpMsg) -> Task<Message> {
        let Some(help) = self.local_help.as_mut() else {
            return Task::none();
        };
        match msg {
            HelpMsg::Close => {
                self.local_help = None;
                return if self.active_modal.is_some() {
                    self.unfocus_widgets()
                } else {
                    self.focus_cmd_input()
                };
            }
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
}
