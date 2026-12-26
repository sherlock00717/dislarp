//! Plugin visual and wiring tests: Embed More Images' rendered format badge
//! and its gating, Staff Tag in the member and voice lists, and the
//! BetterAnimations surfaces the iced transitions consult.

use std::time::Duration;

use super::{change, shows, start_unguarded};
use crate::app::App;
use dislarp_core::{
    application::member_server,
    better_animations::{self, Accordion, AnimationConfig, Easing, Phase, Surface},
    chat::{Attachment, ChatMessage, Picture, Pixels, Placement},
    extra_images, staff_tag,
};

/// The plugins this test file turns on share process-wide enabled flags; the
/// window start lock keeps them from racing the other tests that construct
/// windows or change plugin state.
struct Locked {
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl Locked {
    fn take() -> Self {
        Self {
            _guard: crate::tests::APP_START_LOCK
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        }
    }
}

/// Leaves the display plugins off and their settings at defaults for the
/// tests beside this one, even when an assertion fails partway.
struct PluginsOff;

impl Drop for PluginsOff {
    fn drop(&mut self) {
        extra_images::set_enabled(false);
        extra_images::set(extra_images::Settings::default());
        staff_tag::set_enabled(false);
        staff_tag::set(staff_tag::Settings::default());
        better_animations::set_enabled(false);
        better_animations::set(better_animations::Settings::default());
    }
}

fn start() -> (App, tempfile::TempDir) {
    let folder = tempfile::tempdir_in(super::local()).expect("test folder");
    (start_unguarded(&folder, true), folder)
}

/// A 40 by 30 picture, small and cheap for the gallery.
fn tiny_picture() -> std::sync::Arc<Picture> {
    std::sync::Arc::new(Picture {
        width: 40,
        height: 30,
        rgba: Pixels::new(40, 30, vec![128; 40 * 30 * 4]),
        ..Default::default()
    })
}

/// Replaces the open room's messages with one carrying `attachments`.
fn one_message(app: &mut App, attachments: Vec<Attachment>) {
    change(app, |state| {
        state.messages = std::sync::Arc::new(vec![std::sync::Arc::new(ChatMessage {
            item: "i0".into(),
            author: "Sam".into(),
            attachments,
            ..Default::default()
        })]);
    });
}

fn picture_attachment(name: &str) -> Attachment {
    Attachment {
        name: name.into(),
        size: None,
        image: true,
        dimensions: Some((40, 30)),
        preview: Some(tiny_picture()),
        preview_failed: false,
        placement: Placement::Message,
        gif: None,
        spoiler: false,
        video: false,
        audio: false,
        url: Some(format!("https://example.com/{name}").into()),
        description: None,
        fake: false,
    }
}

#[test]
fn plugin_settings_from_the_registry_reach_the_display_hooks() {
    let _locked = Locked::take();
    let _off = PluginsOff;
    let (mut app, _folder) = start();

    let mut staff = staff_tag::Settings::default();
    staff.general.use_crown = false;
    staff.general.ignore_bots = true;
    staff.tag_places.member_list = false;
    let embed = extra_images::Settings {
        enable_format_extension: false,
    };
    let mut animations = better_animations::Settings::default();
    animations.general.quick_preview = false;
    animations.set_config(
        Surface::Popouts,
        Phase::Enter,
        AnimationConfig {
            duration: 432,
            easing: Easing::Linear,
            ..Default::default()
        },
    );
    app.layout.staff_tag = Some(staff.clone());
    app.layout.embed_more_images = Some(embed.clone());
    app.layout.better_animations = Some(animations.clone());
    for id in ["staff-tag", "embed-more-images", "better-animations"] {
        app.plugins.enable(id).expect("a safe plugin");
    }
    crate::plugins::apply_saved_plugin_settings(&app.layout, &app.plugins);

    assert_eq!(staff_tag::settings(), staff);
    assert_eq!(extra_images::settings(), embed);
    assert_eq!(better_animations::settings(), animations);
    assert!(staff_tag::enabled());
    assert!(extra_images::enabled());
    assert!(better_animations::enabled());
    assert_eq!(
        extra_images::format_badge("photo.bmp"),
        None,
        "the badge setting is off"
    );
    assert_eq!(
        better_animations::duration_or(Duration::from_millis(600), Surface::Popouts, Phase::Enter),
        Duration::from_millis(432)
    );

    for id in ["staff-tag", "embed-more-images", "better-animations"] {
        app.plugins.disable(id).expect("a safe plugin");
    }
    crate::plugins::apply_saved_plugin_settings(&app.layout, &app.plugins);
    assert!(!staff_tag::enabled());
    assert!(!extra_images::enabled());
    assert!(!better_animations::enabled());
    assert_eq!(extra_images::format_badge("photo.bmp"), None);
    assert_eq!(
        better_animations::duration_or(Duration::from_millis(600), Surface::Popouts, Phase::Enter),
        Duration::from_millis(600),
        "the fallback comes back while the plugin is off"
    );
}

#[test]
fn embed_more_images_badge_gates_by_plugin_and_setting_in_a_picture() {
    let _locked = Locked::take();
    let _off = PluginsOff;
    let (mut app, _folder) = start();
    app.layout.embed_more_images = Some(extra_images::Settings {
        enable_format_extension: true,
    });
    app.plugins
        .enable("embed-more-images")
        .expect("a safe plugin");
    crate::plugins::apply_saved_plugin_settings(&app.layout, &app.plugins);
    assert_eq!(
        extra_images::format_badge("photo.bmp").as_deref(),
        Some("BMP"),
        "the production helper gates the enabled plugin and setting"
    );
    assert_eq!(
        extra_images::format_badge("photo.jpg"),
        None,
        "a format the plugin does not handle"
    );

    one_message(&mut app, vec![picture_attachment("photo.bmp")]);
    assert!(shows(&app, "BMP"), "the uppercase badge is drawn on it");

    extra_images::set_enable_format_extension(false);
    assert_eq!(extra_images::format_badge("photo.bmp"), None);
    assert!(!shows(&app, "BMP"), "the setting hides the badge");

    extra_images::set_enable_format_extension(true);
    assert!(shows(&app, "BMP"));
    app.plugins
        .disable("embed-more-images")
        .expect("a safe plugin");
    crate::plugins::display_plugins_from_registry(&app.plugins);
    assert_eq!(extra_images::format_badge("photo.bmp"), None);
    assert!(
        !shows(&app, "BMP"),
        "turning the plugin off hides the badge"
    );
}

#[test]
fn staff_tag_renders_in_member_and_voice_lists_gated_by_place_and_ignores() {
    let _locked = Locked::take();
    let _off = PluginsOff;
    let (mut app, _folder) = start();
    app.client.app = member_server(&["30"]);
    app.client.app.state.account = Some("1".into());
    let mut settings = staff_tag::Settings::default();
    settings.general.use_crown = false;
    app.layout.staff_tag = Some(settings.clone());
    app.plugins.enable("staff-tag").expect("a safe plugin");
    crate::plugins::apply_saved_plugin_settings(&app.layout, &app.plugins);
    change(&mut app, |_| {});
    app.show_roster(false);

    assert_eq!(
        app.client
            .app
            .staff_tag_for(
                "99",
                "discord:10:11",
                false,
                staff_tag::TagPlace::MemberList
            )
            .as_ref()
            .map(|tag| tag.tag_type),
        Some(staff_tag::TagType::Owner)
    );
    assert_eq!(
        app.client
            .app
            .staff_tag_for("1", "discord:10:12", false, staff_tag::TagPlace::VoiceList)
            .as_ref()
            .map(|tag| tag.tag_type),
        Some(staff_tag::TagType::Management)
    );
    assert!(
        app.client
            .app
            .staff_tag_for("4", "discord:10:12", false, staff_tag::TagPlace::VoiceList)
            .is_none(),
        "a member with no staff permission gets no tag"
    );
    assert!(shows(&app, "Owner"), "Owen is tagged in the member list");
    assert!(
        shows(&app, "Management"),
        "Alice is tagged in the member and voice lists"
    );

    // Only the member list off: the voice list still tags Alice.
    settings.tag_places.member_list = false;
    staff_tag::set(settings.clone());
    assert!(
        !shows(&app, "Owner"),
        "the member-list place switch suppresses Owen's tag"
    );
    assert!(
        shows(&app, "Management"),
        "the voice-list place still tags Alice"
    );

    // Both lists off: Alice's tag goes too.
    settings.tag_places.voice_list = false;
    staff_tag::set(settings.clone());
    assert!(!shows(&app, "Management"));

    // Ignore myself suppresses this account's tag everywhere, not others'.
    settings.tag_places.member_list = true;
    settings.tag_places.voice_list = true;
    settings.general.ignore_myself = true;
    staff_tag::set(settings.clone());
    assert!(
        app.client
            .app
            .staff_tag_for("1", "discord:10:12", false, staff_tag::TagPlace::VoiceList)
            .is_none(),
        "Alice is this account"
    );
    assert!(
        !shows(&app, "Management"),
        "this account's own tag is suppressed"
    );
    assert!(shows(&app, "Owner"), "someone else's tag is unaffected");

    // Ignore bots suppresses an administrator bot, while not ignoring others.
    settings.general.ignore_myself = false;
    staff_tag::set(settings);
    assert!(
        app.client
            .app
            .staff_tag_for("6", "discord:10:11", true, staff_tag::TagPlace::Chat)
            .is_some(),
        "an admin bot is tagged by default"
    );
    let mut ignoring = staff_tag::settings();
    ignoring.general.ignore_bots = true;
    staff_tag::set(ignoring);
    assert!(
        app.client
            .app
            .staff_tag_for("6", "discord:10:11", true, staff_tag::TagPlace::Chat)
            .is_none(),
        "ignore bots suppresses it"
    );
    assert!(
        shows(&app, "Owner"),
        "an owner who is not a bot keeps theirs"
    );

    // Turning the plugin off suppresses all of them.
    app.plugins.disable("staff-tag").expect("a safe plugin");
    crate::plugins::display_plugins_from_registry(&app.plugins);
    assert!(!shows(&app, "Owner"));
    assert!(!shows(&app, "Management"));
}

#[test]
fn better_animations_surfaces_resolve_through_the_iced_hooks_and_fall_back() {
    let _locked = Locked::take();
    let _off = PluginsOff;
    let (mut app, _folder) = start();

    let mut animations = better_animations::Settings::default();
    animations.general.switch_cooldown_duration = 1500;
    for (surface, phase, duration) in [
        (Surface::Tooltips, Phase::Enter, 321),
        (Surface::Layers, Phase::Exit, 654),
        (Surface::Channels, Phase::Enter, 987),
        (Surface::Popouts, Phase::Enter, 432),
        (Surface::Messages, Phase::Enter, 777),
    ] {
        animations.set_config(
            surface,
            phase,
            AnimationConfig {
                duration,
                easing: Easing::Linear,
                ..Default::default()
            },
        );
    }
    let sidebars = animations
        .modules
        .get_mut(&Surface::MembersSidebar)
        .unwrap();
    sidebars.enter = None;
    sidebars.exit = None;
    sidebars.accordion = Some(Accordion {
        duration: 555,
        easing: Easing::Linear,
    });
    app.layout.better_animations = Some(animations.clone());
    app.plugins
        .enable("better-animations")
        .expect("a safe plugin");
    crate::plugins::apply_saved_plugin_settings(&app.layout, &app.plugins);
    assert!(better_animations::enabled());

    let fallback = Duration::from_millis(500);
    assert_eq!(
        crate::shell::tooltip_delay(fallback),
        Duration::from_millis(321),
        "Tooltips is wired to the plugin's resolved duration"
    );
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Layers, Phase::Exit),
        Duration::from_millis(654),
        "the theme fade's Layers exit uses the override"
    );
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Channels, Phase::Enter),
        Duration::from_millis(987),
        "the channel transition's Channels enter uses the override"
    );
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Popouts, Phase::Enter),
        Duration::from_millis(432),
        "the profile effect fade's Popouts enter uses the override"
    );
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Messages, Phase::Enter),
        Duration::from_millis(777)
    );
    assert_eq!(
        better_animations::easing_for(Surface::Popouts, Phase::Enter),
        Some(Easing::Linear),
        "the easing is the plugin's too"
    );
    assert_eq!(
        better_animations::accordion(&better_animations::settings(), Surface::MembersSidebar)
            .expect("the accordion-only sidebar")
            .duration,
        555
    );
    assert_eq!(
        better_animations::duration_or(fallback, Surface::MembersSidebar, Phase::Enter),
        fallback,
        "an accordion-only sidebar has no pack fade to replace its pacing"
    );
    assert!(
        !crate::shell::switch_ready(Some(1000), 2000),
        "the saved cooldown reaches the window's switch gate"
    );
    assert!(crate::shell::switch_ready(Some(1000), 2500));

    // A disabled module alone falls back, leaving the others on.
    let mut partial = animations.clone();
    partial.modules.get_mut(&Surface::Messages).unwrap().enabled = false;
    app.layout.better_animations = Some(partial);
    crate::plugins::apply_saved_plugin_settings(&app.layout, &app.plugins);
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Messages, Phase::Enter),
        fallback
    );
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Layers, Phase::Exit),
        Duration::from_millis(654)
    );

    // With the plugin off, every call site keeps its native fallback.
    app.plugins
        .disable("better-animations")
        .expect("a safe plugin");
    crate::plugins::apply_saved_plugin_settings(&app.layout, &app.plugins);
    assert!(!better_animations::enabled());
    assert_eq!(crate::shell::tooltip_delay(fallback), fallback);
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Layers, Phase::Exit),
        fallback
    );
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Channels, Phase::Enter),
        fallback
    );
    assert_eq!(
        better_animations::duration_or(fallback, Surface::Popouts, Phase::Enter),
        fallback
    );
    assert!(better_animations::easing_for(Surface::Popouts, Phase::Enter).is_none());
    assert!(crate::shell::switch_ready(Some(1000), 1001));
}
