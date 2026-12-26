//! A message's reaction chips, and the tooltip naming who reacted.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Mutex,
};

use dislarp_core::chat::{ChatMessage, Reacts};
use iced::{
    Alignment, Color, Element, Length,
    widget::{Row, container, mouse_area, row, text},
};

use crate::{
    app::Message,
    controls,
    fonts::{BOLD, MEDIUM},
    popover::{Popover, Side, Width},
    widgets::Pic,
};

use super::REACTION_EMOJI;

/// What a reaction's tooltip says, worded as Discord's client words it.
pub fn reaction_words(emoji: &str, names: &[String], count: usize) -> String {
    let others = count.saturating_sub(names.len());
    let more = match others {
        1 => "1 other".to_owned(),
        others => format!("{others} others"),
    };
    let people = match (names, others) {
        ([one], 0) => one.clone(),
        ([one], _) => format!("{one} and {more}"),
        ([one, two], 0) => format!("{one} and {two}"),
        ([one, two], _) => format!("{one}, {two}, and {more}"),
        ([one, two, three], 0) => format!("{one}, {two}, and {three}"),
        ([one, two, three, ..], _) => format!("{one}, {two}, {three}, and {more}"),
        _ => format!("{count} people"),
    };
    format!("{emoji} reacted by {people}")
}

/// A reaction's emoji as Discord's client names it: `:name:` for a custom
/// one, the first shortcode that's a word for a Unicode one.
pub fn emoji_shortcode(key: &str) -> String {
    if key.starts_with(':') && key.ends_with(':') && key.len() > 2 {
        return key.to_owned();
    }
    let codes = || {
        emojis::get(key)
            .into_iter()
            .flat_map(emojis::Emoji::shortcodes)
    };
    codes()
        .find(|code| code.starts_with(|c: char| c.is_ascii_alphanumeric()))
        .or_else(|| codes().next())
        .map_or_else(|| key.to_owned(), |code| format!(":{code}:"))
}

/// What reacting this account may do in row `index`'s timeline: the
/// channel's, or the thread's beside it.
pub fn reacts(ctx: crate::ctx::Ctx<'_>, index: usize) -> Reacts {
    let room = if index >= crate::timeline::ASIDE {
        ctx.lanes.aside.map(|aside| &aside.room)
    } else {
        ctx.state.selected.as_ref()
    };
    room.map_or(Reacts::None, |room| ctx.state.reacts_in(room))
}

/// A reaction chip's emoji's size, as Slint's.
const CHIP_EMOJI: f32 = 16.0;

/// How long a fresh chip waits, unbuilt, before it is forgotten.
const CHIP_READY_MS: u64 = 1_500;
/// How long a chip's entrance stays wrapped after it starts.
const CHIP_ACTIVE_SLACK_MS: u64 = 250;
/// The most reaction chips a stagger spaces out.
const CHIP_MAX_ORDER: u32 = 12;
/// How many messages' reaction sets are remembered.
const CHIP_TRACKED: usize = 512;

#[derive(Default)]
struct ChipFresh {
    order: u32,
    ready_until: u64,
    deadline: Option<u64>,
}

#[derive(Default)]
struct ChipState {
    initialized: bool,
    seen: HashSet<String>,
    fresh: HashMap<String, ChipFresh>,
}

#[derive(Default)]
struct ChipMotion {
    items: HashMap<String, ChipState>,
    queue: VecDeque<String>,
}

static CHIPS: Mutex<Option<ChipMotion>> = Mutex::new(None);

/// The stagger orders for the chips that just appeared on `item`'s message:
/// a message's first reaction set is its baseline (its row's own entrance
/// covers it), later additions enter, and the same key does not replay on
/// rebuilds, hover or scroll. `None` means draw the chip plainly.
fn chip_orders(
    item: &str,
    keys: &[&str],
    now_ms: u64,
    row_fresh: bool,
    duration_ms: u64,
) -> Vec<Option<u32>> {
    if item.is_empty() || keys.is_empty() {
        return Vec::new();
    }
    let mut guard = CHIPS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let state = guard.get_or_insert_with(ChipMotion::default);
    if !state.items.contains_key(item) {
        state.queue.push_back(item.to_owned());
        state.items.insert(item.to_owned(), ChipState::default());
        while state.queue.len() > CHIP_TRACKED {
            let Some(oldest) = state.queue.pop_front() else {
                break;
            };
            state.items.remove(&oldest);
        }
    }
    let entry = state
        .items
        .get_mut(item)
        .expect("the message's reaction state was just inserted");
    let current: HashSet<&str> = keys.iter().copied().collect();
    entry.seen.retain(|key| current.contains(key.as_str()));
    entry.fresh.retain(|key, _| current.contains(key.as_str()));
    // The first sight of a message, or a row that is itself entering, is
    // the baseline: its chips ride the row in rather than popping in alone.
    if !entry.initialized || row_fresh {
        entry.initialized = true;
        entry.seen = keys.iter().map(|key| (*key).to_owned()).collect();
        entry.fresh.clear();
        return vec![None; keys.len()];
    }
    let mut arrivals = 0u32;
    for key in keys {
        if entry.seen.insert((*key).to_owned()) {
            entry.fresh.insert(
                (*key).to_owned(),
                ChipFresh {
                    order: arrivals.min(CHIP_MAX_ORDER),
                    ready_until: now_ms.saturating_add(CHIP_READY_MS),
                    deadline: None,
                },
            );
            arrivals = arrivals.saturating_add(1);
        }
    }
    let mut orders = Vec::with_capacity(keys.len());
    let mut expired = Vec::new();
    for key in keys {
        let mut order = None;
        if let Some(fresh) = entry.fresh.get_mut(*key) {
            if let Some(deadline) = fresh.deadline {
                if now_ms < deadline {
                    order = Some(fresh.order);
                } else {
                    expired.push((*key).to_owned());
                }
            } else if now_ms < fresh.ready_until {
                let delay =
                    crate::timeline::clocks::ROW_STAGGER_MS.saturating_mul(u64::from(fresh.order));
                fresh.deadline = Some(
                    now_ms
                        .saturating_add(delay)
                        .saturating_add(duration_ms)
                        .saturating_add(CHIP_ACTIVE_SLACK_MS),
                );
                order = Some(fresh.order);
            } else {
                expired.push((*key).to_owned());
            }
        }
        orders.push(order);
    }
    for key in expired {
        entry.fresh.remove(&key);
    }
    orders
}

/// A message's reaction chips, on as many lines as the message's width
/// asks. A click adds this account's reaction or takes it back, where it
/// may react at all. Half a second on one opens a tooltip above it once
/// the names come, which stays open while the pointer crosses into it.
pub(super) fn reactions<'a>(
    ctx: crate::ctx::Ctx<'a>,
    index: usize,
    message: &'a ChatMessage,
) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    let clicks = message.can_react && reacts(ctx, index) != Reacts::None;
    let radius = theme.surface_radius("chip", 8.0);
    // BetterAnimations' Messages surface: chips added to a message already on
    // screen enter staggered; the first sight stays plain (its row's own
    // entrance covers it), and rebuilds/hover/scroll never replay them.
    let now = dislarp_core::clock::now_ms();
    let row_fresh = crate::timeline::clocks::row_is_fresh(&message.item, now);
    let enter = super::motion::resolved(ctx, dislarp_core::better_animations::Phase::Enter);
    let keys: Vec<&str> = message
        .reactions
        .iter()
        .map(|reaction| reaction.key.as_str())
        .collect();
    let orders = match &enter {
        Some(resolved) => chip_orders(
            &message.item,
            &keys,
            now,
            row_fresh,
            u64::from(resolved.config.duration),
        ),
        None => vec![None; keys.len()],
    };
    let mut chips = Vec::with_capacity(message.reactions.len());
    for (at, reaction) in message.reactions.iter().enumerate() {
        // The accent's wash and edge when this account reacted.
        let (ground, edge, count) = if reaction.mine {
            (
                theme.accent_soft,
                Color {
                    a: 0.7,
                    ..theme.accent
                },
                theme.accent_text(),
            )
        } else {
            (theme.raised, Color::TRANSPARENT, theme.secondary)
        };
        // A custom emoji's picture, as the message's own emoji have it,
        // playing when it moves.
        let custom = message
            .emoji
            .iter()
            .find(|emoji| emoji.text == reaction.key);
        let playing = custom.and_then(|emoji| {
            ctx.playing_emoji(&emoji.picture, REACTION_EMOJI, &ctx.pictures.players)
        });
        let face: Element<'a, Message> = if let Some(playing) = playing {
            playing.into()
        } else if let Some(picture) = custom
            .and_then(|emoji| ctx.picture(&emoji.picture, REACTION_EMOJI, REACTION_EMOJI, false))
        {
            Pic::square(picture, REACTION_EMOJI as f32).into()
        } else {
            // Slint's 16 px emoji, centred in the chip's height so a tall
            // emoji face never reaches its edge.
            if theme.packaged() {
                text(reaction.key.as_str())
                    .size(CHIP_EMOJI)
                    .line_height(iced::widget::text::LineHeight::Absolute(CHIP_HEIGHT.into()))
                    .color(theme.text)
                    .into()
            } else {
                text(reaction.key.as_str()).color(theme.text).into()
            }
        };
        let count_words = reaction.count.to_string();
        let count_words = ctx.themes.label(
            &theme.id,
            dislarp_core::themes::chrome::Label::Reaction,
            count_words.clone(),
            &[("n", count_words.as_str())],
        );
        let count_font = ctx
            .themes
            .chrome(&theme.id)
            .and_then(|chrome| chrome.font)
            .map_or("body", dislarp_core::themes::package::Role::name);
        let chip = container(
            row![
                face,
                // iced's default size with no theme, as main's; a theme's
                // chips at Slint's 14 px.
                {
                    let count = text(count_words)
                        .font(theme.font(count_font, BOLD))
                        .color(count);
                    if theme.packaged() {
                        count.size(14)
                    } else {
                        count
                    }
                }
            ]
            // Main's 4 px with no theme; a theme's chips as Slint drew them.
            .spacing(if theme.packaged() { 6 } else { 4 })
            .align_y(Alignment::Center),
        )
        .padding([0, 8])
        .height(CHIP_HEIGHT)
        .align_y(Alignment::Center)
        .style(move |_| crate::style::outlined(ground, edge, radius));
        let mut chip = mouse_area(chip);
        if clicks {
            chip = chip
                .on_press(Message::Menu(crate::menus::Event::React(
                    message.item.clone(),
                    reaction.key.clone(),
                )))
                .interaction(iced::mouse::Interaction::Pointer);
        }
        let tip = reaction_tip(ctx, &message.item, &reaction.key, clicks);
        let has_tip = tip.is_some();
        let mut chip = chip.on_enter(Message::Timeline(crate::timeline::Event::PointReaction(
            message.item.clone(),
            reaction.key.clone(),
            true,
        )));
        // While the tooltip is open, the popover's leave check owns closing it
        // so moving across the gap from the chip into the tooltip keeps it up.
        if !has_tip {
            chip = chip.on_exit(Message::Timeline(crate::timeline::Event::PointReaction(
                message.item.clone(),
                reaction.key.clone(),
                false,
            )));
        }
        let mut chip_popover = Popover::new(
            crate::theme_effects::reaction_stamp(chip, ctx, reaction.mine),
            tip,
            Side::Above,
        )
        .width(Width::Own(288.0))
        .gap(6.0)
        .centred();
        if has_tip {
            chip_popover =
                chip_popover.on_leave(Message::Timeline(crate::timeline::Event::PointReaction(
                    message.item.clone(),
                    reaction.key.clone(),
                    false,
                )));
        }
        let chip: Element<'a, Message> = chip_popover.into();
        let chip = match (&enter, orders.get(at).copied().flatten()) {
            (Some(resolved), Some(order)) => {
                crate::widgets::reveal(chip, true, super::motion::chip_spec(ctx, resolved, order))
            }
            _ => chip,
        };
        chips.push(chip);
    }
    // Discord's button after the last reaction, which adds another.
    if message.can_react && reacts(ctx, index) == Reacts::Any {
        chips.push(add_chip(ctx, index, message));
    }
    // Main's 4 px between chips with no theme; a theme's 6 px, as Slint's.
    let gap = if ctx.look.theme.packaged() { 6 } else { 4 };
    Row::from_vec(chips)
        .spacing(gap)
        .wrap()
        .vertical_spacing(gap)
        .into()
}

/// The reaction chips' height.
pub const CHIP_HEIGHT: f32 = 30.0;

/// The button after a message's reactions, 34 by 30, which opens the
/// reaction picker; its edge shows under the pointer.
fn add_chip<'a>(
    ctx: crate::ctx::Ctx<'a>,
    index: usize,
    message: &'a ChatMessage,
) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    let (ground, hover) = (theme.raised, theme.wash(0.15));
    let at = super::hover_bar::bar_menu_at(ctx, index);
    let press = Message::Menu(crate::menus::Event::Act(
        crate::menus::MenuAct::AddReaction,
        message.item.clone(),
        at,
    ));
    iced::widget::button(
        container(
            ctx.look
                .glyph(crate::pictures::Icon::SmilePlus, 16, theme.secondary),
        )
        .center(Length::Fill),
    )
    .padding(0)
    .width(34)
    .height(CHIP_HEIGHT)
    .on_press(press)
    .style(move |_, status| {
        let over = matches!(status, iced::widget::button::Status::Hovered);
        iced::widget::button::Style {
            background: Some(iced::Background::Color(ground)),
            border: iced::Border {
                color: if over { hover } else { Color::TRANSPARENT },
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

/// A reaction's tooltip, once the core has the names, for the chip the
/// pointer stays on. A click on it opens View Reactions on that reaction,
/// where the chip takes a click too: Discord's read-only tooltip takes none.
pub(super) fn reaction_tip<'a>(
    ctx: crate::ctx::Ctx<'a>,
    item: &str,
    key: &str,
    clicks: bool,
) -> Option<Element<'a, Message>> {
    let (tip_of, reaction) = ctx.state.reaction_tip()?;
    if tip_of.item != item || tip_of.key != key {
        return None;
    }
    let theme = ctx.look.theme;
    let names = tip_of.names.as_deref().unwrap_or_default();
    let words = reaction_words(&emoji_shortcode(key), names, reaction.count);
    let picture = emojis::get(key)
        .map(emojis::Emoji::as_str)
        .and_then(|key| ctx.emoji_picture(key, 32));
    let face: Element<'a, Message> = match picture {
        Some(picture) => Pic::square(picture, 32.0).into(),
        None => text(key.to_owned()).size(26).into(),
    };
    let tip = container(
        row![
            face,
            text(words)
                .size(14.0)
                .font(MEDIUM)
                .color(theme.token_colour("on-tooltip", theme.text))
                .width(Length::Shrink)
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding(16)
    .max_width(288)
    .style(controls::tip_style(theme));
    let tip = controls::tip_wrap(theme, tip);
    let tip = controls::themed_outline(
        tip,
        theme,
        "tooltip",
        theme.line,
        1.0,
        theme.surface_radius("tooltip", 6.0),
    );
    if !clicks {
        return Some(tip);
    }
    Some(
        mouse_area(tip)
            .on_press(Message::Timeline(crate::timeline::Event::OpenReactions(
                item.to_owned(),
                key.to_owned(),
            )))
            .interaction(iced::mouse::Interaction::Pointer)
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reactions_tooltip_names_up_to_three_then_counts_the_others() {
        let names = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            reaction_words(":tada:", &names(&["Alice"]), 1),
            ":tada: reacted by Alice"
        );
        assert_eq!(
            reaction_words(":tada:", &names(&["Alice", "Bob", "Carol"]), 4),
            ":tada: reacted by Alice, Bob, Carol, and 1 other"
        );
        assert_eq!(emoji_shortcode("🎉"), ":tada:");
    }

    #[test]
    fn reaction_chips_enter_once_when_added_and_never_on_rebuilds_or_scroll() {
        let now = dislarp_core::clock::now_ms();
        assert_eq!(
            chip_orders("chips-motion-a", &[":a:"], now, false, 400),
            vec![None],
            "the first sight is the baseline"
        );
        assert_eq!(
            chip_orders("chips-motion-a", &[":a:"], now + 10, false, 400),
            vec![None],
            "a rebuild does not replay the baseline"
        );
        assert_eq!(
            chip_orders("chips-motion-a", &[":a:", ":b:"], now + 20, false, 400),
            vec![None, Some(0)],
            "a reaction added later enters"
        );
        assert_eq!(
            chip_orders("chips-motion-a", &[":a:", ":b:"], now + 30, false, 400),
            vec![None, Some(0)],
            "its wrapper stays while the entrance runs"
        );
        assert_eq!(
            chip_orders("chips-motion-a", &[":a:"], now + 40, false, 400),
            vec![None]
        );
        assert_eq!(
            chip_orders("chips-motion-a", &[":a:", ":b:"], now + 50, false, 400),
            vec![None, Some(0)],
            "a removed reaction entering again animates again"
        );
        assert_eq!(
            chip_orders("chips-motion-fresh", &[":x:"], now, true, 400),
            vec![None],
            "a fresh row's chips ride the row's own entrance"
        );
        assert_eq!(
            chip_orders("chips-motion-fresh", &[":x:", ":y:"], now + 10, true, 400),
            vec![None, None]
        );
    }
}
