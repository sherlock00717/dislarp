//! The root's side of the screen contract (`docs/client/structure.md`): the
//! screens' slots opened, updated and closed through a [`Cx`], and the one
//! pass after each message that does what their updates asked
//! ([`App::settle`]).

use iced::Task;

use super::{App, Message};
use crate::{
    ctx::{Ctx, Focus, Pref, Request, Screen, cx},
    settings::{Event, Section, Settings},
    slot::Why,
};

/// The most passes `settle` makes.
const PASSES: usize = 4;

impl App {
    /// The view's context: the look, the pictures, the core's state and
    /// the root's.
    pub fn ctx(&self) -> Ctx<'_> {
        Ctx {
            look: self.look(),
            pictures: &self.win.pictures,
            app: &self.client.app,
            state: self.client.state(),
            plays: crate::pictures::plays(self),
            layout: &self.layout,
            themes: &self.themes,
            pace: crate::themes::pace_of(
                self.shell.window.is_some(),
                self.shell.minimized,
                self.shell.focused,
                self.win.settings.get().is_some(),
                self.layout.theme_performance,
                self.layout.reduced_motion(),
                self.themes.unfocused(&self.theme.id),
            ),
            account: &self.account,
            build: &self.build,
            video: &self.video,
            scale: self.device_scale(),
            keybinds: &self.keybinds,
            plugins: &self.plugins,
            own_title_bar: self.shell.own_title_bar,
            gpu_notice: self.shell.gpu_notice,
            tray: self
                .shell
                .tray
                .as_ref()
                .is_some_and(|tray| tray.available()),
            sign_in: &self.sign_in,
            lanes: crate::timeline::lanes(self),
            link_spot: &self.link_spot,
            profiles: &self.profiles,
            minute: self.minute,
            pointed: &self.pointed,
            pressed: &self.pressed,
            menu: self.win.menu.as_ref(),
            picker: self.win.picker.get(),
            above: self.shell.frame.height - self.window.height,
            composer: &self.composer,
            playback: &self.playback,
            modifiers: self.modifiers,
            in_server: self.in_server,
            post_author: self.post_author.as_deref(),
            header: &self.header,
            drafts: &self.drafts,
            forum_post: &self.forum_post,
            uploads: &self.uploads,
            searching: &self.searching,
            call: &self.call,
            header_spot: &self.header_spot,
            friends: &self.friends,
            active_now: &self.active_now,
            account_pointed: self.account_pointed,
            browse_filter: &self.sidebar.browse_filter,
            aside_width: crate::thread::aside_width(self),
            translations: &self.translations,
            open: crate::ctx::Open {
                members: crate::header::members_shown(self),
                aside: crate::thread::aside_shown(self),
                header_tools: crate::window_bar::header_tools(self),
            },
        }
    }

    /// Opens Settings on a section, or shows the section in Settings
    /// already open.
    pub fn open_settings(&mut self, section: Section) -> Task<Message> {
        let mut cx = cx!(self);
        let settings = self.win.settings.open(|| Settings::open(&mut cx));
        let task = settings.show(section, &mut cx);
        self.win.settings_section = section;
        Task::batch([task, self.settle()])
    }

    pub fn close_settings(&mut self) -> Task<Message> {
        self.close_settings_for(Why::User)
    }

    pub fn close_settings_for(&mut self, why: Why) -> Task<Message> {
        let mut cx = cx!(self);
        if !self.win.settings.close(&mut cx, why) {
            return Task::none();
        }
        self.settle()
    }

    pub fn settings_event(&mut self, event: Event) -> Task<Message> {
        // Open opens them where they're closed, as the update's notice and
        // a profile's Game Activity do.
        if let Event::Open(section) = event {
            return self.open_settings(section);
        }
        if let Event::Reopen = event {
            return self.open_settings(self.win.settings_section);
        }
        // A background file decoded off the UI thread is kept in the
        // window's picture cache before the page sets it as the chosen
        // background, so the next view draws it without decoding again.
        // Choosing/enabling/clearing a video also forgets a failed
        // preparation for that source, so a fixed or re-picked file retries.
        if let Event::Theme(
            crate::settings::appearance::Event::BackgroundVideoChosen(_)
            | crate::settings::appearance::Event::BackgroundVideoEnabled(true)
            | crate::settings::appearance::Event::BackgroundVideoClear,
        ) = &event
        {
            self.win.pictures.clear_background_video_failure();
        }
        let settings_open = self.win.settings.get().is_some();
        let settings_generation = self
            .win
            .settings
            .get()
            .map(|settings| settings.background_prep_gen);
        let mut stored_background = false;
        match &event {
            Event::Theme(crate::settings::appearance::Event::BackgroundImagePrepared {
                generation,
                source,
                width,
                height,
                picture,
            }) => {
                let fresh = if *generation == u64::MAX {
                    self.layout
                        .prefs
                        .background_image
                        .as_ref()
                        .is_some_and(|bg| bg.is_usable() && bg.source == *source)
                } else {
                    settings_generation == Some(*generation)
                };
                if fresh {
                    self.win.pictures.store_background_image(
                        source,
                        *width,
                        *height,
                        picture.clone(),
                    );
                    stored_background = true;
                }
            }
            Event::Theme(crate::settings::appearance::Event::BackgroundVideoPrepared {
                generation,
                source,
                width,
                height,
                loops,
                picture,
            }) => {
                let fresh = if *generation == u64::MAX {
                    self.layout
                        .prefs
                        .background_video
                        .as_ref()
                        .is_some_and(|bg| {
                            bg.is_usable() && bg.source == *source && bg.looping == *loops
                        })
                } else {
                    settings_generation == Some(*generation)
                };
                if fresh {
                    self.win.pictures.store_background_video(
                        source,
                        *width,
                        *height,
                        *loops,
                        picture.clone(),
                    );
                    stored_background = true;
                }
            }
            _ => {}
        }
        if stored_background {
            {
                let mut cx = cx!(self);
                cx.request(crate::ctx::Request::Changed(Pref::Theme));
            }
            if !settings_open {
                return self.settle();
            }
        }
        if let Event::Theme(crate::settings::appearance::Event::BackgroundVideoPrepared {
            picture: None,
            source,
            ..
        }) = &event
            && self
                .layout
                .prefs
                .background_video
                .as_ref()
                .is_some_and(|bg| bg.is_usable() && bg.source == *source)
        {
            if let Some(settings) = self.win.settings.get_mut() {
                settings.background_video_error =
                    Some(format!("Could not decode {source} as a video."));
            }
        }
        if let Event::Theme(crate::settings::appearance::Event::BackgroundImagePrepared {
            picture: None,
            source,
            ..
        }) = &event
            && self
                .layout
                .prefs
                .background_image
                .as_ref()
                .is_some_and(|bg| bg.is_usable() && bg.source == *source)
        {
            if let Some(settings) = self.win.settings.get_mut() {
                settings.background_error = Some(format!("Could not decode {source} as an image."));
            }
        }
        let mut cx = cx!(self);
        let Some(settings) = self.win.settings.get_mut() else {
            // No Settings page open: a background preparation still needs a
            // redraw so its failure/still is on screen.
            if matches!(
                &event,
                Event::Theme(
                    crate::settings::appearance::Event::BackgroundImagePrepared { .. }
                        | crate::settings::appearance::Event::BackgroundVideoPrepared { .. }
                )
            ) {
                cx.touch();
                return self.settle();
            }
            return Task::none();
        };
        let task = settings.update(event, &mut cx);
        self.win.settings_section = settings.section();
        Task::batch([task, self.settle()])
    }

    /// Starts preparing the active background video for the window's pixels
    /// when no matching prepared picture is cached, or a preparation is
    /// already in flight. The decode runs on a blocking worker with bounded
    /// scan work and returns a [`Event::Theme`] prepared event.
    fn prepare_background_video(&self) -> Task<Message> {
        let Some(bg) = self
            .layout
            .prefs
            .background_video
            .as_ref()
            .filter(|bg| bg.is_usable())
        else {
            return Task::none();
        };
        let source = bg.source.clone();
        let loops = bg.looping;
        let scale = self.device_scale();
        let px_w = crate::pictures::window_pixels(self.window.width.max(1.0).round() as u32, scale);
        let px_h =
            crate::pictures::window_pixels(self.window.height.max(1.0).round() as u32, scale);
        let Some((width, height)) = self
            .win
            .pictures
            .request_background_video_prepare(&source, loops, px_w, px_h)
        else {
            return Task::none();
        };
        let async_source = source.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    dislarp_core::video::decode_background_at(
                        std::path::Path::new(&async_source),
                        width,
                        height,
                    )
                    .map(|mut picture| {
                        if let Some(animation) = picture.animation.as_mut() {
                            animation.plays = if loops { 0 } else { 1 };
                        }
                        std::sync::Arc::new(picture)
                    })
                })
                .await
                .ok()
                .flatten()
            },
            move |picture| {
                crate::app::settings(Event::Theme(
                    crate::settings::appearance::Event::BackgroundVideoPrepared {
                        generation: u64::MAX,
                        source: source.clone(),
                        width,
                        height,
                        loops,
                        picture,
                    },
                ))
            },
        )
    }

    pub fn settings_escape(&mut self) -> Task<Message> {
        let mut cx = cx!(self);
        if let Some(settings) = self.win.settings.get_mut() {
            settings.escape(&mut cx);
        }
        self.settle()
    }

    /// Whether a keybind is being recorded, so the keys go to it.
    pub fn recording_keybind(&self) -> bool {
        self.win.settings.get().is_some_and(Settings::recording)
    }

    /// The camera Voice's settings try, for the window's video sources.
    pub fn camera_test(&self) -> Option<&dislarp_core::picture::Feed> {
        self.win.settings.get()?.camera_test().0
    }

    /// After each message: what the screens asked is done (a screen
    /// closed, menus and popups closed, a preference that others show
    /// heard, the title bar, a look at the releases), the window shows the
    /// theme chosen or previewed, the keys go where they were sent, the
    /// window syncs if anything changed, the videos are placed again if
    /// the camera being tried changed, and keybinds rest while one is
    /// recorded. It touches nothing while nothing was asked.
    pub fn settle(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        self.follow_protected();
        // The Message Logger changed outside its menus (Settings' Clear
        // kept messages): redraw the open conversation's rows.
        let logger = dislarp_core::message_logger::changes();
        if logger != self.history.logger_seen {
            self.history.logger_seen = logger;
            self.client
                .dispatch(dislarp_core::application::Action::RefreshLogger);
        }
        // A sync may close a screen the core closed, whose close asks
        // more; a few passes are enough for any chain the screens make.
        for _ in 0..PASSES {
            if self.requests.is_empty() && !self.dirty {
                break;
            }
            tasks.push(self.settle_pass());
        }
        // What the passes closed or opened may be a protected screen.
        if self.follow_protected() {
            tasks.push(self.settle_pass());
        }
        self.theme.reduced_motion = self.layout.reduced_motion();
        let videos = self
            .win
            .settings
            .get()
            .map(|settings| settings.camera_test())
            .map(|(feed, tries)| (feed.is_some(), tries))
            .unwrap_or_default();
        if videos != self.videos_for {
            self.videos_for = videos;
            crate::call::stage::place_videos(self);
        }
        // Keybinds rest while one is recorded, so pressing a toggle's keys
        // to record them doesn't toggle it.
        let recording = self.recording_keybind();
        if recording != self.keybinds.paused {
            self.keybinds.paused = recording;
            crate::desktop::desktop().pause_keybinds(recording);
        }
        // A background video from the saved layout (not chosen in Settings)
        // is prepared off the UI thread.
        tasks.push(self.prepare_background_video());
        // An accent whose tick stopped mid-colour (the window went still)
        // takes its colour as of now, so it never stays half way.
        self.step_accent(std::time::Instant::now(), true);
        // A resize's glass or a sound choice's cues reach the theme shown.
        self.themes.refresh_metrics(&mut self.theme);
        self.sync_cues();
        self.check_theme_transition();
        Task::batch(tasks)
    }

    /// One pass of [`App::settle`]: the requests, the preferences heard,
    /// the focus, then the sync.
    fn settle_pass(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        let mut focus = None;
        let mut heard: Vec<Pref> = Vec::new();
        let mut theme_applied = false;
        // A close may ask more of its own, so this runs until none is
        // left.
        while !self.requests.is_empty() {
            for request in std::mem::take(&mut self.requests) {
                match request {
                    Request::Close(screen) => self.close_screen(screen, Why::User),
                    Request::CloseMenus => self.win.menu = None,
                    Request::ClosePopups => {
                        crate::call::popups::close_popup(self);
                        // They cover the signal, whose touch says nothing
                        // as it's covered.
                        self.call.details.pointed = false;
                    }
                    Request::Focus(to) => {
                        self.focus_asked = true;
                        focus = Some(to);
                    }
                    Request::Changed(pref) => {
                        if !heard.contains(&pref) {
                            heard.push(pref);
                        }
                    }
                    Request::ThemeApplied => {
                        theme_applied = true;
                        if !heard.contains(&Pref::Theme) {
                            heard.push(Pref::Theme);
                        }
                    }
                    Request::TitleBar(system) => {
                        tasks.push(crate::window_bar::choose_title_bar(self, system));
                    }
                    Request::DiscordBar(on) => crate::window_bar::show_discord_bar(self, on),
                    Request::SeeThrough => tasks.push(self.see_through_changed()),
                    Request::LookForUpdates(announce) => {
                        if crate::updates::update_checks_allowed() {
                            crate::updates::look_for_updates(self, announce);
                        }
                    }
                    Request::Ask => tasks.push(self.ask()),
                    Request::KeepEmoji { near, first } => {
                        crate::picker::keep_emoji(self, near, first);
                    }
                    Request::Restart => tasks.push(self.restart()),
                    Request::ReadSystemMotion => tasks.push(crate::shell::read_system_motion()),
                    Request::PlaceEmoji { target, key } => {
                        tasks.push(crate::picker::place_emoji(self, target, key));
                    }
                    Request::PersonMenu { user, location } => {
                        let at = self.pressed.get();
                        tasks.push(crate::person_menu::open_person_menu(
                            self, &user, at, location,
                        ));
                    }
                    Request::DetectedGamesMenu => {
                        let at = self.pressed.get();
                        tasks.push(crate::settings::open_detected_games_menu(self, at));
                    }
                }
            }
        }
        for pref in heard {
            if pref == Pref::Theme
                && theme_applied
                && let Some(capture) = self.capture_theme_transition()
            {
                tasks.push(capture);
                theme_applied = false;
                continue;
            }
            tasks.push(self.changed(pref));
        }
        if theme_applied {
            self.theme_applied();
        }
        // The keys go where they were sent before the sync, so a field
        // that what the sync opens focuses (the status editor's, as My
        // Account's Custom Status closes Settings) takes them after.
        match focus {
            Some(Focus::Default) => tasks.push(crate::composer::refocus(self)),
            Some(Focus::Nobody) => tasks.push(iced::widget::operation::focus(super::NOBODY)),
            Some(Focus::Id(id)) => tasks.push(iced::widget::operation::focus(id)),
            None => {}
        }
        if std::mem::take(&mut self.dirty) {
            tasks.push(self.sync());
        }
        Task::batch(tasks)
    }

    /// Where the keys go stays explicit (`Request::Focus`), since about a
    /// dozen updates refocus with nothing opened or closed and some
    /// layers keep the keys where they are on purpose. This is the
    /// derived rule's backstop: an update that changed what's on top and
    /// asked nothing through `Request::Focus` is logged at debug, for
    /// finding one that leaves the keys in a field that's gone. Updates
    /// not yet on the contract focus with a task of their own and show
    /// here too.
    pub(super) fn focus_backstop(&self, top: Option<super::layers::Layer>) {
        let now = self.layers().next();
        if now != top && !self.focus_asked {
            tracing::debug!(from = ?top, to = ?now, "the top layer changed with no focus asked");
        }
    }

    /// Closes a screen the window opened, running its close.
    fn close_screen(&mut self, screen: Screen, why: Why) {
        let mut cx = cx!(self);
        match screen {
            Screen::Settings => {
                self.win.settings.close(&mut cx, why);
            }
            Screen::Picker => {
                self.win.picker.close(&mut cx, why);
            }
            Screen::TagCard => {
                self.win.tag_card.close(&mut cx, why);
            }
        }
    }

    /// A preference others show changed: the root does its part, then each
    /// screen open hears of it.
    pub(super) fn changed(&mut self, pref: Pref) -> Task<Message> {
        let mut task = Task::none();
        match pref {
            Pref::Clock | Pref::Rows => {
                let none = super::Messages::default();
                self.measure(&none, true);
                self.dirty = true;
            }
            Pref::Roster => self.show_roster(false),
            Pref::Keybinds => task = crate::keybinds::watch_keybinds(self),
            Pref::Idle => crate::away::idle_setting_changed(self),
            Pref::Theme => {
                self.shown_protected = self.protected();
                let before = self.theme.id.clone();
                self.show_wanted_theme();
                // Another theme may bring its own window look.
                if self.theme.id != before {
                    task = self.see_through_changed();
                }
            }
            Pref::DesktopIcon(target) => task = self.change_desktop_icon(target),
            Pref::Noise => {
                let suppressor = self.layout.voice.noise_suppression;
                if suppressor != dislarp_core::noise::Suppressor::Off {
                    self.call.noise_last = suppressor;
                }
            }
        }
        let cx = cx!(self);
        if let Some(settings) = self.win.settings.get_mut() {
            settings.changed(pref, &cx);
        }
        task
    }
}
