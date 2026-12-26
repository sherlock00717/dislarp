//! Updates: the desktop's `Updates` looks at the releases and installs one
//! (`desktop.rs`); this asks for a look when the check is turned on, on
//! Check now, once at start with the check on and every six hours after,
//! shows what it found, and tells of a newer release once in a
//! notification that opens About. Nothing installs unless Update and
//! restart is pressed; once the update is ready, the window ends so `main`
//! can finish it. It runs with Settings closed; About only shows it
//! (`settings/updates.rs`).

use std::time::Duration;

use iced::Task;

use crate::{
    app::{App, Message},
    desktop::{self, ABOUT, Offered, UpdateChoices, UpdateStatus, UpdatesShown},
    layout::Layout,
    settings::Section,
};

/// How long between looks while Dislarp runs. GitHub allows an address 60
/// requests an hour without an account.
pub const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Debug)]
pub enum Event {
    /// Six hours went by.
    Due,
    CheckNow,
    Install,
    Cancel,
    Skip,
    /// The offered release's page, in the browser.
    View,
}

/// Whether a build with this channel looks for updates. Every release
/// channel may look; development builds find nothing to install because
/// `decide()` reports them as `Outcome::FromSource`.
pub fn update_checks_allowed_for(_channel: &str) -> bool {
    true
}

/// Whether this build looks for updates.
pub fn update_checks_allowed() -> bool {
    update_checks_allowed_for(&crate::build().channel)
}

/// Whether an unasked-for look happens: the person left the check on and
/// this build may look at all.
pub fn should_look_for_updates(check_for_updates: bool, channel: &str) -> bool {
    check_for_updates && update_checks_allowed_for(channel)
}

/// What the person chose of updates: nightlies or not, and the release
/// skipped.
pub fn choices(layout: &Layout) -> UpdateChoices {
    let prefs = &layout.prefs;
    UpdateChoices {
        nightlies: prefs.update_nightlies,
        skipped: prefs.skipped_update.clone(),
    }
}

/// What About shows of the updates, where the desktop offers them.
pub fn shown(layout: &Layout) -> Option<UpdatesShown> {
    Some(desktop::desktop().updates()?.shown(&choices(layout)))
}

pub fn update_choices(app: &App) -> UpdateChoices {
    choices(&app.layout)
}

/// Looks at the releases; `announce` tells of a newer one in a
/// notification, as a look nobody asked for does.
pub fn look_for_updates(app: &mut App, announce: bool) {
    let Some(updates) = desktop::desktop().updates() else {
        return;
    };
    app.announce_updates |= announce;
    updates.look();
}

/// Whether an offered update should install without being asked. The
/// setting must be on, nothing else may be installing, the offer must be
/// available and installable and not skipped, and the same tag mustn't
/// already have been tried in this run so a failure doesn't loop.
pub fn should_install_automatically(
    install_automatically: bool,
    shown: &UpdatesShown,
    offered: Option<&Offered>,
    tried: Option<&str>,
    installing: bool,
) -> bool {
    let Some(offered) = offered else {
        return false;
    };
    install_automatically
        && !installing
        && shown.status == UpdateStatus::Available
        && shown.can_install
        && !offered.skipped
        && tried != Some(offered.tag.as_str())
}

/// The look or the update went further: a release to tell of, an automatic
/// install, or an update ready to finish.
pub fn updates_heard(app: &mut App) -> Task<Message> {
    let Some(updates) = desktop::desktop().updates() else {
        return Task::none();
    };
    if updates.ready() {
        tracing::info!("the update is ready; ending to finish it");
        crate::exit_for(crate::Exit::Update);
        return app.quit();
    }
    let choices = update_choices(app);
    let shown = updates.shown(&choices);
    let offered = updates.offered(&choices);
    if should_install_automatically(
        app.layout.prefs.install_updates_automatically,
        &shown,
        offered.as_ref(),
        app.auto_update_attempted.as_deref(),
        updates.installing(),
    ) {
        if let Some(offered) = offered {
            app.auto_update_attempted = Some(offered.tag);
        }
        updates.install(&choices);
        return Task::none();
    }
    if app.announce_updates && shown.status != UpdateStatus::Checking {
        app.announce_updates = false;
        announce_update(app, offered);
    }
    Task::none()
}

/// Tells of the newest release in a notification, once for each release,
/// unless notifications are off or the person skipped it.
fn announce_update(app: &mut App, offered: Option<desktop::Offered>) {
    let Some(offered) = offered.filter(|offered| !offered.skipped) else {
        return;
    };
    let prefs = &mut app.layout.prefs;
    if prefs.announced_update.as_deref() == Some(offered.tag.as_str()) {
        return;
    }
    prefs.announced_update = Some(offered.tag.clone());
    crate::layout::store(app.client.root(), "announced_update", &offered.tag);
    if !app.layout.prefs.notifications.unwrap_or(true) {
        return;
    }
    if let Some(notifier) = &app.shell.notifier {
        notifier.show(
            dislarp_core::chat::Alert {
                room: ABOUT.into(),
                title: format!("Dislarp {} is available", offered.tag),
                body: "Click to see what's new.".into(),
                picture: None,
                call: false,
                mention: false,
            },
            true,
        );
    }
}

pub fn update(app: &mut App, event: Event) -> Task<Message> {
    let Some(updates) = desktop::desktop().updates() else {
        return Task::none();
    };
    let choices = update_choices(app);
    match event {
        Event::Due => {
            if should_look_for_updates(app.layout.prefs.check_for_updates, &crate::build().channel)
            {
                look_for_updates(app, true);
            }
        }
        Event::CheckNow => {
            if update_checks_allowed() {
                look_for_updates(app, false);
            }
        }
        Event::Install => updates.install(&choices),
        Event::Cancel => updates.cancel(),
        Event::Skip => {
            if let Some(offered) = updates.offered(&choices).filter(|offered| !offered.skipped) {
                crate::layout::store(app.client.root(), "skipped_update", &offered.tag);
                app.layout.prefs.skipped_update = Some(offered.tag);
            }
        }
        Event::View => {
            if let Some(offered) = updates.offered(&choices) {
                crate::browser::open(&offered.page);
            }
        }
    }
    Task::none()
}

/// An update downloads: About shows how far, a few times a second.
pub fn updates_installing(app: &App) -> bool {
    app.win.settings.is_open()
        && desktop::desktop()
            .updates()
            .is_some_and(|updates| updates.installing())
}

/// Settings on About, as the release's notification opens it.
pub fn open_about(app: &mut App) -> Task<Message> {
    app.open_settings(Section::About)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unasked_for_look_needs_both_the_setting_and_a_build_that_may_look() {
        for channel in ["Development build", "Stable", "Nightly", "Pre-release"] {
            assert!(should_look_for_updates(true, channel), "{channel} may look");
            assert!(
                !should_look_for_updates(false, channel),
                "{channel} must not look with the setting off"
            );
        }
    }

    #[test]
    fn update_checks_are_allowed_for_every_channel() {
        for channel in ["Development build", "Stable", "Nightly", "Pre-release"] {
            assert!(
                update_checks_allowed_for(channel),
                "{channel} must be allowed to look"
            );
        }
    }

    fn shown(status: UpdateStatus, can_install: bool) -> UpdatesShown {
        UpdatesShown {
            status,
            can_install,
            ..UpdatesShown::default()
        }
    }

    fn offered(tag: &str, skipped: bool) -> Offered {
        Offered {
            tag: tag.into(),
            page: String::new(),
            skipped,
        }
    }

    #[test]
    fn automatic_install_needs_its_setting_and_a_fresh_installable_offer() {
        let available = shown(UpdateStatus::Available, true);
        let release = offered("v0.5.0", false);
        assert!(!should_install_automatically(
            false,
            &available,
            Some(&release),
            None,
            false
        ));
        let skipped = offered("v0.5.0", true);
        assert!(!should_install_automatically(
            true,
            &available,
            Some(&skipped),
            None,
            false
        ));
        let cannot_install = shown(UpdateStatus::Available, false);
        assert!(!should_install_automatically(
            true,
            &cannot_install,
            Some(&release),
            None,
            false
        ));
        assert!(!should_install_automatically(
            true,
            &available,
            Some(&release),
            Some("v0.5.0"),
            false
        ));
        assert!(should_install_automatically(
            true,
            &available,
            Some(&release),
            None,
            false
        ));
        assert!(should_install_automatically(
            true,
            &available,
            Some(&release),
            Some("v0.4.0"),
            false
        ));
        assert!(!should_install_automatically(
            true,
            &available,
            Some(&release),
            None,
            true
        ));
        assert!(!should_install_automatically(
            true, &available, None, None, false
        ));
    }
}
