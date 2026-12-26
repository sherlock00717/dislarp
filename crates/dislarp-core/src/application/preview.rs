//! The preview, which shows Dislarp with sample rooms and no account.

use super::*;

impl Application {
    pub(super) fn start_preview(&mut self) -> Vec<Effect> {
        if self.state.busy || self.state.account.is_some() || self.state.preview {
            return vec![];
        }
        self.state.preview = true;
        self.state.servers = [
            preview_server(
                "friends",
                "Friends",
                &[
                    "general",
                    "games",
                    "weekend",
                    "lounge",
                    "introductions",
                    "music",
                    "clips",
                    "movie-night",
                    "hangout-voice",
                ],
            ),
            preview_server(
                "coop",
                "Co-op crew",
                &[
                    "announcements",
                    "looking-for-group",
                    "party-voice",
                    "strategy",
                    "loot",
                    "screenshots",
                    "squad-voice",
                ],
            ),
            preview_server(
                "design",
                "Design loft",
                &[
                    "design-general",
                    "inspiration",
                    "critique",
                    "assets",
                    "studio-voice",
                ],
            ),
            preview_server(
                "books",
                "Book club",
                &[
                    "book-general",
                    "currently-reading",
                    "recommendations",
                    "spoilers",
                    "reading-room",
                ],
            ),
            preview_server(
                "music",
                "Music room",
                &[
                    "music-chat",
                    "now-playing",
                    "production",
                    "sharing",
                    "listening-party",
                ],
            ),
            preview_server(
                "dev",
                "Dev corner",
                &[
                    "dev-general",
                    "rust",
                    "iced",
                    "show-and-tell",
                    "pairing-voice",
                ],
            ),
        ]
        .into_iter()
        .map(Arc::new)
        .collect();
        self.state.navigation = Navigation::Server("friends".into());
        self.state.rooms = [
            // Friends
            preview_channel("general", "general", 4, false),
            preview_channel("games", "games", 4, false),
            preview_channel("weekend", "weekend plans", 4, false),
            preview_channel("lounge", "Lounge", 4, true),
            preview_channel("introductions", "introductions", 4, false),
            preview_channel("music", "music", 5, false),
            preview_channel("clips", "clips", 5, false),
            preview_channel("movie-night", "movie-night", 5, false),
            preview_channel("hangout-voice", "Hangout", 4, true),
            // Co-op crew
            preview_channel("announcements", "announcements", 3, false),
            preview_channel("looking-for-group", "looking-for-group", 3, false),
            preview_channel("party-voice", "Party", 3, true),
            preview_channel("strategy", "strategy", 4, false),
            preview_channel("loot", "loot", 4, false),
            preview_channel("screenshots", "screenshots", 4, false),
            preview_channel("squad-voice", "Squad", 4, true),
            // Design loft
            preview_channel("design-general", "design-general", 5, false),
            preview_channel("inspiration", "inspiration", 5, false),
            preview_channel("critique", "critique", 5, false),
            preview_channel("assets", "assets", 4, false),
            preview_channel("studio-voice", "Studio", 4, true),
            // Book club
            preview_channel("book-general", "book-general", 5, false),
            preview_channel("currently-reading", "currently-reading", 5, false),
            preview_channel("recommendations", "recommendations", 5, false),
            preview_channel("spoilers", "spoilers", 4, false),
            preview_channel("reading-room", "Reading room", 4, true),
            // Music room
            preview_channel("music-chat", "music-chat", 5, false),
            preview_channel("now-playing", "now-playing", 5, false),
            preview_channel("production", "production", 5, false),
            preview_channel("sharing", "sharing", 4, false),
            preview_channel("listening-party", "Listening party", 4, true),
            // Dev corner
            preview_channel("dev-general", "dev-general", 5, false),
            preview_channel("rust", "rust", 5, false),
            preview_channel("iced", "iced", 5, false),
            preview_channel("show-and-tell", "show-and-tell", 5, false),
            preview_channel("pairing-voice", "Pairing", 4, true),
            // Direct messages
            preview_direct("sam", "Sam", 2, Some(chat::Presence::Online)),
            preview_direct("riley", "Riley", 2, Some(chat::Presence::Idle)),
            preview_direct("party", "Friday crew", 3, None),
            preview_direct("morgan", "Morgan", 2, Some(chat::Presence::Idle)),
            preview_direct("casey", "Casey", 2, Some(chat::Presence::Online)),
            preview_direct("jordan", "Jordan", 2, Some(chat::Presence::DoNotDisturb)),
            preview_direct("taylor", "Taylor", 2, Some(chat::Presence::Online)),
            preview_direct("alex", "Alex", 2, Some(chat::Presence::Online)),
            preview_direct("priya", "Priya", 2, Some(chat::Presence::Online)),
            preview_direct("noah", "Noah", 2, Some(chat::Presence::Offline)),
            preview_direct("mia", "Mia", 2, Some(chat::Presence::Idle)),
            preview_direct("book-club", "Book club", 4, None),
            preview_direct("weekend-trip", "Weekend trip", 3, None),
            preview_direct("game-night", "Game night", 4, None),
        ]
        .into_iter()
        .map(Arc::new)
        .collect();
        let friends: [(&str, chat::Presence, Option<&str>); 16] = [
            ("Sam", chat::Presence::Online, Some("Playing co-op games")),
            ("Riley", chat::Presence::Idle, Some("Listening to vinyl")),
            (
                "Morgan",
                chat::Presence::DoNotDisturb,
                Some("Sketching layouts"),
            ),
            ("Casey", chat::Presence::Online, Some("Mixing a track")),
            ("Jordan", chat::Presence::Idle, None),
            (
                "Taylor",
                chat::Presence::DoNotDisturb,
                Some("Reading a novel"),
            ),
            ("Alex", chat::Presence::Online, None),
            ("Priya", chat::Presence::Online, Some("At book club")),
            ("Noah", chat::Presence::Offline, None),
            ("Mia", chat::Presence::Idle, None),
            ("Lena", chat::Presence::Online, None),
            ("Owen", chat::Presence::DoNotDisturb, Some("In the studio")),
            ("Ava", chat::Presence::Online, None),
            ("Finn", chat::Presence::Idle, None),
            ("Zoe", chat::Presence::Offline, None),
            (
                "Quinn",
                chat::Presence::Online,
                Some("Reviewing pull requests"),
            ),
        ];
        self.state.friends = friends
            .into_iter()
            .enumerate()
            .map(|(i, (name, presence, activity))| chat::Friend {
                id: format!("@{}:preview.local", name.to_lowercase()),
                name: name.into(),
                nickname: None,
                avatar: None,
                decoration: None,
                presence: Some(presence),
                activity: activity.map(str::to_owned),
                activities: Default::default(),
                since: Some(1_704_067_200_000 + i as u64 * 86_400_000),
                style: None,
            })
            .collect();
        self.state.friend_requests = vec![
            chat::FriendRequest {
                id: "@ivy:preview.local".into(),
                name: "Ivy".into(),
                avatar: None,
                incoming: true,
                spam: false,
            },
            chat::FriendRequest {
                id: "@leo:preview.local".into(),
                name: "Leo".into(),
                avatar: None,
                incoming: true,
                spam: false,
            },
            chat::FriendRequest {
                id: "@nina:preview.local".into(),
                name: "Nina".into(),
                avatar: None,
                incoming: false,
                spam: false,
            },
        ];
        self.state.list_changes = self.state.list_changes.wrapping_add(1);
        for (room, lines) in [
            // Friends
            (
                "general",
                vec![
                    ("Sam", "Anyone around tonight?"),
                    (
                        "Sam",
                        "Thinking **co-op** after nine, if people are up for it.",
                    ),
                    ("Riley", "Yep. I should be free after dinner."),
                    ("You", "Nice, let's get a game going."),
                    (
                        "Sam",
                        "This is the local preview. Pick a conversation on the left, or send a message below to try it out.",
                    ),
                ],
            ),
            (
                "games",
                vec![
                    ("Riley", "What are we playing next?"),
                    ("Sam", "Something co-op. I'm open to suggestions."),
                    ("You", "I'm up for anything with a good **campaign**."),
                ],
            ),
            (
                "weekend",
                vec![
                    ("Riley", "Anyone free for a hike on Saturday?"),
                    ("Sam", "I'm in if the weather holds. **Morning** start?"),
                    ("You", "Count me in, as long as there's coffee."),
                ],
            ),
            (
                "lounge",
                vec![
                    ("Sam", "Hanging out in the lounge for a bit."),
                    ("You", "I'll join the call after this match."),
                ],
            ),
            (
                "introductions",
                vec![
                    (
                        "Morgan",
                        "Hi everyone! I'm Morgan, I mostly draw UI and **cosy** little scenes.",
                    ),
                    ("Riley", "Welcome Morgan! Glad to have you here."),
                    ("You", "Welcome aboard, Morgan!"),
                ],
            ),
            (
                "music",
                vec![
                    ("Casey", "What's everyone listening to this week?"),
                    ("Morgan", "Mostly *lo-fi* while I sketch."),
                    ("You", "I've had the same album on repeat all day."),
                ],
            ),
            (
                "clips",
                vec![
                    ("Ava", "Clipped that last round, it was **wild**."),
                    ("Riley", "Send it over, I missed it."),
                    ("You", "Drop the clip in here and I'll watch it after work."),
                ],
            ),
            (
                "movie-night",
                vec![
                    (
                        "Jordan",
                        "Movie night this Friday? I'm thinking a **classic**.",
                    ),
                    ("Riley", "Yes please. I'll bring snacks."),
                    ("You", "I'm in. Let's vote on the film in here."),
                ],
            ),
            (
                "hangout-voice",
                vec![
                    ("Riley", "Come hang out in voice, we're just chatting."),
                    ("You", "On my way!"),
                ],
            ),
            // Co-op crew
            (
                "announcements",
                vec![
                    (
                        "Riley",
                        "Welcome to Co-op crew. This server has its own channels.",
                    ),
                    ("You", "Thanks! Happy to be here."),
                ],
            ),
            (
                "looking-for-group",
                vec![
                    ("Sam", "Looking for one more for co-op tonight."),
                    ("You", "I can fill in if you still need someone."),
                ],
            ),
            (
                "party-voice",
                vec![
                    ("Sam", "Party voice is open, come join us."),
                    ("You", "Joining now!"),
                ],
            ),
            (
                "strategy",
                vec![
                    (
                        "Riley",
                        "Let's use **this channel** for loadout talk and route ideas.",
                    ),
                    (
                        "Lena",
                        "I like the flank on the left, it catches people off guard.",
                    ),
                    ("You", "Agreed. I'll try that route next match."),
                ],
            ),
            (
                "loot",
                vec![
                    (
                        "Owen",
                        "Anyone need the spare **shield module** I picked up?",
                    ),
                    ("Sam", "I could use it, thanks!"),
                    ("You", "I'll trade you a medkit for it."),
                ],
            ),
            (
                "screenshots",
                vec![
                    (
                        "Finn",
                        "Here's the screenshot from last night's **boss fight**.",
                    ),
                    ("Riley", "That frame is perfect."),
                    ("You", "Saving that one for the highlights."),
                ],
            ),
            (
                "squad-voice",
                vec![
                    ("Lena", "Squad voice is up, we're queueing in ten."),
                    ("You", "Give me two minutes and I'll join."),
                ],
            ),
            // Design loft
            (
                "design-general",
                vec![
                    (
                        "Morgan",
                        "Welcome to Design loft! Share what you're working on in **design-general**.",
                    ),
                    (
                        "Casey",
                        "I'm polishing the new onboarding screens this week.",
                    ),
                    ("You", "Excited to see everyone's work."),
                ],
            ),
            (
                "inspiration",
                vec![
                    ("Casey", "Found a great *moodboard* for the spring palette."),
                    ("Ava", "Oh, I love the warm tones in that."),
                    ("You", "Adding it to my references too."),
                ],
            ),
            (
                "critique",
                vec![
                    (
                        "Jordan",
                        "Could someone give my mockup a quick **critique**?",
                    ),
                    (
                        "Morgan",
                        "The spacing feels tight near the header, otherwise strong.",
                    ),
                    ("You", "I like the direction, especially the type scale."),
                ],
            ),
            (
                "assets",
                vec![
                    (
                        "Casey",
                        "Uploaded the new **icon set** to the shared folder.",
                    ),
                    ("You", "Thanks, I'll pull them into the build."),
                ],
            ),
            (
                "studio-voice",
                vec![
                    ("Morgan", "Studio voice is open for a quick design sync."),
                    ("You", "Be right there."),
                ],
            ),
            // Book club
            (
                "book-general",
                vec![
                    (
                        "Priya",
                        "Welcome to Book club! Our current pick is in **currently-reading**.",
                    ),
                    ("Mia", "I'm about halfway through and loving it so far."),
                    ("You", "No spoilers here please, I'm only on chapter three."),
                ],
            ),
            (
                "currently-reading",
                vec![
                    (
                        "Mia",
                        "Chapter twelve **completely** changed how I read the opening.",
                    ),
                    ("Noah", "I'm behind, but catching up tonight."),
                    ("You", "I'll read a few chapters before bed."),
                ],
            ),
            (
                "recommendations",
                vec![
                    (
                        "Noah",
                        "I'd recommend *The Long Way* if you liked last month's pick.",
                    ),
                    ("Lena", "Seconded, it's a slow burn in the best way."),
                    ("You", "Adding it to my list, thanks!"),
                ],
            ),
            (
                "spoilers",
                vec![
                    ("Mia", "Okay, can we talk about that **ending** now?"),
                    ("Noah", "I knew it was coming and it still got me."),
                    ("You", "Spoilers stay in here, agreed."),
                ],
            ),
            (
                "reading-room",
                vec![
                    (
                        "Priya",
                        "Reading room is open if anyone wants quiet company.",
                    ),
                    ("You", "I'll join with my tea."),
                ],
            ),
            // Music room
            (
                "music-chat",
                vec![
                    (
                        "Taylor",
                        "Welcome to the Music room! Drop recommendations in **now-playing**.",
                    ),
                    ("Alex", "I brought a new playlist to share later."),
                    ("You", "Can't wait to hear it."),
                ],
            ),
            (
                "now-playing",
                vec![
                    ("Alex", "Currently spinning *Night Drive* on repeat."),
                    ("Casey", "That bassline is so good."),
                    ("You", "Adding it to my queue right now."),
                ],
            ),
            (
                "production",
                vec![
                    ("Taylor", "Trying out a new **compressor** on the drum bus."),
                    ("Owen", "How's it sounding so far?"),
                    ("You", "Send a clip when you're happy with it."),
                ],
            ),
            (
                "sharing",
                vec![
                    ("Alex", "Sharing my first mix, be gentle!"),
                    ("You", "This sounds great, the vocals sit nicely."),
                ],
            ),
            (
                "listening-party",
                vec![
                    (
                        "Taylor",
                        "Listening party starts in five **minutes** in voice.",
                    ),
                    ("You", "I'll be there!"),
                ],
            ),
            // Dev corner
            (
                "dev-general",
                vec![
                    (
                        "Jordan",
                        "Welcome to Dev corner! Show off what you're building in **show-and-tell**.",
                    ),
                    ("Quinn", "I'm working on a small renderer this week."),
                    (
                        "You",
                        "Happy to review pull requests if anyone wants a second pair of eyes.",
                    ),
                ],
            ),
            (
                "rust",
                vec![
                    (
                        "Quinn",
                        "Lifetimes finally clicked when I read the `borrow` chapter.",
                    ),
                    ("Noah", "I still reach for `clone()` more than I should."),
                    ("You", "We've all been there, it gets easier."),
                ],
            ),
            (
                "iced",
                vec![
                    ("Sam", "The new widget layout API is so much cleaner."),
                    ("Quinn", "I'm rewriting my settings panel with it."),
                    ("You", "Let me know if you hit any rough edges."),
                ],
            ),
            (
                "show-and-tell",
                vec![
                    ("Ava", "I made a little **pixel editor** over the weekend."),
                    ("Finn", "That's so cool, can we see a demo?"),
                    ("You", "This is exactly what this channel is for."),
                ],
            ),
            (
                "pairing-voice",
                vec![
                    (
                        "Jordan",
                        "Pairing voice is open, we're debugging the sync bug.",
                    ),
                    ("You", "On my way, I'll bring headphones."),
                ],
            ),
            // Direct messages
            (
                "sam",
                vec![
                    (
                        "Sam",
                        "Hey! This is a sample DM. Your preview messages stay on this computer.",
                    ),
                    ("You", "Good to know, thanks!"),
                ],
            ),
            (
                "riley",
                vec![
                    ("Riley", "Hey, did you see the new channel list?"),
                    ("You", "Just did, it's looking much better."),
                ],
            ),
            (
                "party",
                vec![
                    ("Riley", "Who's joining on Friday?"),
                    ("Sam", "Count me in."),
                    ("You", "I'm in too, see you then."),
                ],
            ),
            (
                "morgan",
                vec![
                    (
                        "Morgan",
                        "Hey! Want to compare notes on the new layout tonight?",
                    ),
                    ("You", "Sure, I'll ping you after dinner."),
                ],
            ),
            (
                "casey",
                vec![
                    ("Casey", "Sent you the **track** we talked about."),
                    ("You", "Listening now, sounds great!"),
                ],
            ),
            (
                "jordan",
                vec![
                    ("Jordan", "Want to pair on the iced migration later?"),
                    ("You", "Yes, after my afternoon meeting."),
                ],
            ),
            (
                "taylor",
                vec![
                    (
                        "Taylor",
                        "I made a playlist for the weekend if you want it.",
                    ),
                    ("You", "Always! Share it when you get a chance."),
                ],
            ),
            (
                "alex",
                vec![
                    ("Alex", "Are you coming to the listening party?"),
                    ("You", "Wouldn't miss it."),
                ],
            ),
            (
                "priya",
                vec![
                    ("Priya", "Don't forget book club is meeting **tomorrow**."),
                    ("You", "Already marked my calendar."),
                ],
            ),
            (
                "noah",
                vec![
                    ("Noah", "I finally finished the chapter, no spoilers!"),
                    ("You", "Nice, we can talk in spoilers soon."),
                ],
            ),
            (
                "mia",
                vec![
                    ("Mia", "Have you read the new recommendation yet?"),
                    ("You", "Not yet, starting it tonight."),
                ],
            ),
            (
                "book-club",
                vec![
                    (
                        "Priya",
                        "Book club is officially moved to Thursdays at seven.",
                    ),
                    ("Mia", "Works for me!"),
                    ("You", "Thursday works, see you all then."),
                ],
            ),
            (
                "weekend-trip",
                vec![
                    ("Sam", "I booked the cabin for the weekend trip!"),
                    ("Riley", "Amazing, what time should we head out?"),
                    ("You", "I can drive if we leave Friday afternoon."),
                ],
            ),
            (
                "game-night",
                vec![
                    ("Sam", "Game night at mine this Saturday, **bring snacks**."),
                    ("Morgan", "I'll bring a board game or two."),
                    ("You", "Count me in!"),
                ],
            ),
        ] {
            self.samples.insert(
                room.into(),
                lines
                    .into_iter()
                    .enumerate()
                    .map(|(i, (author, body))| {
                        Arc::new(ChatMessage {
                            id: format!("{room}-{i}"),
                            item: format!("{room}-{i}"),
                            author: author.into(),
                            sender: author.into(),
                            formatted: has_markdown(body),
                            body: body.into(),
                            time: format!("19:{:02}", 20 + i),
                            own: author == "You",
                            can_edit: author == "You",
                            can_delete: author == "You",
                            ..sample_actions()
                        })
                    })
                    .collect(),
            );
        }
        self.select("general".into())
    }

    /// The preview's devices as listed for it; nothing else about voice is real.
    pub fn preview_devices(&mut self, devices: Result<voice::Devices, String>) {
        if !self.state.preview {
            return;
        }
        match devices {
            Ok(devices) => {
                self.state.voice.microphones = devices.microphones;
                self.state.voice.speakers = devices.speakers;
                self.state.voice.cameras = devices.cameras;
            }
            Err(error) => self.state.voice.error = Some(error),
        }
    }

    /// A preview call's starting state, keeping the devices listed and chosen so far.
    pub(super) fn preview_voice(&self) -> voice::State {
        let voice = &self.state.voice;
        voice::State {
            microphones: voice.microphones.clone(),
            speakers: voice.speakers.clone(),
            cameras: voice.cameras.clone(),
            microphone: voice.microphone.clone(),
            speaker: voice.speaker.clone(),
            camera: voice.camera.clone(),
            ..Default::default()
        }
    }
}

fn preview_server(id: &str, name: &str, channels: &[&str]) -> ChatServer {
    ChatServer {
        id: id.into(),
        name: name.into(),
        channels: channels.iter().map(|&channel| channel.into()).collect(),
        discord: false,
        muted: false,
        unavailable: false,
        icon: None,
        folder: None,
        hide_muted: false,
        community: false,
        pinned: Vec::new(),
        ..Default::default()
    }
}

fn preview_channel(id: &str, name: &str, members: u64, voice: bool) -> ChatRoom {
    ChatRoom {
        voice,
        ..preview_room(id, name, false, members)
    }
}

fn preview_direct(
    id: &str,
    name: &str,
    members: u64,
    presence: Option<chat::Presence>,
) -> ChatRoom {
    ChatRoom {
        presence,
        ..preview_room(id, name, true, members)
    }
}

pub(super) fn preview_room(id: &str, name: &str, direct: bool, members: u64) -> ChatRoom {
    ChatRoom {
        id: id.into(),
        network: Network::of(id),
        capabilities: Network::of(id).capabilities(),
        name: name.into(),
        direct,
        voice: false,
        encrypted: true,
        members,
        unread: 0,
        mentions: 0,
        muted: false,
        last_read: None,
        locked: false,
        join_locked: false,
        read_only: false,
        can_attach: true,
        can_embed_links: true,
        reacts: Reacts::Any,
        voice_limit: None,
        slowmode: 0,
        slowed: false,
        timed_out_until: None,
        category: String::new(),
        category_id: None,
        request: false,
        person: (direct && members <= 2).then(|| format!("@{id}:preview.local")),
        people: vec![],
        ringing: vec![],
        call_region: None,
        incoming: false,
        avatar: None,
        group_avatars: None,
        decoration: None,
        nameplate: None,
        style: None,
        upload_limit: 50 * 1024 * 1024,
        presence: None,
        activity: None,
        activities: Default::default(),
        parent: None,
        forum: false,
        mark: Default::default(),
        unlisted: false,
        tag: None,
        official: false,
        empty: false,
        preview: None,
        voice_started: None,
    }
}

/// Sample members whose names match the preview's messages.
pub(super) fn preview_members(room: &str) -> Vec<ChatMember> {
    use Role::{Admin, Member, Moderator};
    let people: &[(&str, Role)] = match room {
        "general" | "games" | "weekend" | "lounge" | "introductions" | "hangout-voice" => &[
            ("You", Admin),
            ("Sam", Moderator),
            ("Riley", Member),
            ("Morgan", Member),
        ],
        "music" => &[
            ("You", Admin),
            ("Sam", Moderator),
            ("Riley", Member),
            ("Morgan", Member),
            ("Casey", Member),
        ],
        "clips" => &[
            ("You", Admin),
            ("Sam", Moderator),
            ("Riley", Member),
            ("Morgan", Member),
            ("Ava", Member),
        ],
        "movie-night" => &[
            ("You", Admin),
            ("Sam", Moderator),
            ("Riley", Member),
            ("Morgan", Member),
            ("Jordan", Member),
        ],
        "announcements" | "looking-for-group" | "party-voice" => {
            &[("Riley", Admin), ("Sam", Member), ("You", Member)]
        }
        "strategy" | "squad-voice" => &[
            ("Riley", Admin),
            ("Sam", Member),
            ("You", Member),
            ("Lena", Member),
        ],
        "loot" => &[
            ("Riley", Admin),
            ("Sam", Member),
            ("You", Member),
            ("Owen", Member),
        ],
        "screenshots" => &[
            ("Riley", Admin),
            ("Sam", Member),
            ("You", Member),
            ("Finn", Member),
        ],
        "design-general" | "critique" => &[
            ("You", Admin),
            ("Morgan", Moderator),
            ("Riley", Member),
            ("Casey", Member),
            ("Jordan", Member),
        ],
        "inspiration" => &[
            ("You", Admin),
            ("Morgan", Moderator),
            ("Casey", Member),
            ("Jordan", Member),
            ("Ava", Member),
        ],
        "assets" | "studio-voice" => &[
            ("You", Admin),
            ("Morgan", Moderator),
            ("Casey", Member),
            ("Riley", Member),
        ],
        "book-general" => &[
            ("You", Admin),
            ("Priya", Moderator),
            ("Riley", Member),
            ("Mia", Member),
            ("Sam", Member),
        ],
        "currently-reading" => &[
            ("You", Admin),
            ("Priya", Moderator),
            ("Mia", Member),
            ("Riley", Member),
            ("Noah", Member),
        ],
        "recommendations" => &[
            ("You", Admin),
            ("Priya", Moderator),
            ("Mia", Member),
            ("Noah", Member),
            ("Lena", Member),
        ],
        "spoilers" => &[
            ("You", Admin),
            ("Priya", Moderator),
            ("Mia", Member),
            ("Noah", Member),
        ],
        "reading-room" => &[
            ("You", Admin),
            ("Priya", Moderator),
            ("Mia", Member),
            ("Riley", Member),
        ],
        "music-chat" => &[
            ("You", Admin),
            ("Taylor", Moderator),
            ("Casey", Member),
            ("Alex", Member),
            ("Morgan", Member),
        ],
        "now-playing" => &[
            ("You", Admin),
            ("Taylor", Moderator),
            ("Alex", Member),
            ("Casey", Member),
            ("Jordan", Member),
        ],
        "production" => &[
            ("You", Admin),
            ("Taylor", Moderator),
            ("Alex", Member),
            ("Casey", Member),
            ("Owen", Member),
        ],
        "sharing" | "listening-party" => &[
            ("You", Admin),
            ("Taylor", Moderator),
            ("Alex", Member),
            ("Casey", Member),
        ],
        "dev-general" => &[
            ("You", Admin),
            ("Jordan", Moderator),
            ("Quinn", Member),
            ("Sam", Member),
            ("Priya", Member),
        ],
        "rust" => &[
            ("You", Admin),
            ("Jordan", Moderator),
            ("Quinn", Member),
            ("Sam", Member),
            ("Noah", Member),
        ],
        "iced" => &[
            ("You", Admin),
            ("Jordan", Moderator),
            ("Quinn", Member),
            ("Sam", Member),
            ("Taylor", Member),
        ],
        "show-and-tell" => &[
            ("You", Admin),
            ("Jordan", Moderator),
            ("Quinn", Member),
            ("Ava", Member),
            ("Finn", Member),
        ],
        "pairing-voice" => &[
            ("You", Admin),
            ("Jordan", Moderator),
            ("Quinn", Member),
            ("Sam", Member),
        ],
        "sam" => &[("Sam", Member), ("You", Member)],
        "riley" => &[("Riley", Member), ("You", Member)],
        "morgan" => &[("Morgan", Member), ("You", Member)],
        "casey" => &[("Casey", Member), ("You", Member)],
        "jordan" => &[("Jordan", Member), ("You", Member)],
        "taylor" => &[("Taylor", Member), ("You", Member)],
        "alex" => &[("Alex", Member), ("You", Member)],
        "priya" => &[("Priya", Member), ("You", Member)],
        "noah" => &[("Noah", Member), ("You", Member)],
        "mia" => &[("Mia", Member), ("You", Member)],
        "party" => &[("Riley", Member), ("Sam", Member), ("You", Member)],
        "book-club" => &[
            ("Priya", Member),
            ("Mia", Member),
            ("Riley", Member),
            ("You", Member),
        ],
        "weekend-trip" => &[("Sam", Member), ("Riley", Member), ("You", Member)],
        "game-night" => &[
            ("Sam", Member),
            ("Riley", Member),
            ("Morgan", Member),
            ("You", Member),
        ],
        _ => &[
            ("You", Admin),
            ("Sam", Moderator),
            ("Riley", Member),
            ("Morgan", Member),
        ],
    };
    let mut members: Vec<_> = people
        .iter()
        .map(|&(name, role)| ChatMember {
            bot: false,
            id: format!("@{}:preview.local", name.to_lowercase()),
            name: name.into(),
            username: None,
            role,
            avatar: None,
            decoration: None,
            nameplate: None,
            style: None,
            group: None,
            presence: None,
            color: None,
            activity: None,
            activities: Default::default(),
            roles: Default::default(),
            timed_out_until: None,
            tag: None,
            group_icon: None,
            role_icon: None,
            boosting_since: None,
            color_end: None,
        })
        .collect();
    chat::sort_members(&mut members);
    members
}

/// Preview messages support every local action; sent ones are also editable.
pub(super) fn sample_actions() -> ChatMessage {
    ChatMessage {
        can_reply: true,
        can_edit: true,
        can_delete: true,
        can_react: true,
        can_forward: true,
        can_pin: true,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_preview_dataset_is_complete_and_consistent() {
        let mut app = Application::default();
        app.dispatch(Action::Preview);
        let state = &app.state;

        assert_eq!(state.servers.len(), 6);
        let servers: Vec<_> = state
            .servers
            .iter()
            .map(|server| server.id.as_str())
            .collect();
        assert_eq!(
            servers,
            ["friends", "coop", "design", "books", "music", "dev"]
        );

        let mut ids = HashSet::new();
        for room in &state.rooms {
            assert!(ids.insert(room.id.clone()), "duplicate room id {}", room.id);
            let members = preview_members(&room.id);
            assert_eq!(
                members.len() as u64,
                room.members,
                "member count for {}",
                room.id
            );
            if members.iter().any(|member| member.role == Role::Admin) {
                assert_eq!(
                    members[0].role,
                    Role::Admin,
                    "admin listed first for {}",
                    room.id
                );
            }
            let sample = app.samples.get(&room.id).expect("samples");
            assert!(
                (2..=6).contains(&sample.len()),
                "2 to 6 messages for {}, got {}",
                room.id,
                sample.len()
            );
            let names: HashSet<_> = members.iter().map(|member| member.name.as_str()).collect();
            for message in sample {
                assert!(
                    names.contains(message.author.as_str()),
                    "{} author {} is not a member",
                    room.id,
                    message.author
                );
            }
        }
        for server in &state.servers {
            for channel in &server.channels {
                assert!(
                    state
                        .rooms
                        .iter()
                        .any(|room| &room.id == channel && !room.direct),
                    "channel {channel} of {} has a room",
                    server.id
                );
            }
        }
        assert_eq!(state.selected.as_deref(), Some("general"));
        assert_eq!(state.selected_room().unwrap().members, 4);

        assert_eq!(state.friends.len(), 16);
        for name in [
            "Sam", "Riley", "Morgan", "Casey", "Jordan", "Taylor", "Alex", "Priya", "Noah", "Mia",
            "Lena", "Owen", "Ava", "Finn", "Zoe", "Quinn",
        ] {
            let id = format!("@{}:preview.local", name.to_lowercase());
            assert!(
                state
                    .friends
                    .iter()
                    .any(|friend| friend.id == id && friend.name == name),
                "friend {name} is listed"
            );
        }
        assert!(
            state
                .friends
                .iter()
                .any(|friend| friend.presence == Some(chat::Presence::Online))
        );
        assert!(
            state
                .friends
                .iter()
                .any(|friend| friend.presence == Some(chat::Presence::Idle))
        );
        assert!(
            state
                .friends
                .iter()
                .any(|friend| friend.presence == Some(chat::Presence::DoNotDisturb))
        );
        assert!(
            state
                .friends
                .iter()
                .any(|friend| friend.presence == Some(chat::Presence::Offline))
        );
        assert!(state.friends.iter().any(|friend| friend.activity.is_some()));

        assert_eq!(state.friend_requests.len(), 3);
        let incoming: Vec<_> = state
            .friend_requests
            .iter()
            .filter(|request| request.incoming)
            .map(|request| request.name.as_str())
            .collect();
        assert_eq!(incoming, ["Ivy", "Leo"]);
        assert!(state.friend_requests.iter().all(|request| !request.spam));
        assert!(
            state
                .friend_requests
                .iter()
                .any(|request| !request.incoming && request.name == "Nina")
        );
    }
}
