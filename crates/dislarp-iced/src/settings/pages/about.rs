//! About: the build, its updates and Dislarp's links.

use iced::{
    Element,
    widget::{column, row, text},
};

use super::{AccountEvent, Pref, account_message, pref};
use crate::settings::{Event, Page, build_tint};
use crate::{
    app::Message,
    controls::{Kind, action},
    fonts::BOLD,
    form::{self, switch},
    pictures::Icon,
    signin::{DISCORD_URL, GITHUB_URL},
};

impl<'a> Page<'a> {
    pub(in crate::settings) fn about_page(self) -> Element<'a, Message> {
        let settings = self.s;
        let theme = self.cx.look.theme;
        let build = self.cx.build;
        let prefs = &self.cx.layout.prefs;
        let mut channel = row![
            text(build.channel.as_str())
                .size(13)
                .font(BOLD)
                .color(build_tint(theme, build.tone))
        ];
        if !build.details.is_empty() {
            channel = channel.push(
                text(format!(" · {}", build.details))
                    .size(13)
                    .color(theme.muted)
                    .wrapping(text::Wrapping::None),
            );
        }
        let card = form::card(
            theme,
            form::beside(
                column![
                    text(build.headline.as_str())
                        .size(20)
                        .font(BOLD)
                        .color(theme.text)
                        .wrapping(text::Wrapping::None),
                    channel
                ]
                .spacing(4),
                action(
                    theme,
                    if settings.copied {
                        "Copied"
                    } else {
                        "Copy version"
                    },
                    Kind::Plain,
                    Some(crate::app::settings(Event::CopyVersion)),
                ),
            ),
        );
        let mut parts = vec![form::title(theme, "About"), card];
        parts.extend(self.updates_part());
        if crate::updates::update_checks_allowed() {
            parts.push(
                switch(
                    "Check for updates",
                    prefs.check_for_updates,
                    Some(pref(Pref::CheckUpdates(!prefs.check_for_updates))),
                )
                .description("Checks for new versions every 6 hours.")
                .fresh(self.fresh("check-updates"))
                .view(self.cx.look),
            );
            parts.push(
                switch(
                    "Include nightly builds",
                    prefs.update_nightlies,
                    prefs
                        .check_for_updates
                        .then(|| pref(Pref::Nightlies(!prefs.update_nightlies))),
                )
                .description("Get the newest features before release. Expect some bugs.")
                .fresh(self.fresh("update-nightlies"))
                .view(self.cx.look),
            );
        } else {
            parts.push(
                text("Update checks are disabled for this build.".to_owned())
                    .size(14)
                    .color(theme.muted)
                    .into(),
            );
        }
        parts.push(
            switch(
                "Install updates automatically",
                prefs.install_updates_automatically,
                prefs.check_for_updates.then(|| {
                    pref(Pref::InstallUpdatesAutomatically(
                        !prefs.install_updates_automatically,
                    ))
                }),
            )
            .description("Downloads and installs new versions when Dislarp starts. Your login and settings stay.")
            .view(self.cx.look),
        );
        parts.push(form::heading(theme, "LINKS"));
        let ink = crate::theme::rgb(theme.text);
        let link = |label, icon, page| -> Element<'a, Message> {
            action(
                theme,
                label,
                Kind::Plain,
                Some(account_message(AccountEvent::Open(page))),
            )
            .icon(self.cx.look.icon(icon, 18, ink))
            .into()
        };
        parts.push(form::buttons([
            link("GitHub", Icon::GitHub, GITHUB_URL),
            link("Discord", Icon::Discord, DISCORD_URL),
        ]));
        form::page(parts)
    }
}
