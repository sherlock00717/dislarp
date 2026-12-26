//! The composer: drafts, replies and edits, mentions, files and sending.

use super::*;

impl Application {
    pub(super) fn edit_last(&mut self) -> Vec<Effect> {
        // Up in an empty option of a command being written, or in the `/`
        // picker, is the command's.
        if self.state.command_draft().is_some() || self.state.slash_query().is_some() {
            return vec![];
        }
        let last = self
            .state
            .messages
            .iter()
            .rev()
            .find(|message| message.own && message.can_edit && !message.deleted)
            .map(|message| message.item.clone());
        match last {
            Some(item) => self.dispatch(Action::Edit(item)),
            None => vec![],
        }
    }

    pub(super) fn mention_query(&mut self, query: Option<(char, String)>) -> Vec<Effect> {
        self.state.mention_query.clone_from(&query);
        // Discord servers list only some members; ask for the rest by name.
        let (Some(room), Some(('@', query))) = (self.state.selected.clone(), query) else {
            return vec![];
        };
        let in_server =
            discord::parse_room(&room).is_some_and(|(guild, _)| guild != discord::DM_GUILD);
        if self.state.preview
            || !in_server
            || query.is_empty()
            || self
                .state
                .mention_suggestions()
                .iter()
                .filter(|candidate| !candidate.group)
                .count()
                >= MENTION_SUGGESTIONS
            || !self.searched.insert(query.to_lowercase())
        {
            return vec![];
        }
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::SearchMembers { room, query },
        ))]
    }

    pub(super) fn set_draft(&mut self, body: String) -> Vec<Effect> {
        let Some(id) = self.state.selected.clone() else {
            return vec![];
        };
        // `/` opens the app command picker; with a command being written,
        // the text is its focused option's. See application/slash.rs.
        match self.slash_draft(&id, &body) {
            Some(mut effects) if self.state.command_draft().is_none() => {
                effects.extend(self.set_draft_in(id, body));
                effects
            }
            Some(effects) => effects,
            None => self.set_draft_in(id, body),
        }
    }

    /// Changes the draft of a room on screen: the selected one, or the
    /// thread beside it.
    pub(super) fn set_draft_in(&mut self, id: String, body: String) -> Vec<Effect> {
        if self
            .state
            .drafts
            .get(&id)
            .map_or(body.is_empty(), |draft| draft == &body)
        {
            return vec![];
        }
        self.state.drafts.insert(id.clone(), body.clone());
        if self.state.preview {
            vec![]
        } else {
            let typing = !body.trim().is_empty();
            vec![
                Effect::Backend(Command::Typing {
                    room: id.clone(),
                    typing,
                }),
                Effect::Backend(Command::SaveDraft { room: id, body }),
            ]
        }
    }

    pub(super) fn reply(&mut self, item: String) -> Vec<Effect> {
        let (Some(id), Some(message)) = (
            self.state.room_of(&item).cloned(),
            self.state.message(&item),
        ) else {
            return vec![];
        };
        if !message.can_reply || !self.state.can_write_in(&id) {
            return vec![];
        }
        let (body, emoji) = chat::reply_snippet(&message.body, message.emoji.clone());
        let reply = Compose::Reply {
            item,
            author: message.author.clone(),
            body,
            emoji,
            ping: self.state.reply_ping,
        };
        self.state.compose.insert(id, reply);
        vec![]
    }

    /// Opens a message of this account's for editing in place, in a field of
    /// its own: the room's draft and any reply stay as they are.
    pub(super) fn begin_edit(&mut self, item: String) -> Vec<Effect> {
        let (Some(room), Some(message)) = (
            self.state.room_of(&item).cloned(),
            self.state.message(&item),
        ) else {
            return vec![];
        };
        if !message.can_edit || !self.state.can_write_in(&room) {
            return vec![];
        }
        let text = mention::as_typed(&message.body, &message.mentions);
        self.state.edit = Some(Editing {
            room,
            item,
            original: text.clone(),
            text,
        });
        vec![]
    }

    pub(super) fn set_edit_text(&mut self, text: String) -> Vec<Effect> {
        if let Some(edit) = &mut self.state.edit {
            edit.text = text;
        }
        vec![]
    }

    /// Closes the edit, and the question about deleting its message if that
    /// was asked.
    pub(super) fn cancel_edit(&mut self) -> Vec<Effect> {
        if let Some(edit) = self.state.edit.take()
            && self.state.confirm_delete.as_ref() == Some(&edit.item)
        {
            self.state.confirm_delete = None;
        }
        vec![]
    }

    /// Saves the edit. Text that didn't change closes it without asking
    /// Discord; no text at all asks whether to delete the message, unless
    /// files stay on it, which an empty text may be left with.
    pub(super) fn save_edit(&mut self) -> Vec<Effect> {
        let Some(edit) = self.state.edit.clone() else {
            return vec![];
        };
        if self.state.sending.is_some() || !self.state.can_write_in(&edit.room) {
            return vec![];
        }
        if edit.text.trim() == edit.original.trim() {
            self.state.edit = None;
            return vec![];
        }
        if edit.text.trim().is_empty()
            && !self
                .state
                .message(&edit.item)
                .is_some_and(|message| !message.attachments.is_empty())
        {
            return self.request_delete(edit.item);
        }
        // People the message mentioned stay mentioned, even if they're no
        // longer among those to suggest (they left, or were never listed);
        // otherwise their `@Name` would go back as plain text.
        let kept: Vec<Candidate> = self
            .state
            .message(&edit.item)
            .filter(|_| Network::of(&edit.room) == Network::Discord)
            .map(|message| unambiguous(message.mentions.iter().filter_map(kept_mention).collect()))
            .unwrap_or_default();
        let body = self.outgoing_body(&edit.room, &edit.text, kept);
        if body.len() > chat::MAX_MESSAGE_BYTES {
            self.state.notice = Some("Keep messages under 16 KB.".into());
            return vec![];
        }
        if self.state.preview {
            self.update_sample(&edit.room, &edit.item, |message| {
                message.body.clone_from(&body);
                message.formatted = has_markdown(&body);
                message.edited = true;
            });
            self.state.edit = None;
            return vec![];
        }
        self.state.sending = Some(edit.room.clone());
        self.state.notice = None;
        self.state.mention_query = None;
        vec![Effect::Backend(Command::Edit {
            room: edit.room,
            item: edit.item,
            body,
        })]
    }

    /// What a message carries on the wire for text as typed in a room: links
    /// without tracking, mentions and custom emoji written as Discord has them.
    /// `kept` are mentioned too, after the room's own candidates, so a name
    /// both know goes to the room's.
    fn outgoing_body(&self, room: &str, text: &str, kept: Vec<Candidate>) -> String {
        let text = if self.state.strip_tracking {
            crate::links::without_tracking(text)
        } else {
            std::borrow::Cow::Borrowed(text)
        };
        if self.state.preview {
            return text.into_owned();
        }
        let mut candidates = self.state.mention_candidates();
        candidates.extend(kept);
        let wired = mention::wire(&text, &candidates);
        if Network::of(room) == Network::Discord {
            let usable: Vec<chat::CustomEmoji> = self
                .usable_emoji()
                .into_iter()
                .flat_map(|set| set.emoji)
                .collect();
            let wired = chat::wire_emoji(&wired, &usable);
            if crate::plugins::fake_nitro::enabled() {
                // FakeNitro rewrites emoji this account cannot send without
                // Nitro into media links; the sendable set is computed with
                // the real plan, never the plugin's own spoof.
                let sendable = self.sendable_emoji_ids(room);
                crate::plugins::fake_nitro::rewrite_emoji(&wired, &sendable)
            } else {
                wired
            }
        } else {
            wired
        }
    }

    /// The ids of custom emoji this account can send as `:name:`/tokens in
    /// `room` *without* FakeNitro: its own server's static emoji, animated
    /// ones only with real Nitro, and another server's with Nitro and Use
    /// External Emojis. Used as FakeNitro's sendable set for link rewriting.
    fn sendable_emoji_ids(&self, room: &str) -> Vec<String> {
        #[cfg(feature = "discord")]
        if let Some(snapshot) = &self.discord {
            let here = discord::parse_room(room).map(|(guild, _)| guild);
            let premium = snapshot
                .account
                .as_ref()
                .is_some_and(|account| account.premium_type > 0);
            let external = premium
                && self.may_use_external_in(Some(room), chat::Permission::UseExternalEmojis);
            return snapshot
                .servers
                .iter()
                .flat_map(|server| {
                    let ours = Some(server.id.as_str()) == here;
                    server
                        .emojis
                        .iter()
                        .filter(move |emoji| {
                            emoji.available
                                && if ours {
                                    premium || !emoji.animated
                                } else {
                                    external
                                }
                        })
                        .map(|emoji| emoji.id.clone())
                })
                .collect();
        }
        let _ = room;
        Vec::new()
    }

    pub(super) fn unstage(&mut self, index: usize) -> Vec<Effect> {
        match self.state.selected.clone() {
            Some(id) => self.unstage_in(id, index),
            None => vec![],
        }
    }

    /// Takes the file at `index` out of a room's next message.
    pub(super) fn unstage_in(&mut self, room: String, index: usize) -> Vec<Effect> {
        if let Some(staged) = self.state.staged.get_mut(&room)
            && index < staged.len()
        {
            staged.remove(index);
        }
        vec![]
    }

    pub(super) fn toggle_spoiler(&mut self, index: usize) -> Vec<Effect> {
        match self.state.selected.clone() {
            Some(id) => self.toggle_spoiler_in(id, index),
            None => vec![],
        }
    }

    /// Marks the file at `index` of a room's next message as a spoiler, or
    /// not, where the room has them.
    pub(super) fn toggle_spoiler_in(&mut self, room: String, index: usize) -> Vec<Effect> {
        let spoilers = self
            .state
            .rooms
            .iter()
            .find(|listed| listed.id == room)
            .is_some_and(|listed| listed.capabilities.spoilers);
        if spoilers
            && let Some(file) = self
                .state
                .staged
                .get_mut(&room)
                .and_then(|staged| staged.get_mut(index))
        {
            file.spoiler = !file.spoiler;
        }
        vec![]
    }

    /// Whether `room`'s slowmode still holds this account's next message,
    /// as Discord's client checks before sending: the message isn't sent,
    /// the draft stays, and the strip's countdown flashes.
    pub(super) fn slowmode_holds(&mut self, room: &str) -> bool {
        let held = self.state.slowmode_wait(room, crate::clock::now_ms()) > 0;
        if held {
            self.state.slowmode_held += 1;
        }
        held
    }

    /// A message of this account's went in `room`: where it waits out a
    /// slowmode, the wait starts, as Discord's client starts it.
    pub(super) fn slowmode_starts(&mut self, room: &str) {
        let slowmode = self
            .state
            .rooms
            .iter()
            .find(|listed| listed.id == room && listed.slowed)
            .map_or(0, |listed| listed.slowmode);
        if slowmode > 0 {
            let until =
                crate::clock::now_ms() + u64::from(slowmode) * 1000 + super::SLOWMODE_MARGIN_MS;
            self.state.slowmode_until.insert(room.to_owned(), until);
        }
    }

    pub(super) fn send(&mut self) -> Vec<Effect> {
        match self.state.selected.clone() {
            Some(id) if self.state.command_draft().is_some() => self.run_written_command(&id),
            // Until the room's commands come, `/` and what follows may be one
            // of them: it isn't sent as a message.
            Some(id)
                if self.state.slash_query().is_some() && self.state.app_commands.loading(&id) =>
            {
                vec![]
            }
            Some(id) => self.send_in(id),
            None => vec![],
        }
    }

    /// Sends `text` in a room as its composer would, leaving what the
    /// composer holds as it was.
    pub(super) fn send_text_in(&mut self, room: String, text: String) -> Vec<Effect> {
        let draft = self.state.drafts.insert(room.clone(), text);
        let compose = self.state.compose.remove(&room);
        let staged = self.state.staged.remove(&room);
        let effects = self.send_in(room.clone());
        match draft {
            Some(draft) => self.state.drafts.insert(room.clone(), draft),
            None => self.state.drafts.remove(&room),
        };
        if let Some(compose) = compose {
            self.state.compose.insert(room.clone(), compose);
        }
        if let Some(staged) = staged {
            self.state.staged.insert(room, staged);
        }
        effects
    }

    /// Sends what the composer of a room on screen holds: the selected
    /// room's, or the thread's beside it.
    pub(super) fn send_in(&mut self, id: String) -> Vec<Effect> {
        if !self.state.can_send_in(&id) || self.slowmode_holds(&id) {
            return vec![];
        }
        let draft = self.state.drafts.get(&id).cloned().unwrap_or_default();
        let compose = self.state.compose.get(&id).cloned();
        // Discord's `@silent` at the start sends a message that notifies
        // nobody; Matrix has no such thing. An edit can't change it.
        let silent_text = draft
            .strip_prefix("@silent")
            .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
            .filter(|_| Network::of(&id) == Network::Discord);
        let silent = silent_text.is_some();
        let text = silent_text.map_or(draft.as_str(), str::trim_start);
        let body = self.outgoing_body(&id, text, Vec::new());
        if body.len() > chat::MAX_MESSAGE_BYTES {
            self.state.notice = Some("Keep messages under 16 KB.".into());
            return vec![];
        }
        if self.state.preview {
            let item = uuid::Uuid::new_v4().to_string();
            let messages = self.samples.entry(id.clone()).or_default();
            messages.push(Arc::new(ChatMessage {
                id: item.clone(),
                item,
                author: "You".into(),
                sender: "You".into(),
                formatted: has_markdown(&body),
                body,
                time: "Local preview".into(),
                own: true,
                reply: match compose {
                    Some(Compose::Reply {
                        item,
                        author,
                        body,
                        emoji,
                        ..
                    }) => Some(Reply {
                        author,
                        avatar: self
                            .state
                            .message(&item)
                            .and_then(|original| original.avatar.clone()),
                        color: self
                            .state
                            .message(&item)
                            .and_then(|original| original.color),
                        tag: self
                            .state
                            .message(&item)
                            .and_then(|original| original.tag.clone()),
                        body,
                        emoji,
                        item: Some(item),
                    }),
                    _ => None,
                },
                ..sample_actions()
            }));
            self.state.messages = Arc::new(messages.clone());
            self.state.drafts.remove(&id);
            self.state.compose.remove(&id);
            return vec![];
        }
        // FakeNitro content that needs embeds is held back in a channel
        // without Embed Links until sending the same body again confirms it.
        let has_embed = self
            .state
            .rooms
            .iter()
            .find(|listed| listed.id == id)
            .map(|listed| listed.can_embed_links)
            .unwrap_or(true);
        if super::stickers::confirm_embed_send(
            &mut self.state.stickers.pending_embed_send,
            &id,
            &body,
            has_embed,
        ) == super::stickers::EmbedGate::Confirm
        {
            self.state.notice = Some(crate::plugins::fake_nitro::EMBED_CONFIRM_NOTICE.into());
            return vec![];
        }
        let files: Vec<chat::OutgoingFile> = self
            .state
            .staged
            .get(&id)
            .into_iter()
            .flatten()
            .map(|file| chat::OutgoingFile {
                path: file.path.clone(),
                spoiler: file.spoiler,
            })
            .collect();
        if !files.is_empty()
            && !self
                .state
                .rooms
                .iter()
                .any(|room| room.id == id && room.can_attach)
        {
            self.state.notice = Some("You don't have permission to attach files here.".into());
            return vec![];
        }
        self.state.sending = Some(id.clone());
        self.state.notice = None;
        self.state.mention_query = None;
        self.sent_draft = Some(draft);
        self.sent_files = files.iter().map(|file| file.path.clone()).collect();
        // A message goes after the newest, which show again for it.
        let mut effects = if self.state.selected.as_ref() == Some(&id) {
            self.jump_to_present()
        } else {
            vec![]
        };
        effects.push(Effect::Backend(Command::Send {
            room: id,
            body,
            options: chat::SendOptions {
                quiet_reply: matches!(compose, Some(Compose::Reply { ping: false, .. })),
                silent,
            },
            reply: match compose {
                Some(Compose::Reply { item, .. }) => Some(item),
                _ => None,
            },
            files,
        }));
        effects
    }

    /// Sends a recorded voice message in the selected Discord conversation.
    /// Refuses visibly when the plugin is off, the room can't take
    /// attachments or voice messages, the recording is too short or long, or
    /// another send is still under way.
    pub(super) fn send_voice(&mut self, samples: Vec<f32>) -> Vec<Effect> {
        if !crate::voice_messages::enabled() {
            self.state.notice = Some("Enable the Voice Messages plugin first.".into());
            return vec![];
        }
        let Some(id) = self.state.selected.clone() else {
            self.state.notice =
                Some("Choose a Discord conversation to send a voice message.".into());
            return vec![];
        };
        if Network::of(&id) != Network::Discord {
            self.state.notice =
                Some("Voice messages can be sent in Discord conversations only.".into());
            return vec![];
        }
        if !self.state.can_write_in(&id) || self.state.sending.is_some() {
            self.state.notice = Some("You can't send a voice message here right now.".into());
            return vec![];
        }
        if !self
            .state
            .rooms
            .iter()
            .any(|room| room.id == id && room.can_attach)
        {
            self.state.notice = Some("You don't have permission to attach files here.".into());
            return vec![];
        }
        if !self.can_send_voice_in(&id) {
            self.state.notice = Some("You can't send a voice message here right now.".into());
            return vec![];
        }
        if self.slowmode_holds(&id) {
            return vec![];
        }
        let prepared = match crate::voice_messages::prepare(&samples) {
            Ok(prepared) => prepared,
            Err(error) => {
                self.state.notice = Some(error);
                return vec![];
            }
        };
        self.state.notice = None;
        if self.state.preview {
            let item = uuid::Uuid::new_v4().to_string();
            let messages = self.samples.entry(id.clone()).or_default();
            messages.push(Arc::new(ChatMessage {
                id: item.clone(),
                item,
                author: "You".into(),
                sender: "You".into(),
                own: true,
                voice: Some(chat::VoiceMessage {
                    duration_ms: prepared.duration_ms,
                    waveform: prepared.waveform.clone().into(),
                }),
                attachments: vec![chat::Attachment {
                    name: "voice-message.ogg".into(),
                    size: Some(prepared.ogg.len() as u64),
                    image: false,
                    dimensions: None,
                    preview: None,
                    preview_failed: false,
                    placement: chat::Placement::Message,
                    spoiler: false,
                    video: false,
                    audio: true,
                    gif: None,
                    url: None,
                    description: None,
                    fake: false,
                }],
                ..sample_actions()
            }));
            self.state.messages = Arc::new(messages.clone());
            return vec![];
        }
        self.state.sending = Some(id.clone());
        let mut effects = if self.state.selected.as_ref() == Some(&id) {
            self.jump_to_present()
        } else {
            vec![]
        };
        effects.push(Effect::Backend(Command::SendVoice {
            room: id.clone(),
            ogg: prepared.ogg,
            duration_ms: prepared.duration_ms,
            waveform: prepared.waveform,
            silent: false,
            reply: match self.state.compose.get(&id) {
                Some(Compose::Reply { item, .. }) => Some(item.clone()),
                _ => None,
            },
        }));
        effects
    }

    /// Sends an audio file chosen on disk as a voice message, preparing it
    /// the way the composer shows it: an Ogg/Opus is used as it is, a WebM
    /// Opus is remuxed, and other audio is kept with a warning it won't play
    /// on iOS. Same room, permission and slowmode checks as a recording.
    pub(super) fn send_voice_file(&mut self, path: PathBuf) -> Vec<Effect> {
        if !crate::voice_messages::enabled() {
            self.state.notice = Some("Enable the Voice Messages plugin first.".into());
            return vec![];
        }
        let Some(id) = self.state.selected.clone() else {
            self.state.notice =
                Some("Choose a Discord conversation to send a voice message.".into());
            return vec![];
        };
        if Network::of(&id) != Network::Discord {
            self.state.notice =
                Some("Voice messages can be sent in Discord conversations only.".into());
            return vec![];
        }
        if !self.state.can_write_in(&id) || self.state.sending.is_some() {
            self.state.notice = Some("You can't send a voice message here right now.".into());
            return vec![];
        }
        if !self
            .state
            .rooms
            .iter()
            .any(|room| room.id == id && room.can_attach)
        {
            self.state.notice = Some("You don't have permission to attach files here.".into());
            return vec![];
        }
        if !self.can_send_voice_in(&id) {
            self.state.notice = Some("You can't send a voice message here right now.".into());
            return vec![];
        }
        if self.slowmode_holds(&id) {
            return vec![];
        }
        let prepared = match crate::voice_messages::prepare_upload(&path) {
            Ok(prepared) => prepared,
            Err(error) => {
                self.state.notice = Some(error);
                return vec![];
            }
        };
        self.state.notice = None;
        if self.state.preview {
            let item = uuid::Uuid::new_v4().to_string();
            let messages = self.samples.entry(id.clone()).or_default();
            messages.push(Arc::new(ChatMessage {
                id: item.clone(),
                item,
                author: "You".into(),
                sender: "You".into(),
                own: true,
                voice: Some(chat::VoiceMessage {
                    duration_ms: prepared.duration_ms,
                    waveform: prepared.waveform.clone().into(),
                }),
                attachments: vec![chat::Attachment {
                    name: "voice-message.ogg".into(),
                    size: Some(prepared.ogg.len() as u64),
                    image: false,
                    dimensions: None,
                    preview: None,
                    preview_failed: false,
                    placement: chat::Placement::Message,
                    spoiler: false,
                    video: false,
                    audio: true,
                    gif: None,
                    url: None,
                    description: None,
                    fake: false,
                }],
                ..sample_actions()
            }));
            self.state.messages = Arc::new(messages.clone());
            return vec![];
        }
        self.state.sending = Some(id.clone());
        let mut effects = if self.state.selected.as_ref() == Some(&id) {
            self.jump_to_present()
        } else {
            vec![]
        };
        effects.push(Effect::Backend(Command::SendVoice {
            room: id.clone(),
            ogg: prepared.ogg,
            duration_ms: prepared.duration_ms,
            waveform: prepared.waveform,
            silent: false,
            reply: match self.state.compose.get(&id) {
                Some(Compose::Reply { item, .. }) => Some(item.clone()),
                _ => None,
            },
        }));
        effects
    }

    /// Whether this account may send a voice message in `id`: a Discord
    /// room it can write in, where a DM needs no Send Voice Messages
    /// permission and a channel needs that permission besides attaching
    /// files, matching Discord's own requirements for the feature.
    fn can_send_voice_in(&self, id: &str) -> bool {
        self.state.can_write_in(id)
            && self
                .state
                .rooms
                .iter()
                .find(|room| room.id == id)
                .is_some_and(|room| {
                    room.can_attach
                        && (room.direct || self.may(id, chat::Permission::SendVoiceMessages))
                })
    }

    /// Adds files to the selected room's next message, saying why any can't go.
    pub(super) fn stage(&mut self, paths: Vec<PathBuf>) {
        // Checked here rather than with can_attach, which a full message also
        // turns off, so a paste that can't be added says why.
        if !self.state.can_write()
            || !self
                .state
                .selected_room()
                .is_some_and(|room| room.can_attach)
            || self.state.preview
            || paths.is_empty()
        {
            return;
        }
        // A forum's files go with a post, whose form they open, as Discord's
        // client opens it for files dropped on a forum.
        if self.state.forum().is_some() {
            if self.state.new_post().is_some_and(|post| post.posting) {
                return;
            }
            self.open_new_post();
            if self.state.new_post().is_none() {
                return;
            }
        }
        if let Some(id) = self.state.selected.clone() {
            self.stage_in(id, paths);
        }
    }

    /// Adds files to the thread beside's next message, saying why any can't go.
    pub(super) fn stage_aside(&mut self, paths: Vec<PathBuf>) {
        let Some(id) = self.state.aside.as_ref().map(|aside| aside.room.clone()) else {
            return;
        };
        if !self.state.can_write_in(&id)
            || !self.state.aside_room().is_some_and(|room| room.can_attach)
            || self.state.preview
            || paths.is_empty()
        {
            return;
        }
        self.stage_in(id, paths);
    }

    /// Adds files to a room's next message, up to as many and as large as
    /// it takes, saying why any can't go.
    fn stage_in(&mut self, id: String, paths: Vec<PathBuf>) {
        let Some(limit) = self
            .state
            .rooms
            .iter()
            .find(|room| room.id == id)
            .map(|room| room.upload_limit)
        else {
            return;
        };
        let staged = self.state.staged.entry(id).or_default();
        self.state.notice = stage_files(staged, paths, limit);
    }

    /// Leave reply mode.
    pub(super) fn finish_compose(&mut self, room: &str) {
        self.state.compose.remove(room);
    }

    /// Whether this account may use Discord's Nitro stream quality (1080p60,
    /// 1440p, source and the higher-quality encoder preset), honoring
    /// FakeNitro's Stream Quality Bypass when the plugin is on. The account's
    /// real plan is [`Application::discord_premium_type`], never the spoof.
    pub fn stream_quality_allowed(&self) -> bool {
        let nitro = self.discord_premium_type() > 0;
        crate::plugins::fake_nitro::stream_quality_allowed(nitro)
    }

    /// Whether this account may upload video in high quality, which
    /// FakeNitro's Stream Quality Bypass also allows.
    pub fn high_video_quality_allowed(&self) -> bool {
        self.stream_quality_allowed()
    }
}

#[cfg(test)]
mod tests {
    use super::super::stickers::{EmbedGate, PendingEmbedSend, confirm_embed_send};
    use crate::plugins::fake_nitro;

    fn fake_lock() -> std::sync::MutexGuard<'static, ()> {
        let guard = fake_nitro::FAKE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        fake_nitro::set_fake_nitro(false);
        fake_nitro::set(fake_nitro::Settings::default());
        guard
    }

    #[test]
    fn embed_gate_records_pending_and_accepts_second_send_as_confirmation() {
        let _guard = fake_lock();
        fake_nitro::set_fake_nitro(true);
        let body = "[wave](https://media.discordapp.net/stickers/1.png?size=160)";
        let mut pending: Option<PendingEmbedSend> = None;
        // No Embed Links: first send records pending and waits.
        assert_eq!(
            confirm_embed_send(&mut pending, "room", body, false),
            EmbedGate::Confirm
        );
        assert_eq!(
            pending,
            Some(PendingEmbedSend {
                room: "room".into(),
                body: body.into(),
            })
        );
        // Same body again confirms and clears the pending state.
        assert_eq!(
            confirm_embed_send(&mut pending, "room", body, false),
            EmbedGate::Send
        );
        assert_eq!(pending, None);
        // A channel with Embed Links never asks.
        assert_eq!(
            confirm_embed_send(&mut pending, "room", body, true),
            EmbedGate::Send
        );
        // The setting turns the confirmation off.
        fake_nitro::set(fake_nitro::Settings {
            disable_embed_permission_check: true,
            ..Default::default()
        });
        assert_eq!(
            confirm_embed_send(&mut pending, "room", body, false),
            EmbedGate::Send
        );
        fake_nitro::set(fake_nitro::Settings::default());
        // Ordinary messages never trigger the gate.
        assert_eq!(
            confirm_embed_send(&mut pending, "room", "hello", false),
            EmbedGate::Send
        );
        fake_nitro::set_fake_nitro(false);
    }

    #[test]
    fn embed_gate_holds_composer_send_once_without_embed_links() {
        use crate::application::preview::preview_room;
        use crate::chat::Command;
        let _guard = fake_lock();
        fake_nitro::set_fake_nitro(true);
        let mut app = crate::application::Application::default();
        let mut room = preview_room("discord:10:21", "general", false, 3);
        room.can_embed_links = false;
        app.state.rooms.push(std::sync::Arc::new(room));
        app.state.selected = Some("discord:10:21".into());
        app.state.room_ready = true;
        app.state.discord_online = true;
        app.state.drafts.insert(
            "discord:10:21".into(),
            "hi https://media.discordapp.net/emojis/9.gif?size=48".into(),
        );
        // First send is held back with the confirm notice, no backend command.
        let held = app.send();
        assert!(
            !held
                .iter()
                .any(|effect| matches!(effect, crate::application::Effect::Backend(_)))
        );
        assert_eq!(
            app.state.notice.as_deref(),
            Some(fake_nitro::EMBED_CONFIRM_NOTICE)
        );
        assert!(app.pending_embed_send().is_some());
        // Sending the same body again confirms and goes out.
        let sent = app.send();
        assert!(sent.iter().any(|effect| matches!(
            effect,
            crate::application::Effect::Backend(Command::Send { room, .. }) if room == "discord:10:21"
        )));
        assert!(app.pending_embed_send().is_none());
        // Disabling the check sends immediately even without Embed Links.
        app.state.sending = None;
        app.state.drafts.insert(
            "discord:10:21".into(),
            "again https://media.discordapp.net/emojis/9.gif?size=48".into(),
        );
        fake_nitro::set(fake_nitro::Settings {
            disable_embed_permission_check: true,
            ..Default::default()
        });
        let direct = app.send();
        assert!(direct.iter().any(|effect| matches!(
            effect,
            crate::application::Effect::Backend(Command::Send { .. })
        )));
        assert!(fake_nitro::settings().disable_embed_permission_check);
        fake_nitro::set_fake_nitro(false);
    }

    #[test]
    fn stream_quality_uses_real_plan_and_fake_nitro_bypass() {
        let _guard = fake_lock();
        let app = crate::application::Application::default();
        assert!(!app.stream_quality_allowed());
        assert!(!app.high_video_quality_allowed());
        fake_nitro::set_fake_nitro(true);
        assert!(app.stream_quality_allowed());
        assert!(app.high_video_quality_allowed());
        fake_nitro::set(fake_nitro::Settings {
            enable_stream_quality_bypass: false,
            ..Default::default()
        });
        assert!(!app.stream_quality_allowed());
        fake_nitro::set_fake_nitro(false);
        fake_nitro::set(fake_nitro::Settings::default());
    }
}

/// Preview messages render as Markdown when they contain its punctuation.
pub(super) fn has_markdown(body: &str) -> bool {
    body.contains(['*', '_', '`', '~', '['])
}

/// Adds files to a message's, up to as many and as large as it takes:
/// why any couldn't go, if any couldn't.
pub(super) fn stage_files(
    staged: &mut Vec<chat::Staged>,
    paths: Vec<PathBuf>,
    limit: u64,
) -> Option<String> {
    let mut problem = None;
    for path in paths {
        if staged.len() >= chat::MAX_FILES {
            problem = Some(format!(
                "A message carries up to {} files.",
                chat::MAX_FILES
            ));
            break;
        }
        match chat::Staged::read(path, limit) {
            Ok(file) => staged.push(file),
            Err(error) => problem = problem.or(Some(error)),
        }
    }
    problem
}

/// A person an edited Discord message mentioned, as a candidate the edit's
/// text can name again: `@Name` goes back as `<@id>`.
fn kept_mention(mentioned: &mention::Mentioned) -> Option<Candidate> {
    let mention::Target::User(id) = &mentioned.target else {
        return None;
    };
    let name = mentioned.text.strip_prefix('@')?;
    if name.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(Candidate {
        name: name.to_owned(),
        username: None,
        mention: format!("<@{id}>"),
        avatar: None,
        color: None,
        group: false,
        channel: false,
        voice: false,
    })
}

/// `kept` without the names two different people share (ignoring case),
/// such as two unknown people both shown as `@Discord user`: which of them
/// the text means can't be told, so such a name stays plain text rather than
/// mentioning the wrong one.
fn unambiguous(kept: Vec<Candidate>) -> Vec<Candidate> {
    let shared = |candidate: &Candidate| {
        kept.iter().any(|other| {
            other.mention != candidate.mention && other.name.eq_ignore_ascii_case(&candidate.name)
        })
    };
    let keep: Vec<bool> = kept.iter().map(|candidate| !shared(candidate)).collect();
    kept.into_iter()
        .zip(keep)
        .filter_map(|(candidate, keep)| keep.then_some(candidate))
        .collect()
}
