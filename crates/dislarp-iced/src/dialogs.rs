//! Dialogs over the dimmed window, drawn in the kit's frame
//! ([`crate::dialog`]): Delete's confirmation and the question before
//! following a masked link.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use dislarp_core::application::Action;
use iced::{
    Element, Length, Task,
    keyboard::key,
    widget::{Space, column, container, row, text},
};

use crate::{
    app::{App, Message},
    controls::{Kind, action},
    ctx::Ctx,
    dialog::{CONFIRM_WIDTH, dialog},
    fonts::{BOLD, MEDIUM},
};

/// The dialogs' closing clocks, kept outside the widget tree so a view
/// rebuilt while closing still knows which phase it is in.
#[derive(Default)]
struct Closing {
    /// When the exit began, how long it takes, and what was closing.
    delete: Option<(Instant, Duration, String)>,
    leaving: Option<(Instant, Duration, String)>,
}

thread_local! {
    static CLOSING: RefCell<Closing> = RefCell::new(Closing::default());
}

fn closing<R>(with: impl FnOnce(&mut Closing) -> R) -> R {
    CLOSING.with(|cell| with(&mut cell.borrow_mut()))
}

/// Whether the delete confirmation for `item` is playing its exit.
pub(crate) fn delete_closing_for(item: Option<&str>) -> bool {
    closing(|closing| {
        closing
            .delete
            .as_ref()
            .is_some_and(|(_, _, key)| item == Some(key.as_str()))
    })
}

/// Whether the masked-link question for `link` is playing its exit.
pub(crate) fn leaving_closing_for(link: Option<&str>) -> bool {
    closing(|closing| {
        closing
            .leaving
            .as_ref()
            .is_some_and(|(_, _, key)| link == Some(key.as_str()))
    })
}

fn done(closing: Option<(Instant, Duration, String)>) -> bool {
    closing.is_some_and(|(started, duration, _)| {
        started.elapsed() >= duration.saturating_sub(Duration::from_millis(8))
    })
}

fn spec(reduced: bool, theme: &crate::theme::Theme) -> Option<crate::widgets::reveal::RevealSpec> {
    crate::app::layers::dialog_spec(reduced, theme.chat)
}

/// The dialogs' answers.
#[derive(Clone, Debug)]
pub enum Event {
    /// The delete confirmation's answers.
    ConfirmDelete,
    CancelDelete,
    /// The delete confirmation's exit finished.
    DeleteGone,
    /// The question before a masked link: visit it, or go back.
    Leave(bool),
    /// The masked-link question's exit finished.
    LeaveGone,
}

/// What each answer does.
pub fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::ConfirmDelete => {
            if delete_closing_for(app.client.state().confirm_delete.as_deref()) {
                return Task::none();
            }
            closing(|closing| closing.delete = None);
            app.client.dispatch(Action::ConfirmDelete);
            Task::batch([app.sync(), crate::composer::refocus(app)])
        }
        Event::CancelDelete => {
            if delete_closing_for(app.client.state().confirm_delete.as_deref()) {
                return Task::none();
            }
            if let Some(spec) = spec(app.layout.reduced_motion(), &app.theme)
                && let Some(item) = app.client.state().confirm_delete.clone()
            {
                closing(|closing| {
                    closing.delete = Some((Instant::now(), spec.exit_duration, item));
                });
                return crate::after(
                    spec.exit_duration.saturating_add(Duration::from_millis(20)),
                    Message::Dialog(Event::DeleteGone),
                );
            }
            app.client.dispatch(Action::CancelDelete);
            Task::batch([app.sync(), crate::composer::refocus(app)])
        }
        Event::DeleteGone => {
            if !closing(|closing| done(closing.delete.clone())) {
                return Task::none();
            }
            closing(|closing| closing.delete = None);
            let open = app.client.state().confirm_delete.is_some();
            if open {
                app.client.dispatch(Action::CancelDelete);
            }
            Task::batch([app.sync(), crate::composer::refocus(app)])
        }
        Event::Leave(visit) => leave(app, visit),
        Event::LeaveGone => {
            if !closing(|closing| done(closing.leaving.clone())) {
                return Task::none();
            }
            closing(|closing| closing.leaving = None);
            app.leaving = None;
            Task::none()
        }
    }
}

/// The confirmation's keys: Escape cancels, Enter does what the focused
/// button does, Tab and the side arrows go round the two buttons.
pub fn confirm_key(app: &mut App, named: Option<key::Named>) -> Task<Message> {
    if delete_closing_for(app.client.state().confirm_delete.as_deref()) {
        return Task::none();
    }
    match named {
        Some(key::Named::Escape) => app.update(Message::Dialog(Event::CancelDelete)),
        Some(key::Named::Enter) => {
            if app.confirm_focus {
                app.update(Message::Dialog(Event::ConfirmDelete))
            } else {
                app.update(Message::Dialog(Event::CancelDelete))
            }
        }
        Some(key::Named::Tab | key::Named::ArrowLeft | key::Named::ArrowRight) => {
            app.confirm_focus = !app.confirm_focus;
            Task::none()
        }
        _ => Task::none(),
    }
}

/// Delete's confirmation over the dimmed window: the question, the
/// message as it shows, Cancel and Delete (focused when `focus`, as it is
/// first). A click on the dimmed window cancels; nothing under it takes a
/// key.
pub fn delete_view(focus: bool, cx: Ctx<'_>) -> Option<Element<'_, Message>> {
    let state = cx.state;
    let item = state.confirm_delete.as_ref()?;
    let message = state.message(item);
    let theme = cx.look.theme;
    let line = theme.line;
    let mut body = column![
        text("Delete Message").size(20).font(BOLD).color(theme.text),
        text("Are you sure you want to delete this message?")
            .size(15)
            .color(theme.secondary),
    ]
    .spacing(12)
    .padding(16);
    if let Some(message) = message {
        body = body.push(
            container(
                column![
                    text(message.author.clone()).font(MEDIUM).color(theme.text),
                    text(message.body.clone())
                        .color(theme.text)
                        .wrapping(text::Wrapping::WordOrGlyph),
                ]
                .spacing(2),
            )
            .padding(12)
            .width(Length::Fill)
            .max_height(160)
            .clip(true)
            .style(move |_| container::Style {
                border: crate::style::edge(line, 6.0),
                ..Default::default()
            }),
        );
    }
    body = body.push(
        row![
            Space::new().width(Length::Fill),
            action(
                theme,
                "Cancel",
                Kind::Ghost,
                Some(Message::Dialog(Event::CancelDelete))
            )
            .ring(!focus),
            action(
                theme,
                "Delete",
                Kind::Danger,
                Some(Message::Dialog(Event::ConfirmDelete))
            )
            .ring(focus),
        ]
        .spacing(8),
    );
    Some(dialog(
        theme,
        body.into(),
        CONFIRM_WIDTH,
        Message::Dialog(Event::CancelDelete),
    ))
    .map(|dialog| {
        let closing = delete_closing_for(cx.state.confirm_delete.as_deref());
        reveal_dialog(dialog, !closing, cx, Event::DeleteGone)
    })
}

/// The question before following a masked link (one whose words aren't
/// where it goes): where it goes, Go back and Visit site. Escape goes back,
/// Enter visits.
pub fn leaving_view<'a>(link: Option<&'a str>, cx: Ctx<'a>) -> Option<Element<'a, Message>> {
    let link = link?;
    let theme = cx.look.theme;
    let sunken = theme.sunken;
    let body = column![
        text("Leaving Dislarp")
            .size(18)
            .font(BOLD)
            .color(theme.text),
        text("This link goes to").size(15).color(theme.secondary),
        text(dislarp_core::links::host(link))
            .size(17)
            .font(BOLD)
            .color(theme.text),
        container(
            text(link)
                .size(14)
                .color(theme.secondary)
                .wrapping(text::Wrapping::Glyph),
        )
        .padding([8, 10])
        .width(Length::Fill)
        .style(move |_| crate::style::rounded(sunken, 6)),
        row![
            Space::new().width(Length::Fill),
            action(
                theme,
                "Go back",
                Kind::Ghost,
                Some(Message::Dialog(Event::Leave(false)))
            ),
            action(
                theme,
                "Visit site",
                Kind::Primary,
                Some(Message::Dialog(Event::Leave(true)))
            ),
        ]
        .spacing(8),
    ]
    .spacing(12)
    .padding(20);
    Some(dialog(
        theme,
        body.into(),
        CONFIRM_WIDTH,
        Message::Dialog(Event::Leave(false)),
    ))
    .map(|dialog| {
        let closing = leaving_closing_for(Some(link));
        reveal_dialog(dialog, !closing, cx, Event::LeaveGone)
    })
}

/// `dialog` in its reveal when BetterAnimations is on and motion is
/// allowed; otherwise straight through.
fn reveal_dialog<'a>(
    dialog: Element<'a, Message>,
    shown: bool,
    cx: Ctx<'a>,
    gone: Event,
) -> Element<'a, Message> {
    match spec(cx.layout.reduced_motion(), cx.look.theme) {
        Some(spec) => crate::widgets::reveal_gone(dialog, shown, spec, Message::Dialog(gone)),
        None => dialog,
    }
}

/// The question's answer: the link opens, or not.
pub fn leave(app: &mut App, visit: bool) -> Task<Message> {
    if visit {
        closing(|closing| closing.leaving = None);
        if let Some(link) = app.leaving.take() {
            crate::browser::open(&link);
        }
        return Task::none();
    }
    if app.leaving.is_none() || leaving_closing_for(app.leaving.as_deref()) {
        return Task::none();
    }
    if let Some(spec) = spec(app.layout.reduced_motion(), &app.theme)
        && let Some(link) = app.leaving.clone()
    {
        closing(|closing| closing.leaving = Some((Instant::now(), spec.exit_duration, link)));
        return crate::after(
            spec.exit_duration.saturating_add(Duration::from_millis(20)),
            Message::Dialog(Event::LeaveGone),
        );
    }
    closing(|closing| closing.leaving = None);
    app.leaving = None;
    Task::none()
}

/// An emoji to pick in a form: 40 px on a sunken ground, the emoji chosen
/// (`key`) or a smile with a plus, and with one, a small badge on its
/// corner that takes it off.
pub fn emoji_slot<'a>(
    ctx: crate::ctx::Ctx<'a>,
    key: Option<&'a str>,
    pick: Message,
    remove: Message,
) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    let face: Element<'a, Message> = match key {
        Some(key) => crate::suggest::emoji_face(ctx, key, 22),
        None => ctx
            .look
            .glyph(crate::pictures::Icon::SmilePlus, 20, theme.secondary)
            .into(),
    };
    let pick = iced::widget::button(container(face).center(40))
        .padding(0)
        .width(40)
        .height(40)
        .on_press(pick)
        .style(crate::controls::lit_style(
            Some(theme.sunken),
            theme.hover,
            6.0,
        ));
    if key.is_none() {
        return pick.into();
    }
    let (faint, danger, raised) = (theme.faint, theme.danger, theme.raised);
    let remove = iced::widget::button(
        container(ctx.look.glyph(crate::pictures::Icon::X, 10, theme.text)).center(14),
    )
    .padding(0)
    .width(18)
    .height(18)
    .on_press(remove)
    .style(move |_, status| iced::widget::button::Style {
        background: Some(
            if crate::controls::lights(status) {
                danger
            } else {
                faint
            }
            .into(),
        ),
        border: iced::Border {
            color: raised,
            width: 2.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    });
    iced::widget::stack![pick, crate::controls::placed(remove, 28.0, 0.0)].into()
}
