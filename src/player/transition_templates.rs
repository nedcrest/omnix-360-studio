//! Transition templates in the Transitions panel (gap 25c): the panel's
//! join saved under a name into the program's library (`template`), and
//! any saved one put on the join, both tabs alike.

use super::transitions_panel::tiles_of;
use super::{App, Message, tip};
use crate::model::ops::{Op, cuts::CutOp};
use crate::template::{self, Template};
use iced::widget::{button, column, row, text, text_input, tooltip};
use iced::{Element, Length, Task};

#[derive(Clone, Debug)]
pub enum TemplateMsg {
    /// Put the named one on the panel's join.
    Apply(String),
    /// The name being typed to save the join under, and saving it.
    Name(String),
    Save,
    /// Take one out of the library: asked first, then answered.
    Remove(String),
    Removed(String, bool),
    /// Removed, and taken off the joins of this edit it's on (one step).
    RemovedEverywhere(String),
}

impl App {
    pub(super) fn on_template(&mut self, message: TemplateMsg) -> Task<Message> {
        match message {
            TemplateMsg::Apply(name) => {
                let Some(cut) = self.join_index().map(|i| self.edit.cuts[i].id) else { return Task::none() };
                match template::load(&name) {
                    Ok(template) => {
                        self.op(Op::Cut(CutOp::Template { cut, template }));
                    }
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
            }
            TemplateMsg::Name(name) => self.template_name = name,
            TemplateMsg::Save => {
                let Some(i) = self.join_index() else { return Task::none() };
                let t = Template::to_save(&self.edit.cuts, i);
                match template::save(&self.template_name, &t) {
                    Ok(()) => {
                        self.save_status = Some(format!("Template «{}» saved", self.template_name.trim()));
                        self.template_name.clear();
                        self.reread_templates();
                    }
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
            }
            // A stinger goes from everywhere: the library, its file, the bin,
            // and every place in this edit (the user, 2026-11-27).
            TemplateMsg::Remove(name) if self.stinger_templates.iter().any(|(n, _)| *n == name) => {
                let t = template::load(&name).unwrap_or_default();
                let (on, put) = (t.used_on(&self.edit.cuts).len(), t.inserted_in(&self.edit.cuts).len());
                let places = match (on, put) {
                    (0, 0) => String::new(),
                    _ => format!(" and from this edit: on {on} join{}, put in {put} time{}", if on == 1 { "" } else { "s" }, if put == 1 { "" } else { "s" }),
                };
                let text = format!("Remove the stinger «{name}»? It goes from the library (its file deleted){places}. Ctrl+Z brings back the edit's, not the library's.");
                let answers = vec![("Remove it everywhere".to_owned(), Message::Template(TemplateMsg::RemovedEverywhere(name.clone())))];
                return self.ask(super::ask::Ask { title: "Remove the stinger".to_owned(), text, answers, cancel: Message::Template(TemplateMsg::Removed(name, false)), field: None });
            }
            TemplateMsg::Remove(name) => {
                // The joins it's on said, and offered too (gap 130).
                let used = template::load(&name).map(|t| t.used_on(&self.edit.cuts).len()).unwrap_or(0);
                let mut answers = vec![("Remove the template".to_owned(), Message::Template(TemplateMsg::Removed(name.clone(), true)))];
                let text = if used == 0 {
                    format!("Take «{name}» out of the templates?")
                } else {
                    answers.push(("Remove it, and take it off those joins".to_owned(), Message::Template(TemplateMsg::RemovedEverywhere(name.clone()))));
                    format!("«{name}» is on {used} join{} of this edit. Put on, it's a copy there: removing the template leaves them as they are, unless you take it off them too.", if used == 1 { "" } else { "s" })
                };
                return self.ask(super::ask::Ask { title: "Remove the template".to_owned(), text, answers, cancel: Message::Template(TemplateMsg::Removed(name, false)), field: None });
            }
            TemplateMsg::RemovedEverywhere(name) => {
                if let Ok(t) = template::load(&name) {
                    // By id: deleting a cut put in moves the others' places.
                    let ids = |is: Vec<usize>, cuts: &[crate::project::Cut]| is.into_iter().map(|i| cuts[i].id).collect::<Vec<_>>();
                    let (joins, put) = (ids(t.used_on(&self.edit.cuts), &self.edit.cuts), ids(t.inserted_in(&self.edit.cuts), &self.edit.cuts));
                    self.edit.begin();
                    for cut in joins {
                        let ops = if t.stinger.is_some() { vec![CutOp::Stinger { cut, stinger: None }] } else { vec![CutOp::Transition { cut, look: None }, CutOp::Crossfade { cut, seconds: 0.0 }] };
                        for op in ops {
                            self.op(Op::Cut(op));
                        }
                    }
                    for cut in put {
                        self.op(Op::Cut(CutOp::Delete { cut }));
                    }
                    self.edit.commit();
                }
                if self.stinger_pick.as_deref() == Some(name.as_str()) {
                    self.stinger_pick = None;
                }
                return self.on_template(TemplateMsg::Removed(name, true));
            }
            TemplateMsg::Removed(name, true) => {
                if let Err(e) = template::remove(&name) {
                    self.error = Some(format!("{e:#}"));
                }
                self.reread_templates();
            }
            TemplateMsg::Removed(_, false) => {}
        }
        Task::none()
    }

    /// The template list read again, its stingers too.
    pub(super) fn reread_templates(&mut self) {
        (self.templates, self.stinger_templates) = (template::names(), template::stingers());
    }

    /// The saved templates to put on the join, and its own to save.
    pub(super) fn templates_section(&self) -> Element<'_, Message> {
        let to = |m: TemplateMsg| Message::Template(m);
        // A stinger's template is in its own list on the Stingers tab.
        let named = self.templates.iter().filter(|name| !self.stinger_templates.iter().any(|(n, _)| n == *name)).map(|name| {
            let put = tip(button(text(name.clone()).size(13)).padding([6, 10]).style(button::secondary).on_press(to(TemplateMsg::Apply(name.clone()))), text("Put on this join: its overlap, out and in"), tooltip::Position::Left);
            let off = tip(button(text("✕").size(11)).padding([1, 5]).style(button::text).on_press(to(TemplateMsg::Remove(name.clone()))), text("Take out of the templates"), tooltip::Position::Top);
            row![put, off].spacing(0).into()
        });
        let name = text_input("Name", &self.template_name).size(13).on_input(|s| Message::Template(TemplateMsg::Name(s))).on_submit(to(TemplateMsg::Save)).width(Length::Fill);
        let save = button(text("Save").size(13)).style(super::transitions_panel::action).on_press_maybe((!self.template_name.trim().is_empty()).then_some(to(TemplateMsg::Save)));
        let save = tip(save, text("This join's overlap, out and in as a template for any edit (the same name is replaced)"), tooltip::Position::Top);
        column![tiles_of(named), row![name, save].spacing(6)].spacing(8).into()
    }
}
