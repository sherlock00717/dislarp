//! Sign-in: the screen without an account, linking Discord by code or
//! token, two-factor prompts and a saved account restoring.

use std::time::{Duration, Instant};

use dislarp_core::chat::{Event, MfaMethod};
use iced::{
    keyboard::{self, key},
    widget::Id,
};

use super::{a_picture_shown, change, interact, local, preview, shows, start};
use crate::{app::Message, mfa, signin};

#[test]
fn without_an_account_the_sign_in_screen_shows_and_the_preview_leaves_it() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    assert!(!crate::signin::workspace(&app));
    assert!(shows(&app, "Sign in to Dislarp"));
    if signin::MATRIX {
        assert!(shows(&app, "Use your existing Matrix account."));
    } else {
        assert!(shows(&app, "Show QR code"));
        interact(&mut app, |ui| {
            ui.click("Use a token").expect("Use a token");
        });
        interact(&mut app, |ui| {
            ui.click(Id::new(signin::TOKEN)).expect("the token's field");
            ui.typewrite("a-token");
        });
        assert_eq!(app.sign_in.token, "a-token");
        assert!(shows(&app, "Link"));
        // Neither a log line of what's typed nor of the screen tells it.
        let typed = signin::Event::Token("a-token".into());
        assert!(!format!("{typed:?}").contains("a-token"));
        assert!(!format!("{:?}", app.sign_in).contains("a-token"));
    }
    interact(&mut app, |ui| {
        ui.click("Explore local preview").expect("the preview");
    });
    assert!(crate::signin::workspace(&app));
    assert!(shows(&app, "general"));
}

#[test]
fn the_greeting_welcomes_and_welcomes_back_only_with_a_saved_login() {
    assert_eq!(signin::greeting(false), "Welcome");
    assert_eq!(signin::greeting(true), "Welcome back");

    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    assert!(!app.sign_in.restore_available, "nothing saved yet");
    // Both forms share the welcome eyebrow.
    assert!(shows(&app, "Welcome"));
    assert!(!shows(&app, "Welcome back"));

    app.sign_in.restore_available = true;
    assert!(shows(&app, "Welcome back"));
    assert!(!shows(&app, "Welcome"));
}

#[test]
fn the_welcome_portal_frames_the_form_and_the_live_preview() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let app = start(&folder, false);
    assert!(shows(&app, "Sign in to Dislarp"));
    assert!(shows(&app, "Welcome"));
    assert!(shows(&app, "Live preview"));
    assert!(shows(&app, "No account needed"));
    assert!(shows(&app, "Explore local preview"));
}

#[test]
#[cfg(not(feature = "matrix"))]
fn a_returning_login_is_the_sole_primary_and_keeps_the_other_ways_secondary() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    app.sign_in.restore_available = true;
    assert!(shows(&app, "Welcome back"));
    assert!(!shows(&app, "Welcome"));
    assert!(shows(&app, "Continue with saved login"));
    assert!(shows(&app, "Pick up where you left off, or link again."));
    assert!(!shows(&app, "Link your Discord account with your phone."));
    assert!(shows(&app, "Account risk"));
    assert!(shows(
        &app,
        "Discord may suspend accounts that use third-party apps like Dislarp. \
         Link at your own risk."
    ));
    assert!(shows(&app, "Show QR code"));
    assert!(shows(&app, "Use a token"));
}

#[test]
#[cfg(not(feature = "matrix"))]
fn a_returning_login_with_the_token_field_open_keeps_saved_login_sole() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    app.sign_in.restore_available = true;
    app.sign_in.token_open = true;
    assert!(shows(&app, "Continue with saved login"));
    assert!(shows(&app, "Show QR code"));
    assert!(shows(&app, "TOKEN"));
    assert!(shows(&app, "Link"));
}

#[test]
fn the_discord_link_panel_offers_one_primary_in_every_state() {
    use crate::signin::link_layout;
    // Fresh: the QR action is the panel's primary, the token is a fallback.
    let fresh = link_layout(false, false);
    assert!(fresh.code_primary && !fresh.code_fallback);
    assert!(fresh.token_fallback && !fresh.link_primary);
    // Returning: the saved login above the panel is the sole primary.
    let returning = link_layout(true, false);
    assert!(!returning.code_primary && returning.code_fallback);
    assert!(returning.token_fallback && !returning.link_primary);
    // Fresh with the token field open: the field's Link is the primary.
    let token = link_layout(false, true);
    assert!(!token.code_primary && token.code_fallback);
    assert!(!token.token_fallback && token.link_primary);
    // Returning with the token field open: the saved login stays sole.
    let both = link_layout(true, true);
    assert!(!both.code_primary && both.code_fallback);
    assert!(!both.token_fallback && !both.link_primary);
}

#[test]
#[cfg(not(feature = "matrix"))]
fn a_fresh_login_welcomes_with_the_phone_subtitle_and_one_qr_action() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let app = start(&folder, false);
    assert!(shows(&app, "Welcome"));
    assert!(shows(&app, "Link your Discord account with your phone."));
    assert!(!shows(&app, "Continue with saved login"));
    assert!(shows(&app, "Show QR code"));
    assert!(shows(&app, "Use a token"));
}

#[test]
#[cfg(feature = "matrix")]
fn the_matrix_form_shares_the_welcome_eyebrow_and_helper_note() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    assert!(shows(&app, "Welcome"));
    assert!(!shows(&app, "Welcome back"));
    assert!(shows(&app, "Sign in to Dislarp"));
    assert!(shows(&app, "Use your existing Matrix account."));
    assert!(shows(&app, "Sign in"));
    assert!(!shows(&app, "Continue with saved login"));
    assert!(!shows(&app, "or use your password"));
    assert!(shows(
        &app,
        "Sign in with your Matrix password. Single sign-on isn't available yet."
    ));
    app.sign_in.restore_available = true;
    assert!(shows(&app, "Welcome back"));
    assert!(!shows(&app, "Welcome"));
    assert!(shows(&app, "Continue with saved login"));
    assert!(shows(&app, "or use your password"));
    assert!(shows(&app, "Sign in"));
    assert!(!shows(&app, "Retry saved session"));
    assert!(shows(
        &app,
        "Sign in with your Matrix password. Single sign-on isn't available yet."
    ));
}

#[test]
#[cfg(not(feature = "matrix"))]
fn says_a_pasted_token_can_sign_its_app_out_and_that_unlinking_left_it() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    let note = "Pasting a token from another app can make Discord sign that app out. \
                The QR code is the safe way to link.";
    let kept = "Dislarp forgot your login on this computer. If you pasted a token, \
                the app or browser you copied it from is still signed in.";
    assert!(shows(&app, note));
    assert!(!shows(&app, kept));
    // Signed out of an account linked with a pasted token.
    app.client.apply(Event::LoggedOut);
    app.client.apply(Event::DiscordSessionKept);
    let _ = app.sync();
    assert!(shows(&app, kept));
}

#[test]
#[cfg(not(feature = "matrix"))]
fn a_pasted_token_goes_once_the_account_is_linked() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    let _ = app.update(Message::SignIn(signin::Event::OpenToken));
    let _ = app.update(Message::SignIn(signin::Event::Token("a-token".into())));
    // Refused, it stays to fix.
    let _ = app.sync();
    assert_eq!(app.sign_in.token, "a-token");
    // Linked, it goes, and its field with it.
    app.client.app.state.account = Some("1".into());
    let _ = app.sync();
    assert!(app.sign_in.token.is_empty());
    assert!(!app.sign_in.token_open);
}

#[test]
#[cfg(not(feature = "matrix"))]
fn linking_shows_the_code_then_who_scanned_it() {
    use dislarp_core::{application::DiscordLink, discord_link::Progress};
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    // As "Show QR code" starts it, without reaching Discord.
    app.client.app.state.discord_link = Some(DiscordLink::Starting);
    let _ = app.sync();
    assert!(shows(&app, "Getting a code..."));
    let _ = app.update(Message::Linking(Progress::Code(
        "https://discord.com/ra/a-code".into(),
    )));
    assert!(app.sign_in.code.is_some(), "the QR code drawn");
    assert!(shows(&app, "Scan it with the Discord app"));
    let _ = app.update(Message::Linking(Progress::Scanned("riley".into())));
    assert!(app.sign_in.code.is_none(), "the code let go");
    assert!(shows(&app, "Scanned"));
    assert!(shows(&app, "Confirm on your phone"));
    let _ = app.update(Message::Linking(Progress::Failed("It broke.".into())));
    assert!(shows(&app, "It broke."));
    assert!(shows(&app, "Try again"));
}

#[test]
fn a_held_request_asks_for_a_code_and_cancelling_closes_the_prompt() {
    let (mut app, _folder) = preview();
    app.client.apply(Event::MfaRequired {
        id: 7,
        methods: vec![MfaMethod::App, MfaMethod::Backup],
    });
    let _ = app.sync();
    assert!(shows(&app, "Multi-Factor Authentication"));
    assert!(shows(
        &app,
        "Enter the 6-digit code from your authenticator app."
    ));
    interact(&mut app, |ui| {
        ui.click(Id::new(mfa::CODE)).expect("the code's field");
        ui.typewrite("123456");
    });
    // Enter sends once the code is whole, in the view built after it.
    interact(&mut app, |ui| {
        ui.click(Id::new(mfa::CODE)).expect("the code's field");
        ui.tap_key(keyboard::Key::Named(key::Named::Enter));
    });
    let prompt = app.client.app.mfa_prompt().expect("the prompt");
    assert_eq!(prompt.code, "123456");
    assert!(prompt.busy, "confirming");
    assert!(shows(&app, "Confirming..."));
    // Discord turned it down: the prompt stays for another try.
    app.client.apply(Event::MfaFinished {
        id: 7,
        result: Err("Invalid two-factor code".into()),
    });
    let _ = app.sync();
    assert!(shows(&app, "Invalid two-factor code"));
    // The other way lists the methods, and a backup code warns first.
    interact(&mut app, |ui| {
        ui.click("Verify with something else")
            .expect("the other way");
    });
    interact(&mut app, |ui| {
        ui.click("Use a backup code").expect("a backup code");
    });
    assert!(shows(&app, "Slow down! Are you sure?"));
    assert_eq!(app.mfa.wait.left, 10, "the button waits");
    interact(&mut app, |ui| {
        ui.click("Cancel").expect("Cancel");
    });
    assert!(app.client.app.mfa_prompt().is_none());
    assert!(!shows(&app, "Multi-Factor Authentication"));
}

#[test]
fn a_saved_account_restoring_at_start_shows_only_the_notice_until_it_fails() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    // As a start on a saved account leaves the core, without reaching it.
    let state = &mut app.client.app.state;
    state.busy = true;
    state.notice = Some("Connecting to Discord...".into());
    app.sign_in.starting = true;
    let _ = app.sync();
    assert!(shows(&app, "Connecting to Discord..."));
    assert!(!shows(&app, "Sign in to Dislarp"));
    let state = &mut app.client.app.state;
    state.busy = false;
    state.notice = Some("Discord said no.".into());
    let _ = app.sync();
    assert!(!app.sign_in.starting);
    assert!(shows(&app, "Sign in to Dislarp"));
}

#[test]
fn the_sign_in_screen_lets_go_of_the_timelines_pictures() {
    let (mut app, _folder) = preview();
    let _picture = a_picture_shown(&mut app);
    change(&mut app, |state| state.preview = false);
    assert!(!crate::signin::workspace(&app));
    drop(app.view());
    assert!(app.win.pictures.fitter.borrow().is_empty(), "the copy went");
}

#[test]
fn the_sign_in_screen_says_the_gpu_failed_until_dismissed() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    assert!(!shows(&app, crate::graphics::NOTICE));
    app.shell.gpu_notice = true;
    assert!(shows(&app, crate::graphics::NOTICE));
    assert!(shows(&app, "Sign in to Dislarp"), "over the card");
    interact(&mut app, |ui| {
        ui.click("Dismiss").expect("Dismiss");
    });
    assert!(!shows(&app, crate::graphics::NOTICE));
}

#[test]
fn back_on_the_sign_in_screen_the_matrix_id_takes_the_keys() {
    let (mut app, _folder) = preview();
    app.client
        .dispatch(dislarp_core::application::Action::Logout);
    assert!(!crate::signin::workspace(&app), "the preview is left");
    // Its field is focused once, as the screen comes back.
    let focus = app.sign_in.sync(app.client.state(), app.client.root());
    assert_eq!(focus.units(), usize::from(signin::MATRIX));
    let again = app.sign_in.sync(app.client.state(), app.client.root());
    assert_eq!(again.units(), 0);
}

/// Sign-in shows the stock look even with a theme chosen, so no theme can
/// dress it up with its own logo or faces; the workspace shows the theme.
#[test]
fn the_sign_in_screen_shows_the_stock_look_whatever_the_theme() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut themed = start(&folder, true);
    assert!(themed.choose_theme("nord"));
    crate::layout::flush(folder.path());
    drop(themed);
    let mut app = start(&folder, false);
    assert!(!crate::signin::workspace(&app));
    assert_eq!(app.theme.id, crate::themes::stock_theme().id);
    interact(&mut app, |ui| {
        ui.click("Explore local preview").expect("the preview");
    });
    assert!(crate::signin::workspace(&app));
    assert_eq!(app.theme.id, "nord");
}

#[test]
fn the_portal_fits_the_window_at_each_reviewed_size() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    for (width, height) in [(1440.0, 900.0), (1120.0, 760.0), (941.0, 1066.0)] {
        app.shell.frame = iced::Size::new(width, height);
        app.window = iced::Size::new(width, height);
        for label in [
            "Welcome",
            "Sign in to Dislarp",
            "Explore local preview",
            "Built for the community",
        ] {
            assert!(
                shows(&app, label),
                "{label:?} not in view at {width}x{height}"
            );
        }
        if signin::MATRIX {
            assert!(shows(&app, "Sign in"), "Sign in at {width}x{height}");
        } else {
            assert!(
                shows(&app, "Show QR code"),
                "Show QR code at {width}x{height}"
            );
            assert!(
                shows(&app, "Account risk"),
                "Account risk at {width}x{height}"
            );
        }
    }
    // Returning adds the saved-login action above the panel: still fits.
    app.sign_in.restore_available = true;
    for (width, height) in [(1440.0, 900.0), (1120.0, 760.0), (941.0, 1066.0)] {
        app.shell.frame = iced::Size::new(width, height);
        app.window = iced::Size::new(width, height);
        for label in [
            "Continue with saved login",
            "Explore local preview",
            "Built for the community",
        ] {
            assert!(
                shows(&app, label),
                "{label:?} not in view at {width}x{height}"
            );
        }
    }
}

#[test]
fn drawing_the_screen_and_changing_state_keep_the_scene_clock() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    let first = Instant::now();
    let _ = app.update(Message::SignIn(signin::Event::Tick(first)));
    let _ = app.update(Message::SignIn(signin::Event::Tick(
        first + Duration::from_millis(250),
    )));
    let phase = app.sign_in.elapsed;
    close(phase, 0.25);
    // A redraw, a state change and its sync all leave the clock alone.
    drop(app.view());
    assert_eq!(app.sign_in.elapsed, phase);
    app.sign_in.restore_available = true;
    drop(app.view());
    let _ = app.sync();
    assert_eq!(app.sign_in.elapsed, phase);
}

fn close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-4,
        "{actual} is not close to {expected}"
    );
}

/// The first tick only starts the sign-in clock; later ticks move it by
/// the real gap, capped so a sleep or hidden window cannot jump the scene.
#[test]
fn the_first_tick_starts_the_sign_in_clock_and_a_long_gap_is_clamped() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    assert_eq!(app.sign_in.elapsed, 0.0);
    assert!(app.sign_in.last_tick.is_none());

    let first = Instant::now();
    let _ = app.update(Message::SignIn(signin::Event::Tick(first)));
    assert_eq!(app.sign_in.last_tick, Some(first));
    assert_eq!(app.sign_in.elapsed, 0.0, "the first tick sets the clock");

    let next = first + Duration::from_millis(100);
    let _ = app.update(Message::SignIn(signin::Event::Tick(next)));
    assert_eq!(app.sign_in.last_tick, Some(next));
    close(app.sign_in.elapsed, 0.1);

    let after_a_pause = next + Duration::from_secs(5);
    let _ = app.update(Message::SignIn(signin::Event::Tick(after_a_pause)));
    assert_eq!(app.sign_in.last_tick, Some(after_a_pause));
    close(app.sign_in.elapsed, 0.1 + 0.25);
}

#[test]
fn repeated_ticks_move_the_sign_in_scene_forward_monotonically() {
    let folder = tempfile::tempdir_in(local()).expect("test folder");
    let mut app = start(&folder, false);
    let mut now = Instant::now();
    let _ = app.update(Message::SignIn(signin::Event::Tick(now)));
    let mut previous = app.sign_in.elapsed;
    assert_eq!(previous, 0.0);

    for _ in 0..40 {
        now += Duration::from_millis(33);
        let _ = app.update(Message::SignIn(signin::Event::Tick(now)));
        assert!(
            app.sign_in.elapsed > previous,
            "elapsed went backwards from {previous} to {}",
            app.sign_in.elapsed
        );
        previous = app.sign_in.elapsed;
    }
    close(previous, 40.0 * 0.033);
}

#[test]
fn a_sign_in_tick_debugs_without_leaking_anything() {
    let tick = signin::Event::Tick(Instant::now());
    let printed = format!("{tick:?}");
    assert_eq!(printed, "Tick");
    assert!(!printed.contains("Instant"));
}
