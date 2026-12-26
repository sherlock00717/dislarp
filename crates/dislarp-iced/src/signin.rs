//! Signing in: a centred card on the rail's ground with the local preview
//! beside it. A build without Matrix links Discord: by the QR code
//! Discord's phone app scans, or a pasted token, with Discord's captcha in
//! the browser when it asks for one. A build with Matrix signs in with a
//! homeserver, Matrix ID and password, and offers the saved session again;
//! once in, the verify banner stays over the conversation until the device
//! is verified. Everything goes to the core.

use std::time::Instant;

use crate::widgets::scroll_view;
use dislarp_core::application::{Action, AppState, DiscordLink};
use iced::{
    Alignment, Color, Element, Length, Padding, Task,
    widget::{Space, column, container, operation, row, stack, text},
};

use crate::{
    app::{App, Message},
    controls::{Kind, action, bar, field},
    ctx::{Ctx, Cx},
    fonts::BOLD,
    pictures::Icon,
    style::{card_shadow, fill, rounded, scrollbar},
    theme::Theme,
    widgets::Pic,
};

/// The fields, for focus and the tests.
pub const HOMESERVER: &str = "sign-in-homeserver";
pub const USERNAME: &str = "sign-in-username";
pub const PASSWORD: &str = "sign-in-password";
pub const TOKEN: &str = "sign-in-token";
pub const RECOVERY: &str = "sign-in-recovery";

/// What the sign-in screen holds as it's filled in.
pub struct SignIn {
    pub homeserver: String,
    pub username: String,
    pub password: String,
    /// The pasted Discord token, and whether its field is open: kept
    /// outside the linking's phases, so a token Discord refused stays to
    /// fix.
    pub token: String,
    pub token_open: bool,
    /// A Matrix recovery key, in the verify banner.
    pub recovery: String,
    /// A saved session can be tried again: worked out while the screen
    /// shows, as finding out reads the disk or the credential store.
    pub restore_available: bool,
    /// The QR code shown, the address it carries, and its side in pixels.
    pub code: Option<(String, iced::advanced::image::Handle, f32)>,
    /// The window opened on a saved account that's being restored: until
    /// it's in, or it fails, the window shows only the core's notice
    /// ("Connecting to Discord..."), not the card, whose text at its own
    /// sizes would stay in the renderer's glyph cache for nothing.
    pub starting: bool,
    /// The core's reset last taken in (`AppState::reset_version`).
    reset: u64,
    /// Seconds the sign-in artwork has been animating, and the last tick
    /// that moved it: the scene holds still before the first tick.
    pub elapsed: f32,
    pub last_tick: Option<Instant>,
}

impl Default for SignIn {
    fn default() -> Self {
        Self {
            homeserver: "https://matrix.org".into(),
            username: String::new(),
            password: String::new(),
            token: String::new(),
            token_open: false,
            recovery: String::new(),
            restore_available: false,
            code: None,
            starting: false,
            reset: 0,
            elapsed: 0.0,
            last_tick: None,
        }
    }
}

impl std::fmt::Debug for SignIn {
    /// Without the password, token or recovery key a log line could keep.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SignIn")
            .field("homeserver", &self.homeserver)
            .field("username", &self.username)
            .field("token_open", &self.token_open)
            .field("restore_available", &self.restore_available)
            .field("starting", &self.starting)
            .finish_non_exhaustive()
    }
}

/// Lets go of a secret typed in, its bytes overwritten first so the freed
/// memory doesn't keep it.
pub fn forget(secret: &mut String) {
    let mut bytes = std::mem::take(secret).into_bytes();
    bytes.fill(0);
}

/// What's done on the sign-in screen and the verify banner.
#[derive(Clone)]
pub enum Event {
    Homeserver(String),
    Username(String),
    Password(String),
    Login,
    Restore,
    Preview,
    /// Discord: show the code (or a new one), open the token's field,
    /// write the token, link with it, open the captcha again.
    ShowCode,
    OpenToken,
    Token(String),
    LinkToken,
    OpenCaptcha,
    /// Matrix's verify banner.
    Recovery(String),
    Recover,
    RefreshTrust,
    /// Open an external page from the sign-in window (Discord, GitHub).
    OpenPage(&'static str),
    /// Advances the sign-in artwork's scene clock.
    Tick(Instant),
}

impl std::fmt::Debug for Event {
    /// The secrets typed in show as their kind only.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Event::Homeserver(text) => return write!(formatter, "Homeserver({text:?})"),
            Event::Username(text) => return write!(formatter, "Username({text:?})"),
            Event::Password(_) => "Password(..)",
            Event::Login => "Login",
            Event::Restore => "Restore",
            Event::Preview => "Preview",
            Event::ShowCode => "ShowCode",
            Event::OpenToken => "OpenToken",
            Event::Token(_) => "Token(..)",
            Event::LinkToken => "LinkToken",
            Event::OpenCaptcha => "OpenCaptcha",
            Event::Recovery(_) => "Recovery(..)",
            Event::Recover => "Recover",
            Event::RefreshTrust => "RefreshTrust",
            Event::OpenPage(url) => return write!(formatter, "OpenPage({url:?})"),
            Event::Tick(_) => "Tick",
        };
        formatter.write_str(name)
    }
}

/// Links shown in the sign-in window's footer.
pub const DISCORD_URL: &str = "https://discord.gg/9sBGzAZxe";
pub const GITHUB_URL: &str = "https://github.com/sherlock00717/dislarp";

/// Whether this build signs in with Matrix; one without links Discord.
pub const MATRIX: bool = cfg!(feature = "matrix");

/// The live window's width and its side padding: `signin_motion::preview`
/// draws a 340 px canvas, exactly `STAGE_WIDTH - 2 * STAGE_INSET`.
const STAGE_WIDTH: f32 = 372.0;
const STAGE_INSET: f32 = 16.0;

/// Whether the window shows the workspace: signed in, or previewing.
pub fn workspace(app: &App) -> bool {
    let state = app.client.state();
    state.preview || state.account.is_some()
}

impl SignIn {
    pub fn update(&mut self, event: Event, cx: &mut Cx<'_>) -> Task<Message> {
        let busy = cx.state().busy;
        match event {
            Event::Homeserver(text) => self.homeserver = text,
            Event::Username(text) => self.username = text,
            Event::Password(text) => self.password = text,
            Event::Login => {
                let form = &*self;
                cx.dispatch(Action::Login {
                    homeserver: form.homeserver.clone(),
                    username: form.username.clone(),
                    password: form.password.clone(),
                });
                // The password goes once it's on its way.
                if !busy && cx.state().busy {
                    forget(&mut self.password);
                }
                return Task::none();
            }
            Event::Restore => {
                cx.dispatch(Action::Restore);
                return Task::none();
            }
            Event::Preview => {
                cx.dispatch(Action::Preview);
                return Task::none();
            }
            Event::ShowCode => {
                cx.dispatch(Action::LinkDiscord);
                return Task::none();
            }
            Event::OpenToken => {
                self.token_open = true;
                return operation::focus(TOKEN);
            }
            Event::Token(text) => self.token = text,
            Event::LinkToken => {
                if !self.token.is_empty() {
                    cx.dispatch(Action::LinkDiscordToken(self.token.clone()));
                    return Task::none();
                }
            }
            Event::OpenCaptcha => {
                cx.dispatch(Action::OpenDiscordCaptcha);
                return Task::none();
            }
            Event::Recovery(text) => self.recovery = text,
            Event::Recover => {
                cx.dispatch(Action::Recover(self.recovery.clone()));
                if !busy && cx.state().busy {
                    forget(&mut self.recovery);
                }
                return Task::none();
            }
            Event::RefreshTrust => {
                cx.dispatch(Action::RefreshTrust);
                return Task::none();
            }
            Event::OpenPage(url) => crate::browser::open(url),
            Event::Tick(now) => {
                crate::signin_art::advance(&mut self.elapsed, &mut self.last_tick, now);
            }
        }
        Task::none()
    }

    /// Takes in what changed for the sign-in screen: the QR code to show,
    /// and whether a saved session can be tried again. Back on it with no
    /// account (signed out, the preview left), Matrix's ID takes the keys.
    pub fn sync(&mut self, state: &AppState, root: &std::path::Path) -> Task<Message> {
        let reset = std::mem::replace(&mut self.reset, state.reset_version) != state.reset_version;
        self.take_in(state, root);
        if MATRIX && reset && !state.preview && state.account.is_none() {
            operation::focus(USERNAME)
        } else {
            Task::none()
        }
    }

    /// Lets go of the token pasted, and its field with it.
    pub fn drop_token(&mut self) {
        forget(&mut self.token);
        self.token_open = false;
    }

    fn take_in(&mut self, state: &AppState, root: &std::path::Path) {
        if !state.busy {
            self.starting = false;
        }
        // Add Account, in Manage Accounts, links another beside the one in
        // use: its code and token stay while it's open.
        let adding = state.manage_accounts.is_some();
        if state.preview || state.account.is_some() {
            self.starting = false;
            if !adding {
                self.code = None;
                // Linked: the token pasted, kept until now to fix a refused
                // one, goes with its field.
                if state.account.is_some() && !self.token.is_empty() {
                    self.drop_token();
                }
                return;
            }
        }
        match &state.discord_link {
            Some(DiscordLink::Code(address)) => {
                if self
                    .code
                    .as_ref()
                    .is_none_or(|(shown, ..)| shown != address)
                {
                    self.code = qr_code(address).map(|(code, side)| (address.clone(), code, side));
                }
            }
            _ => self.code = None,
        }
        if !adding {
            self.restore_available = dislarp_core::chat::can_restore(root);
        }
    }
}

/// The sign-in screen: the wordmark, then the welcome portal, centred, on
/// the rail's ground.
pub fn view<'a>(cx: Ctx<'a>) -> Element<'a, Message> {
    let theme = cx.look.theme;
    let state = cx.state;
    let rail = theme.rail;
    if cx.sign_in.starting {
        return container(
            text(state.notice.clone().unwrap_or_default())
                .size(14)
                .color(theme.muted),
        )
        .center(Length::Fill)
        .style(move |_| fill(rail))
        .into();
    }
    let form = if MATRIX {
        matrix_form(cx)
    } else {
        discord_form(cx)
    };
    let phase = cx.sign_in.elapsed;
    let scale = cx.scale;
    // The brand mark in the header draws at its physical pixel size (so
    // the compositor copies it 1:1), and the preview's logo at twice its
    // drawn size, following the chosen application icon.
    let brand_px = (48.0 * scale).ceil().max(16.0) as u32;
    let preview_px = (112.0 * scale * 2.0).ceil().clamp(64.0, 512.0) as u32;
    let brand_logo = cx
        .application_icon_at(brand_px)
        .unwrap_or_else(|| cx.look.icons.own(Icon::Logo, 48));
    let preview_logo = cx
        .application_icon_at(preview_px)
        .unwrap_or_else(|| cx.look.icons.own(Icon::Logo, 224));
    let brand_pic = crate::signin_motion::brand(phase, scale, brand_logo, 48.0);
    let mark = crate::signin_motion::preview(phase, scale, preview_logo);
    // The right-hand "live window": a framed stage that holds the animated
    // preview, with a real status dot and the invitation to try it.
    let stage_head = row![
        container(Space::new().width(8).height(8)).style({
            let live = theme.live;
            move |_| rounded(live, 4)
        }),
        text("Live preview")
            .size(12)
            .font(BOLD)
            .color(theme.secondary),
        Space::new().width(Length::Fill),
        text("No account needed").size(12).color(theme.muted),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);
    let preview = column![
        mark,
        text("Just looking?")
            .size(22)
            .font(BOLD)
            .color(theme.text)
            .align_x(Alignment::Center),
        text("Try the layout with sample conversations. Nothing leaves this computer.")
            .size(15)
            .color(theme.secondary)
            .align_x(Alignment::Center)
            .width(Length::Fill),
        action(
            theme,
            "Explore local preview",
            Kind::Ghost,
            (!state.busy).then_some(Message::SignIn(Event::Preview)),
        )
        .wide(40.0),
    ]
    .spacing(8)
    .width(Length::Fill)
    .height(Length::Shrink)
    .align_x(Alignment::Center);
    let stage = container(
        column![stage_head, bar(theme.line, 1, Length::Fill), preview]
            .spacing(6)
            .width(Length::Fill)
            .height(Length::Shrink)
            .align_x(Alignment::Center),
    )
    .padding(Padding {
        top: 10.0,
        right: STAGE_INSET,
        bottom: 10.0,
        left: STAGE_INSET,
    })
    .width(Length::Fixed(STAGE_WIDTH))
    .height(Length::Shrink)
    .style({
        let ground = theme.sunken;
        let edge = Color {
            a: 0.18,
            ..theme.accent
        };
        move |_| crate::style::outlined(ground, edge, 18)
    });
    let card_panel = container(
        // Shrink, so the card takes the height of its taller column.
        row![container(form).width(Length::Fill), stage]
            .spacing(32)
            .height(Length::Shrink)
            .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 16.0,
        right: 32.0,
        bottom: 16.0,
        left: 36.0,
    })
    .width(Length::Fill)
    .style({
        let chat = theme.chat;
        let edge = Color {
            a: 0.28,
            ..theme.accent
        };
        move |_| container::Style {
            shadow: card_shadow(),
            ..crate::style::outlined(chat, edge, 22)
        }
    });
    let card = stack![card_panel, crate::signin_motion::sheen(phase, scale)];
    // The brand and build info along the top, as the reference design has.
    let brand = row![
        brand_pic,
        row![
            text("Dis").size(24).font(BOLD).color(theme.text),
            text("larp").size(24).font(BOLD).color(theme.accent),
        ]
        .spacing(0)
        .align_y(Alignment::Center),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    let build_words = if cx.build.summary.is_empty() {
        cx.build.headline.clone()
    } else {
        cx.build.summary.clone()
    };
    let build_pill = container(
        row![
            container(Space::new().width(9).height(9)).style(move |_| rounded(theme.live, 5)),
            text(build_words).size(13).color(theme.secondary),
        ]
        .spacing(9)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 9.0,
        right: 16.0,
        bottom: 9.0,
        left: 16.0,
    })
    .style({
        let raised = theme.sunken;
        let edge = Color {
            a: 0.25,
            ..theme.accent
        };
        move |_| crate::style::outlined(raised, edge, 999.0)
    });
    let header = container(
        row![brand, Space::new().width(Length::Fill), build_pill]
            .align_y(Alignment::Center)
            .width(Length::Fill),
    )
    .padding(Padding {
        top: 24.0,
        right: 32.0,
        bottom: 8.0,
        left: 32.0,
    })
    .width(Length::Fill);
    // Discord and GitHub along the bottom left, the build's motto on the right.
    let discord: Element<'_, Message> = cx
        .look
        .icon_button(
            Icon::Discord,
            "Discord community",
            Some(Message::SignIn(Event::OpenPage(DISCORD_URL))),
        )
        .size(30.0, 22)
        .into();
    let github: Element<'_, Message> = cx
        .look
        .icon_button(
            Icon::GitHub,
            "GitHub",
            Some(Message::SignIn(Event::OpenPage(GITHUB_URL))),
        )
        .size(30.0, 22)
        .into();
    let footer = container(
        column![
            bar(theme.line, Length::Fill, 1),
            row![
                discord,
                github,
                Space::new().width(8),
                text("Built for the community")
                    .size(13)
                    .color(theme.secondary),
                Space::new().width(Length::Fill),
                text("Dislarp  ·  Open Source  ·  Freedom")
                    .size(13)
                    .color(theme.secondary),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .padding(Padding {
        top: 12.0,
        right: 32.0,
        bottom: 20.0,
        left: 32.0,
    })
    .width(Length::Fill);
    // That the GPU failed to start shows here too, above the card.
    let body = column![]
        .push(crate::banners::gpu_banner(cx))
        .push(card)
        .spacing(16)
        .width(Length::Fill)
        .max_width(920);
    let page = scroll_view(
        container(body)
            .padding(Padding {
                top: 0.0,
                right: 24.0,
                bottom: 24.0,
                left: 24.0,
            })
            .width(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fixed((cx.look.window.height - 180.0).max(0.0))),
    )
    .style(scrollbar(theme))
    .height(Length::Fill);
    // The ambient background sits under the header, card and footer.
    stack![
        crate::signin_art::ambient(phase, scale),
        container(column![header, page, footer])
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// The greeting badge above the form: a first visit is simply welcomed,
/// while a saved Discord login that can be restored is welcomed back.
pub(crate) fn greeting(restore_available: bool) -> &'static str {
    if restore_available {
        "Welcome back"
    } else {
        "Welcome"
    }
}

/// The welcome eyebrow pill shared by both sign-in forms. A saved login's
/// pill breathes its accent tint gently; the rest hold still.
fn welcome_pill<'a>(cx: Ctx<'a>, returning: bool) -> Element<'a, Message> {
    let theme = cx.look.theme;
    // A 5 s breath, the halo's own cadence; no layout moves with it.
    let breath = if returning {
        0.5 - 0.5 * (cx.sign_in.elapsed * std::f32::consts::TAU / 5.0).cos()
    } else {
        0.0
    };
    let star = if returning {
        Icon::StarFilled
    } else {
        Icon::Star
    };
    container(
        row![
            cx.look.glyph(star, 13, theme.accent),
            text(greeting(returning))
                .size(13)
                .font(BOLD)
                .color(theme.accent),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 6.0,
        right: 12.0,
        bottom: 6.0,
        left: 12.0,
    })
    .style({
        let ground = Color {
            a: 0.12 + 0.05 * breath,
            ..theme.accent
        };
        let edge = Color {
            a: 0.28,
            ..theme.accent
        };
        move |_| crate::style::outlined(ground, edge, 999.0)
    })
    .into()
}

/// A hairline divider across a form column.
fn hairline<'a>(theme: &Theme) -> Element<'a, Message> {
    container(bar(theme.line, Length::Fill, 1))
        .padding(Padding {
            top: 2.0,
            bottom: 2.0,
            ..Padding::ZERO
        })
        .into()
}

/// A hairline divider with a quiet caption between the saved-session
/// action and the password fields.
fn or_divider<'a>(theme: &Theme, words: &'a str) -> Element<'a, Message> {
    row![
        bar(theme.line, Length::Fill, 1),
        text(words).size(12).color(theme.secondary),
        bar(theme.line, Length::Fill, 1),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// Linking Discord, in a build without Matrix.
fn discord_form<'a>(cx: Ctx<'a>) -> Element<'a, Message> {
    let theme = cx.look.theme;
    let state = cx.state;
    let returning = cx.sign_in.restore_available;
    let subtitle = if returning {
        "Pick up where you left off, or link again."
    } else {
        "Link your Discord account with your phone."
    };
    let mut form = column![
        welcome_pill(cx, returning),
        title(theme, "Sign in to Dislarp"),
        text(subtitle)
            .size(15)
            .color(theme.secondary)
            .width(Length::Fill),
        hairline(theme),
    ]
    .spacing(12)
    .width(Length::Fill);
    if returning && !state.busy {
        form = form.push(
            action(
                theme,
                "Continue with saved login",
                Kind::Primary,
                Some(Message::SignIn(Event::Restore)),
            )
            .wide(44.0)
            .ring(true),
        );
    }
    if !state.busy {
        form = form.push(link_panel(cx));
    }
    if let Some(notice) = &state.notice
        && (state.busy || state.discord_link.is_none())
    {
        form = form.push(
            text(notice.clone())
                .size(14)
                .color(if state.busy {
                    theme.secondary
                } else {
                    theme.danger
                })
                .width(Length::Fill),
        );
    }
    form.into()
}

/// Where the Discord link panel's buttons go, so only one action is ever
/// primary: the saved-login button above the panel takes it on a returning
/// sign-in, and the token field's Link takes it when the field is open on
/// a fresh one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LinkLayout {
    /// The QR action sits in the primary slot above the risk note.
    pub code_primary: bool,
    /// The QR action sits in the fallback row.
    pub code_fallback: bool,
    /// The action that opens the token field shows.
    pub token_fallback: bool,
    /// The token field's Link is primary.
    pub link_primary: bool,
}

pub(crate) fn link_layout(returning_primary: bool, token_open: bool) -> LinkLayout {
    LinkLayout {
        code_primary: !returning_primary && !token_open,
        code_fallback: returning_primary || token_open,
        token_fallback: !token_open,
        link_primary: token_open && !returning_primary,
    }
}

/// Discord's linking, phase by phase: the warning and its buttons (the
/// token's field under them once asked for), the code and what to do with
/// it, the captcha, the token being checked.
pub(crate) fn link_panel<'a>(ctx: crate::ctx::Ctx<'a>) -> Element<'a, Message> {
    let theme = ctx.look.theme;
    let form = ctx.sign_in;
    let link = ctx.state.discord_link.as_ref();
    match link {
        None | Some(DiscordLink::Failed(_)) => {
            let warning = container(
                row![
                    ctx.look.glyph(Icon::TriangleAlert, 18, theme.danger),
                    column![
                        text("Account risk").size(13).font(BOLD).color(theme.danger),
                        text(
                            "Discord may suspend accounts that use third-party apps like \
                             Dislarp. Link at your own risk.",
                        )
                        .size(14)
                        .color(theme.text)
                        .width(Length::Fill),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Start),
            )
            .padding(Padding {
                top: 12.0,
                right: 12.0,
                bottom: 12.0,
                left: 12.0,
            })
            .width(Length::Fill)
            .style({
                let danger = theme.danger;
                move |_| {
                    crate::style::outlined(
                        Color { a: 0.1, ..danger },
                        Color { a: 0.35, ..danger },
                        10.0,
                    )
                }
            });
            let returning_primary = form.restore_available && ctx.state.manage_accounts.is_none();
            let layout = link_layout(returning_primary, form.token_open);
            let again = link.is_some() && !form.token_open;
            let code_label = if again { "Try again" } else { "Show QR code" };
            let mut panel = column![].spacing(12).width(Length::Fill);
            if ctx.state.discord_session_kept {
                panel = panel.push(
                    text(
                        "Dislarp forgot your login on this computer. If you pasted a \
                         token, the app or browser you copied it from is still signed in.",
                    )
                    .size(14)
                    .color(theme.secondary)
                    .width(Length::Fill),
                );
            }
            if layout.code_primary {
                panel = panel.push(
                    action(
                        theme,
                        code_label,
                        Kind::Primary,
                        Some(Message::SignIn(Event::ShowCode)),
                    )
                    .wide(44.0)
                    .ring(true),
                );
            }
            panel = panel.push(warning);
            if let Some(DiscordLink::Failed(note)) = link {
                panel = panel.push(crate::form::error(theme, note.clone()).width(Length::Fill));
            }
            let mut fallbacks = row![].spacing(8);
            if layout.code_fallback {
                fallbacks = fallbacks.push(
                    action(
                        theme,
                        code_label,
                        Kind::Plain,
                        Some(Message::SignIn(Event::ShowCode)),
                    )
                    .height(40.0),
                );
            }
            if layout.token_fallback {
                fallbacks = fallbacks.push(
                    action(
                        theme,
                        "Use a token",
                        Kind::Plain,
                        Some(Message::SignIn(Event::OpenToken)),
                    )
                    .height(40.0),
                );
            }
            panel = panel.push(fallbacks).push(
                text(
                    "Pasting a token from another app can make Discord sign that app \
                     out. The QR code is the safe way to link.",
                )
                .size(13)
                .color(theme.secondary)
                .width(Length::Fill),
            );
            if form.token_open {
                let link_kind = if layout.link_primary {
                    Kind::Primary
                } else {
                    Kind::Plain
                };
                panel = panel.push(
                    column![
                        label(theme, "TOKEN"),
                        row![
                            field(theme, TOKEN, "Discord token", &form.token, true, true)
                                .on_input(|text| Message::SignIn(Event::Token(text)))
                                .on_submit(Message::SignIn(Event::LinkToken)),
                            action(
                                theme,
                                "Link",
                                link_kind,
                                (!form.token.is_empty())
                                    .then_some(Message::SignIn(Event::LinkToken)),
                            )
                            .height(40.0)
                            .ring(layout.link_primary),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        text(
                            "Anyone with your token can use your account. Paste it only \
                             here, and never share it."
                        )
                        .size(13)
                        .color(theme.secondary)
                        .width(Length::Fill),
                    ]
                    .spacing(8),
                );
            }
            panel.into()
        }
        Some(DiscordLink::Checking) => text("Checking the token...")
            .size(15)
            .color(theme.secondary)
            .into(),
        Some(DiscordLink::Captcha(_)) => column![
            text("Solve the captcha in your browser")
                .size(17)
                .font(BOLD)
                .color(theme.text),
            text(
                "Discord wants to check you're a person before it links your account. \
                 Dislarp opened the check in your browser; linking finishes once it's \
                 solved."
            )
            .size(14)
            .color(theme.secondary)
            .width(Length::Fill),
            container(action(
                theme,
                "Open it again",
                Kind::Plain,
                Some(Message::SignIn(Event::OpenCaptcha)),
            ))
            .padding(Padding {
                top: 8.0,
                ..Padding::ZERO
            }),
        ]
        .spacing(8)
        .into(),
        Some(DiscordLink::Starting | DiscordLink::Code(_) | DiscordLink::Scanned(_)) => {
            let scanned = match link {
                Some(DiscordLink::Scanned(name)) => Some(name.as_str()),
                _ => None,
            };
            let code = form.code.as_ref().filter(|_| scanned.is_none());
            let inside: Element<'_, Message> = match (code, scanned) {
                (Some((_, code, side)), _) => Pic::square(code.clone(), *side).into(),
                (None, Some(_)) => column![
                    ctx.look.glyph(Icon::Check, 40, theme.live),
                    text("Scanned").size(15).font(BOLD).color(theme.text),
                ]
                .spacing(8)
                .align_x(Alignment::Center)
                .into(),
                (None, None) => text("Getting a code...").size(14).color(theme.muted).into(),
            };
            let ground = if code.is_some() {
                Color::WHITE
            } else {
                theme.sunken
            };
            let square = container(inside)
                .center(184)
                .style(move |_| rounded(ground, 12));
            let (heading, words) = match scanned {
                Some(name) => (
                    "Confirm on your phone".to_owned(),
                    format!("Linking {name}. Tap Log in on your phone to finish."),
                ),
                None => (
                    "Scan it with the Discord app".to_owned(),
                    "On your phone, open Discord, go to Settings, tap Scan QR Code, and \
                     point the camera here. A new code replaces this one after a couple of \
                     minutes."
                        .to_owned(),
                ),
            };
            row![
                square,
                column![
                    text(heading).size(17).font(BOLD).color(theme.text),
                    text(words)
                        .size(14)
                        .color(theme.secondary)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .width(Length::Fill)
            ]
            .spacing(20)
            .align_y(Alignment::Center)
            .into()
        }
    }
}

/// Matrix's sign-in, in a build with Matrix.
fn matrix_form<'a>(cx: Ctx<'a>) -> Element<'a, Message> {
    let theme = cx.look.theme;
    let state = cx.state;
    let form = &cx.sign_in;
    let open = !state.busy;
    let input = |id, placeholder, value, secure| field(theme, id, placeholder, value, secure, open);
    let mut homeserver = input(HOMESERVER, "", &form.homeserver, false);
    let mut username = input(USERNAME, "@you:matrix.org", &form.username, false);
    let mut password = input(PASSWORD, "", &form.password, true);
    if open {
        homeserver = homeserver.on_input(|text| Message::SignIn(Event::Homeserver(text)));
        username = username.on_input(|text| Message::SignIn(Event::Username(text)));
        password = password
            .on_input(|text| Message::SignIn(Event::Password(text)))
            .on_submit(Message::SignIn(Event::Login));
    }
    let returning = cx.sign_in.restore_available;
    let mut form = column![
        welcome_pill(cx, returning),
        title(theme, "Sign in to Dislarp"),
        text("Use your existing Matrix account.")
            .size(15)
            .color(theme.secondary)
            .width(Length::Fill),
        hairline(theme),
    ]
    .spacing(10)
    .width(Length::Fill);
    if returning && open {
        form = form
            .push(
                action(
                    theme,
                    "Continue with saved login",
                    Kind::Primary,
                    Some(Message::SignIn(Event::Restore)),
                )
                .wide(44.0)
                .ring(true),
            )
            .push(or_divider(theme, "or use your password"));
    }
    let sign_in_primary = !(returning && open);
    form = form
        .push(
            column![
                label(theme, "HOMESERVER"),
                homeserver,
                Space::new().height(2.0),
                label(theme, "MATRIX ID"),
                username,
                Space::new().height(2.0),
                label(theme, "PASSWORD"),
                password,
                Space::new().height(8.0),
            ]
            .spacing(8)
            .width(Length::Fill),
        )
        .push(
            action(
                theme,
                if state.busy {
                    "Connecting..."
                } else {
                    "Sign in"
                },
                if sign_in_primary {
                    Kind::Primary
                } else {
                    Kind::Plain
                },
                open.then_some(Message::SignIn(Event::Login)),
            )
            .wide(if sign_in_primary { 44.0 } else { 40.0 })
            .ring(sign_in_primary),
        );
    if let Some(notice) = &state.notice {
        form = form.push(
            text(notice.clone())
                .size(14)
                .color(theme.danger)
                .width(Length::Fill),
        );
    }
    form.push(
        text("Sign in with your Matrix password. Single sign-on isn't available yet.")
            .size(12)
            .color(theme.secondary)
            .width(Length::Fill),
    )
    .into()
}

/// Above the conversation until this Matrix device is verified: a
/// recovery key verifies it, or verifying it in another client and
/// checking again.
pub fn verify_banner<'a>(cx: Ctx<'a>) -> Option<Element<'a, Message>> {
    let state = cx.state;
    if state.preview || state.trusted || !MATRIX {
        return None;
    }
    let theme = cx.look.theme;
    let open = !state.busy;
    let mut key = field(
        theme,
        RECOVERY,
        "Recovery key",
        &cx.sign_in.recovery,
        true,
        open,
    );
    if open {
        key = key
            .on_input(|text| Message::SignIn(Event::Recovery(text)))
            .on_submit(Message::SignIn(Event::Recover));
    }
    let lock = cx
        .look
        .glyph(Icon::Lock, 18, theme.accent)
        .boxed(36)
        .style({
            let soft = theme.accent_soft;
            move |_| rounded(soft, 18)
        });
    let raised = theme.raised;
    Some(
        container(
            row![
                lock,
                column![
                    text("Verify this device to send messages")
                        .font(BOLD)
                        .color(theme.text),
                    text(
                        "Use your Matrix recovery key, or verify Dislarp in another client \
                         and check again."
                    )
                    .size(14)
                    .color(theme.secondary),
                    row![
                        key,
                        action(
                            theme,
                            "Recover",
                            Kind::Primary,
                            open.then_some(Message::SignIn(Event::Recover)),
                        ),
                        action(
                            theme,
                            "Check again",
                            Kind::Plain,
                            open.then_some(Message::SignIn(Event::RefreshTrust)),
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(8),
            ]
            .spacing(14),
        )
        .padding(16)
        .width(Length::Fill)
        .style(move |_| fill(raised))
        .into(),
    )
}

/// The card's heading.
fn title<'a>(theme: &Theme, words: &'a str) -> Element<'a, Message> {
    text(words)
        .size(32)
        .font(BOLD)
        .color(theme.text)
        .width(Length::Fill)
        .into()
}

/// A field's label over it.
fn label<'a>(theme: &Theme, words: &'a str) -> Element<'a, Message> {
    text(words)
        .size(12)
        .font(BOLD)
        .color(theme.secondary)
        .into()
}

/// The QR code Discord's phone app scans to link, black on white with the
/// blank margin scanners need, at whole pixels a module, up to 176 px.
/// Grey pixels read the same in either renderer's format.
pub fn qr_code(address: &str) -> Option<(iced::advanced::image::Handle, f32)> {
    /// The blank margin scanners need, in modules.
    const QUIET: usize = 4;
    let code = qrcode::QrCode::new(address.as_bytes()).ok()?;
    let width = code.width();
    let modules = code.to_colors();
    let side = width + 2 * QUIET;
    let scale = (176 / side).max(1);
    let pixels_side = side * scale;
    let mut pixels = vec![255u8; pixels_side * pixels_side * 4];
    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (index % pixels_side / scale, index / pixels_side / scale);
        let dark = (QUIET..QUIET + width).contains(&x)
            && (QUIET..QUIET + width).contains(&y)
            && modules[(y - QUIET) * width + (x - QUIET)] == qrcode::Color::Dark;
        if dark {
            pixel[..3].fill(0);
        }
    }
    let handle =
        iced::advanced::image::Handle::from_rgba(pixels_side as u32, pixels_side as u32, pixels);
    Some((handle, pixels_side as f32))
}
