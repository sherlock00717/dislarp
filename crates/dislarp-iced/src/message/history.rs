//! The Message Edit History modal: Vencord's HistoryModal. Each tab is one
//! edit state with its timestamp (the first is the time logging began, and
//! a disabled "not logged" tab appears when the original predates it), and
//! the selected tab shows that wording.

use iced::{
    Element, Length, Task,
    widget::{Space, button, column, container, row, text, tooltip},
};

use crate::{
    app::{App, Message},
    controls::{Kind, action, tip},
    ctx::Ctx,
    dialog::dialog,
    fonts::{BOLD, MEDIUM, REGULAR},
};

/// How wide the modal is.
const WIDTH: f32 = 560.0;

/// The open modal, if any: the message's item and the tab selected.
#[derive(Default)]
pub struct History {
    pub item: Option<String>,
    pub tab: usize,
    /// The Message Logger's change count last acted on, so a clear from
    /// Settings also redraws the drawn rows.
    pub logger_seen: u64,
}

impl History {
    pub fn is_open(&self) -> bool {
        self.item.is_some()
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Open(String),
    Select(usize),
    Close,
}

pub fn update(app: &mut App, event: Event) -> Task<Message> {
    match event {
        Event::Open(item) => {
            app.history.item = Some(item);
            // Start on the current wording, as Vencord's modal does.
            app.history.tab = usize::MAX;
            crate::composer::refocus(app)
        }
        Event::Select(tab) => {
            app.history.tab = tab;
            Task::none()
        }
        Event::Close => {
            app.history.item = None;
            Task::none()
        }
    }
}

/// The open modal, drawn over the dimmed window.
pub fn view<'a>(history: &'a History, cx: Ctx<'a>) -> Option<Element<'a, Message>> {
    let item = history.item.as_deref()?;
    let message = cx.state.message(item)?;
    let theme = cx.look.theme;
    let edits = dislarp_core::message_logger::edits(item);
    let now = dislarp_core::clock::now_ms() / 1000;
    let twelve = cx.layout.prefs.twelve_hour_clock;
    let started = dislarp_core::message_logger::started_ms(item)
        .map(|ms| ms / 1000)
        .unwrap_or(message.timestamp);
    let mut contents: Vec<String> = edits.iter().map(|edit| edit.content.clone()).collect();
    contents.push(message.body.clone());
    // As Vencord's modal: a timestamp for the first logged edit and each edit,
    // or the message's own time when no edit was logged.
    let mut stamps: Vec<u64> = Vec::new();
    if edits.is_empty() {
        stamps.push(message.timestamp);
    } else {
        stamps.push(started);
        for edit in &edits {
            stamps.push(edit.timestamp_ms / 1000);
        }
    }
    let last = contents.len().saturating_sub(1);
    let tab = history.tab.min(last);
    let not_logged = message.timestamp != 0 && started != 0 && started != message.timestamp;
    let mut tabs = row![].spacing(6);
    if not_logged {
        let disabled = tooltip(
            button(
                text(dislarp_core::clock::sent(
                    message.timestamp,
                    now,
                    twelve,
                    false,
                ))
                .size(12)
                .color(theme.muted),
            )
            .padding([4, 8])
            .style(crate::controls::ink_style(theme.muted, theme.muted)),
            tip(
                theme,
                "This edit state was not logged so it can't be displayed.",
            ),
            tooltip::Position::Top,
        )
        .gap(4);
        tabs = tabs.push(disabled);
    }
    for (index, stamp) in stamps.iter().enumerate() {
        let label = dislarp_core::clock::sent(*stamp, now, twelve, false);
        let selected = index == tab;
        let ink = if selected {
            theme.accent
        } else {
            theme.secondary
        };
        tabs = tabs.push(
            button(
                text(label)
                    .size(12)
                    .font(if selected { BOLD } else { MEDIUM })
                    .color(ink),
            )
            .padding([4, 8])
            .on_press(Message::History(Event::Select(index)))
            .style(crate::controls::ink_style(ink, theme.text)),
        );
    }
    let shown = contents
        .get(tab)
        .or_else(|| contents.last())
        .cloned()
        .unwrap_or_default();
    let body = column![
        text("Message Edit History")
            .size(20)
            .font(BOLD)
            .color(theme.text),
        container(tabs).width(Length::Fill).padding([4, 0]),
        container(
            text(shown)
                .size(15)
                .font(theme.font("body", REGULAR))
                .color(theme.text)
                .wrapping(text::Wrapping::WordOrGlyph),
        )
        .width(Length::Fill)
        .padding(12)
        .style(move |_| crate::style::rounded(theme.sunken, 6)),
        row![
            Space::new().width(Length::Fill),
            action(
                theme,
                "Close",
                Kind::Primary,
                Some(Message::History(Event::Close))
            ),
        ],
    ]
    .spacing(12)
    .padding(20);
    Some(dialog(
        theme,
        body.into(),
        WIDTH,
        Message::History(Event::Close),
    ))
}
