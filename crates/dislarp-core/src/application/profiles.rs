//! Profile cards, the profile beside a DM, and role cards.

use super::*;
use crate::chat::{ProfileWidget, Wishlist};

impl Application {
    /// Shows someone in the open conversation, or else a Discord friend.
    pub(super) fn show_profile(&mut self, user: String, large: bool) -> Vec<Effect> {
        if self.state.preview
            && let Some(profile) =
                self.preview_person_profile(&user, self.state.selected.as_deref())
        {
            let room = self.sample_room_for(&profile.id);
            return self.open_profile(room, profile, large);
        }
        let (Some(room), Some(member)) = (self.state.selected_room(), self.state.person(&user))
        else {
            let effects = self.show_friend_profile(user.clone(), large);
            if self
                .state
                .profile
                .as_ref()
                .is_some_and(|view| view.profile.id == user)
            {
                return effects;
            }
            return self.show_linked_discord_profile(user, large);
        };
        let member = &member;
        let discord = room.network == Network::Discord;
        let role = match member.role {
            Role::Admin => Some("Admin"),
            Role::Moderator => Some("Moderator"),
            Role::Member => None,
        };
        let profile = Profile {
            id: member.id.clone(),
            name: member.name.clone(),
            // A Discord username comes with the profile.
            handle: if discord {
                String::new()
            } else {
                member.id.clone()
            },
            avatar: member.avatar.clone(),
            decoration: member.decoration.clone(),
            style: member.style.clone(),
            presence: member.presence,
            activity: member.activity.clone(),
            activities: member.activities.clone(),
            // Discord's roles come with the profile too.
            roles: role
                .filter(|_| !discord)
                .map(|name| ProfileRole {
                    name: name.into(),
                    color: None,
                })
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let room = room.id.clone();
        self.open_profile(room, profile, large)
    }

    /// Opens a Discord profile named only by its user id, as behind a
    /// `/users/{id}` link. The id stands in as the name until the fetch
    /// fills the card; the open room when it is Discord's is the context
    /// for a server profile, and a DM makes Discord answer with their
    /// main profile when there is no such room.
    fn show_linked_discord_profile(&mut self, user: String, large: bool) -> Vec<Effect> {
        if !self.state.discord_online
            || user.is_empty()
            || !user.bytes().all(|byte| byte.is_ascii_digit())
        {
            return vec![];
        }
        let room = self
            .state
            .selected_room()
            .filter(|room| room.network == Network::Discord)
            .map(|room| room.id.clone())
            .or_else(|| {
                self.state
                    .rooms
                    .iter()
                    .find(|room| room.network == Network::Discord && room.direct)
                    .map(|room| room.id.clone())
            })
            .or_else(|| {
                self.state
                    .rooms
                    .iter()
                    .find(|room| room.network == Network::Discord)
                    .map(|room| room.id.clone())
            });
        let Some(room) = room else {
            return vec![];
        };
        self.open_profile(
            room,
            Profile {
                id: user.clone(),
                name: user,
                ..Default::default()
            },
            large,
        )
    }

    pub(super) fn show_dm_profile(&mut self, id: String) -> Vec<Effect> {
        let Some((room, person)) = self
            .state
            .rooms
            .iter()
            .filter(|room| room.id == id)
            .find_map(|room| Some((room, room.person.clone()?)))
        else {
            return vec![];
        };
        if self.state.preview
            && let Some(profile) = self.preview_person_profile(&person, Some(&id))
        {
            return self.open_profile(id, profile, true);
        }
        let profile = dm_profile(room, person);
        self.open_profile(id, profile, true)
    }

    pub(super) fn show_friend_profile(&mut self, user: String, large: bool) -> Vec<Effect> {
        if self.state.preview
            && let Some(profile) = self.preview_person_profile(&user, None)
        {
            let room = self.sample_room_for(&profile.id);
            return self.open_profile(room, profile, large);
        }
        let listed = self
            .state
            .profile
            .iter()
            .chain(&self.state.panel_profile)
            .flat_map(|view| &view.profile.friends)
            .find(|friend| friend.id == user);
        let friend = self.state.friends.iter().find(|friend| friend.id == user);
        let Some(name) = friend
            .map(|friend| &friend.name)
            .or(listed.map(|listed| &listed.name))
        else {
            return vec![];
        };
        let profile = Profile {
            id: user.clone(),
            name: name.clone(),
            avatar: friend
                .and_then(|friend| friend.avatar.clone())
                .or_else(|| listed.and_then(|listed| listed.avatar.clone())),
            presence: friend.and_then(|friend| friend.presence),
            activity: friend.and_then(|friend| friend.activity.clone()),
            activities: friend
                .map(|friend| friend.activities.clone())
                .unwrap_or_default(),
            ..Default::default()
        };
        // Their DM's profile is their own; elsewhere, the open
        // server's, as Discord shows someone clicked there. The preview
        // has no profile to fetch, so a friend can open without a room.
        let room = self
            .state
            .rooms
            .iter()
            .find(|room| room.direct && room.person.as_ref() == Some(&user))
            .map(|room| room.id.clone())
            .or_else(|| self.state.selected.clone());
        let room = match room {
            Some(room) => room,
            None if self.state.preview => String::new(),
            None => return vec![],
        };
        self.open_profile(room, profile, large)
    }

    pub(super) fn show_role(&mut self, role: String) -> Vec<Effect> {
        let Some(room) = self.state.selected.clone() else {
            return vec![];
        };
        // Named as the message shows it, until the backend answers.
        let name = self
            .state
            .messages
            .iter()
            .flat_map(|message| &message.mentions)
            .find(|mention| mention.target == Target::Role(role.clone()))
            .map(|mention| mention.text.trim_start_matches('@').to_owned())
            .unwrap_or_default();
        self.state.role = Some(RoleView {
            id: role.clone(),
            name,
            color: None,
            members: None,
        });
        if self.state.preview || Network::of(&room) != Network::Discord {
            return vec![];
        }
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::RoleMembers { room, role },
        ))]
    }

    /// Opens a profile card with what Dislarp knows, and fetches the rest of a
    /// Discord profile.
    pub(super) fn open_profile(
        &mut self,
        room: String,
        profile: Profile,
        large: bool,
    ) -> Vec<Effect> {
        let fetch = Network::of(&room) == Network::Discord && !self.state.preview;
        let user = profile.id.clone();
        self.state.profile = Some(Arc::new(ProfileView {
            profile,
            large,
            loading: fetch,
            kept: false,
            note: None,
            ..Default::default()
        }));
        if fetch {
            vec![Effect::Backend(Command::Discord(DiscordCommand::Profile {
                room,
                user,
                effect: self.state.cosmetics.effects,
                frame: self.state.cosmetics.frames,
                badges: self.state.cosmetics.badges,
            }))]
        } else {
            vec![]
        }
    }

    /// Fills in a profile on screen with the rest Discord sent, or says it
    /// didn't, unless it shows the one kept from before.
    pub(super) fn show_fetched_profile(
        &mut self,
        user: String,
        result: Result<Profile, String>,
    ) -> Vec<Effect> {
        if let Ok(profile) = &result {
            self.keep_own_profile(&user, profile);
        }
        for view in self.loading_profiles(&user) {
            view.loading = false;
            match &result {
                Ok(profile) => fill_profile(view, profile),
                Err(_) if view.kept => {}
                Err(_) => {
                    view.note = Some("Discord didn't share the rest of this profile.".into());
                }
            }
            view.kept = false;
        }
        self.ask_open_tabs()
    }

    /// Fills in a profile on screen with the one kept from before, until
    /// Discord's comes.
    pub(super) fn show_kept_profile(&mut self, user: String, profile: Profile) -> Vec<Effect> {
        self.keep_own_profile(&user, &profile);
        for view in self.loading_profiles(&user) {
            fill_profile(view, &profile);
            view.kept = true;
        }
        self.ask_open_tabs()
    }

    /// Asks for the account's own profile, which its card draws from: the
    /// main one, outside any server.
    pub(super) fn load_own_profile(&self) -> Vec<Effect> {
        let Some(user) = self
            .state
            .discord_user
            .clone()
            .filter(|_| !self.state.preview)
        else {
            return vec![];
        };
        let room = crate::discord::room_id(crate::discord::DM_GUILD, "0");
        vec![Effect::Backend(Command::Discord(DiscordCommand::Profile {
            room,
            user,
            effect: false,
            frame: false,
            badges: self.state.cosmetics.badges,
        }))]
    }

    /// Keeps a profile that's the account's own for its card: the main one.
    /// A server's says when they joined it, and its banner, bio and theme
    /// win over the main profile's, so a card opened in a server is left out.
    fn keep_own_profile(&mut self, user: &str, profile: &Profile) {
        if self.state.discord_user.as_deref() == Some(user) && profile.joined.is_none() {
            self.state.account_profile = Some(Arc::new(profile.clone()));
        }
    }

    /// Gives the profiles on screen of `user` their presence in the server
    /// they're from, which comes apart from the profile.
    pub(super) fn show_profile_presence(
        &mut self,
        user: &str,
        presence: crate::chat::Presence,
        activity: Option<String>,
        activities: crate::chat::Activities,
    ) {
        for view in [&mut self.state.profile, &mut self.state.panel_profile]
            .into_iter()
            .filter_map(Option::as_mut)
            .filter(|view| view.profile.id == user)
            .map(Arc::make_mut)
        {
            view.profile.presence = Some(presence);
            view.profile.activity.clone_from(&activity);
            view.profile.activities = activities.clone();
        }
    }

    /// A tab of the full profile opened: it asks Discord once for what it
    /// shows, and only for the full profile, never for a card.
    pub(super) fn open_profile_tab(&mut self, tab: ProfileTab) -> Vec<Effect> {
        let Some(view) = self
            .state
            .profile
            .as_mut()
            .filter(|view| view.large)
            .map(Arc::make_mut)
        else {
            return vec![];
        };
        match tab {
            ProfileTab::Board => view.board_open = true,
            ProfileTab::Activity => view.activity_open = true,
            ProfileTab::Wishlist => view.wishlist_open = true,
        }
        self.ask_open_tabs()
    }

    /// What the full profile's open tabs still want from Discord. A wishlist
    /// that failed is asked for again when the tab or the profile comes back.
    fn ask_open_tabs(&mut self) -> Vec<Effect> {
        let preview = self.state.preview;
        let Some(view) = self
            .state
            .profile
            .as_mut()
            .filter(|view| view.large)
            .map(Arc::make_mut)
        else {
            return vec![];
        };
        let mut effects = vec![];
        let profile = &mut view.profile;
        // Matrix IDs start with `@`; only Discord has these.
        if preview || profile.id.starts_with('@') {
            return effects;
        }
        if view.activity_open && !profile.recent_asked && !view.loading {
            profile.recent_asked = true;
            effects.push(Effect::Backend(Command::Discord(
                DiscordCommand::ProfileRecent {
                    user: profile.id.clone(),
                },
            )));
        }
        if view.board_open && !profile.board_asked && names_games(&profile.widgets) {
            profile.board_asked = true;
            effects.push(Effect::Backend(Command::Discord(
                DiscordCommand::ProfileBoard {
                    user: profile.id.clone(),
                    widgets: profile.widgets.clone(),
                },
            )));
        }
        if view.wishlist_open && matches!(profile.wishlist, Wishlist::Unasked | Wishlist::Failed) {
            match &profile.wishlist_place {
                Some(place) => {
                    let id = place.id.clone();
                    profile.wishlist = Wishlist::Loading;
                    effects.push(Effect::Backend(Command::Discord(
                        DiscordCommand::Wishlist { id },
                    )));
                }
                // The profile on its way may yet say where it is.
                None if view.loading => {}
                None => profile.wishlist = Wishlist::Loaded(Vec::new()),
            }
        }
        effects
    }

    /// A wishlist came, for the full profile if it's the one it asked for.
    pub(super) fn profile_wishlist_loaded(&mut self, id: &str, wishlist: &Wishlist) {
        if let Some(view) = self.state.profile.as_mut().map(Arc::make_mut)
            && view
                .profile
                .wishlist_place
                .as_ref()
                .is_some_and(|place| place.id == id)
            && view.profile.wishlist == Wishlist::Loading
        {
            view.profile.wishlist = wishlist.clone();
        }
    }

    pub(super) fn profile_recent_came(&mut self, user: &str, recent: Vec<chat::RecentActivity>) {
        if let Some(view) = self
            .state
            .profile
            .as_mut()
            .filter(|view| view.profile.id == user)
            .map(Arc::make_mut)
        {
            view.profile.recent = recent;
            view.profile.recent_came = true;
        }
    }

    pub(super) fn profile_board_named(&mut self, user: &str, widgets: Vec<ProfileWidget>) {
        self.state.profile_editor_changed();
        let editor = self
            .state
            .profile_editor
            .as_mut()
            .and_then(|editor| editor.profile.as_mut())
            .map(|profile| &mut profile.fallback);
        let view = self
            .state
            .profile
            .as_mut()
            .filter(|view| view.profile.id == user && view.profile.board_asked)
            .map(|view| &mut Arc::make_mut(view).profile);
        for profile in [view, editor]
            .into_iter()
            .flatten()
            .filter(|profile| profile.id == user && profile.board_asked)
        {
            profile.widgets.clone_from(&widgets);
            profile.board_named = true;
        }
    }

    /// Gives the profiles on screen of `user` the levels of their badges, which
    /// come after the rest.
    pub(super) fn show_badge_levels(&mut self, user: &str, badges: Vec<crate::chat::ProfileBadge>) {
        for view in [&mut self.state.profile, &mut self.state.panel_profile]
            .into_iter()
            .filter_map(Option::as_mut)
            .filter(|view| view.profile.id == user && !view.loading)
            .map(Arc::make_mut)
        {
            view.profile.badges.clone_from(&badges);
        }
    }

    /// Puts the frame the shop described on the profiles of `user` on screen.
    pub(super) fn show_profile_frame(
        &mut self,
        user: &str,
        frame: &Arc<[crate::chat::ProfileFrameLayer]>,
    ) {
        for view in [&mut self.state.profile, &mut self.state.panel_profile]
            .into_iter()
            .filter_map(Option::as_mut)
            .filter(|view| view.profile.id == user && !view.loading)
            .map(Arc::make_mut)
        {
            view.profile.frame = frame.clone();
        }
    }

    /// Saves this account's note on a Discord user, which the profiles on
    /// screen show at once; Discord keeps no empty notes.
    pub(super) fn save_note(&mut self, user: String, note: String) -> Vec<Effect> {
        if self.state.discord_user.is_none() || user.starts_with('@') {
            return vec![];
        }
        let note = note.trim().to_owned();
        for view in [&mut self.state.profile, &mut self.state.panel_profile]
            .into_iter()
            .flatten()
            .filter(|view| view.profile.id == user && view.profile.note != note)
            .map(Arc::make_mut)
        {
            view.profile.note.clone_from(&note);
        }
        vec![Effect::Backend(Command::Discord(DiscordCommand::SetNote {
            user,
            note,
        }))]
    }

    /// The profiles on screen of `user` waiting for Discord's.
    fn loading_profiles(&mut self, user: &str) -> impl Iterator<Item = &mut ProfileView> {
        [&mut self.state.profile, &mut self.state.panel_profile]
            .into_iter()
            .filter_map(Option::as_mut)
            .filter(move |view| view.profile.id == user && view.loading)
            .map(Arc::make_mut)
    }
}

/// Whether a board has games or applications to name.
pub(super) fn names_games(widgets: &[ProfileWidget]) -> bool {
    widgets
        .iter()
        .any(|widget| !widget.games.is_empty() || widget.application.is_some())
}

/// Puts `profile` on screen in `view`. Presence and activities come from the
/// member list; the profile doesn't carry them.
fn fill_profile(view: &mut ProfileView, profile: &Profile) {
    let note = std::mem::take(&mut view.profile.note);
    // What a tab already asked for stays, as long as it's the same list.
    let same_place = view.profile.wishlist_place == profile.wishlist_place;
    let same_board = same_board(&view.profile, profile);
    let mut filled = Profile {
        note: if profile.note.is_empty() {
            note
        } else {
            profile.note.clone()
        },
        presence: profile.presence.or(view.profile.presence),
        activity: profile.activity.clone().or(view.profile.activity.take()),
        activities: std::mem::take(&mut view.profile.activities),
        ..profile.clone()
    };
    filled.recent = std::mem::take(&mut view.profile.recent);
    filled.recent_asked = view.profile.recent_asked;
    filled.recent_came = view.profile.recent_came;
    if same_place {
        filled.wishlist = std::mem::take(&mut view.profile.wishlist);
    }
    if same_board {
        keep_board(&mut filled, &mut view.profile);
    }
    view.profile = filled;
}

/// Whether `new` has the board `old` already asked Discord to name.
pub(super) fn same_board(old: &Profile, new: &Profile) -> bool {
    let game_ids = |widgets: &[ProfileWidget]| -> Vec<String> {
        widgets
            .iter()
            .flat_map(|widget| &widget.games)
            .map(|game| game.id.clone())
            .collect()
    };
    old.board_asked
        && old.widgets.len() == new.widgets.len()
        && game_ids(&old.widgets) == game_ids(&new.widgets)
}

/// Moves the board `old` asked to name, and its names, to `new`.
pub(super) fn keep_board(new: &mut Profile, old: &mut Profile) {
    new.widgets = std::mem::take(&mut old.widgets);
    new.board_asked = old.board_asked;
    new.board_named = old.board_named;
}

/// A preview sample person's profile, from what the preview's members,
/// friends, DMs and sample messages know of them. The preview has no
/// backend, so clicking any sample name, avatar, member row or friend row
/// opens a card with what the demo knows.
impl Application {
    pub(super) fn preview_person_profile(
        &self,
        user: &str,
        context: Option<&str>,
    ) -> Option<Profile> {
        if !self.state.preview {
            return None;
        }
        let id = preview_person_id(&self.state, user)?;
        let local = preview_local(&id);
        let matches = |member: &ChatMember| {
            member.id.eq_ignore_ascii_case(&id) || member.name.eq_ignore_ascii_case(&local)
        };
        // A room on screen gives the role they hold there; elsewhere, the
        // highest role any preview room lists keeps the demo coherent.
        let mut context_role = None;
        let selected_context = context.is_some() && context == self.state.selected.as_deref();
        if selected_context
            && let Some(members) = self
                .state
                .members
                .as_ref()
                .and_then(|members| members.as_ref().ok())
            && let Some(member) = members.iter().find(|member| matches(member))
        {
            context_role = Some(member.role);
        }
        if context_role.is_none()
            && let Some(room) = context
            && let Some(member) = super::preview::preview_members(room)
                .into_iter()
                .find(|member| matches(member))
        {
            context_role = Some(member.role);
        }
        let mut member: Option<ChatMember> = None;
        if let Some(members) = self
            .state
            .members
            .as_ref()
            .and_then(|members| members.as_ref().ok())
        {
            for candidate in members.iter().filter(|&x| matches(x)).cloned() {
                merge_preview_member(&mut member, candidate);
            }
        }
        if let Some(room) = context {
            for candidate in super::preview::preview_members(room)
                .into_iter()
                .filter(matches)
            {
                merge_preview_member(&mut member, candidate);
            }
        }
        for room in &self.state.rooms {
            for candidate in super::preview::preview_members(&room.id)
                .into_iter()
                .filter(matches)
            {
                merge_preview_member(&mut member, candidate);
            }
        }
        if let (Some(member), Some(role)) = (member.as_mut(), context_role) {
            member.role = role;
        }
        let friend = self.state.friends.iter().find(|friend| {
            friend.id.eq_ignore_ascii_case(&id) || friend.name.eq_ignore_ascii_case(&local)
        });
        let request = self.state.friend_requests.iter().find(|request| {
            request.id.eq_ignore_ascii_case(&id) || request.name.eq_ignore_ascii_case(&local)
        });
        let dm = self.state.rooms.iter().find(|room| {
            room.direct
                && room
                    .person
                    .as_deref()
                    .is_some_and(|person| person.eq_ignore_ascii_case(&id))
        });
        let message = self.state.messages.iter().rev().find(|message| {
            message.sender.eq_ignore_ascii_case(&local)
                || message.author.eq_ignore_ascii_case(&local)
                || message.sender.eq_ignore_ascii_case(&id)
        });
        let name = member
            .as_ref()
            .map(|member| member.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                friend
                    .map(|friend| friend.name.clone())
                    .filter(|name| !name.is_empty())
            })
            .or_else(|| {
                request
                    .map(|request| request.name.clone())
                    .filter(|name| !name.is_empty())
            })
            .or_else(|| {
                dm.map(|room| room.name.clone())
                    .filter(|name| !name.is_empty())
            })
            .or_else(|| {
                message
                    .map(|message| message.author.clone())
                    .filter(|name| !name.is_empty())
            })
            .unwrap_or_else(|| preview_display_name(&id));
        let role = member
            .as_ref()
            .map(|member| member.role)
            .unwrap_or(Role::Member);
        let roles = match role {
            Role::Admin => Some("Admin"),
            Role::Moderator => Some("Moderator"),
            Role::Member => None,
        }
        .map(|name| {
            vec![ProfileRole {
                name: name.into(),
                color: member.as_ref().and_then(|member| member.color),
            }]
        })
        .unwrap_or_default();
        let activities = member
            .as_ref()
            .map(|member| member.activities.clone())
            .filter(|activities| !activities.is_empty())
            .or_else(|| {
                friend
                    .map(|friend| friend.activities.clone())
                    .filter(|activities| !activities.is_empty())
            })
            .or_else(|| {
                dm.map(|room| room.activities.clone())
                    .filter(|activities| !activities.is_empty())
            })
            .unwrap_or_default();
        Some(Profile {
            id: id.clone(),
            name,
            handle: id,
            avatar: member
                .as_ref()
                .and_then(|member| member.avatar.clone())
                .or_else(|| friend.and_then(|friend| friend.avatar.clone()))
                .or_else(|| dm.and_then(|room| room.avatar.clone()))
                .or_else(|| message.and_then(|message| message.avatar.clone()))
                .or_else(|| request.and_then(|request| request.avatar.clone())),
            decoration: member
                .as_ref()
                .and_then(|member| member.decoration.clone())
                .or_else(|| friend.and_then(|friend| friend.decoration.clone()))
                .or_else(|| dm.and_then(|room| room.decoration.clone())),
            style: member
                .as_ref()
                .and_then(|member| member.style.clone())
                .or_else(|| friend.and_then(|friend| friend.style.clone()))
                .or_else(|| dm.and_then(|room| room.style.clone())),
            presence: member
                .as_ref()
                .and_then(|member| member.presence)
                .or_else(|| friend.and_then(|friend| friend.presence))
                .or_else(|| dm.and_then(|room| room.presence)),
            activity: member
                .as_ref()
                .and_then(|member| member.activity.clone())
                .or_else(|| friend.and_then(|friend| friend.activity.clone()))
                .or_else(|| dm.and_then(|room| room.activity.clone())),
            activities,
            roles,
            ..Default::default()
        })
    }

    /// A preview room to hang a sample profile on: the open one, else
    /// their DM, else the first; the preview fetches nothing.
    fn sample_room_for(&self, person: &str) -> String {
        self.state
            .selected
            .clone()
            .or_else(|| {
                self.state
                    .rooms
                    .iter()
                    .find(|room| room.direct && room.person.as_deref() == Some(person))
                    .map(|room| room.id.clone())
            })
            .or_else(|| self.state.rooms.first().map(|room| room.id.clone()))
            .unwrap_or_default()
    }
}

/// Whether `user` names a preview sample person: `@name:preview.local`, or
/// a display name the preview's sample data knows.
fn preview_person_id(state: &AppState, user: &str) -> Option<String> {
    let user = user.trim();
    if user.is_empty() {
        return None;
    }
    if let Some(rest) = user.strip_prefix('@')
        && let Some((local, domain)) = rest.rsplit_once(':')
    {
        if domain.eq_ignore_ascii_case("preview.local") && !local.is_empty() {
            return Some(format!("@{}:preview.local", local.to_lowercase()));
        }
        return None;
    }
    if user.contains(':') {
        return None;
    }
    let name = user.strip_prefix('@').unwrap_or(user);
    if name.is_empty() {
        return None;
    }
    let known = state
        .friends
        .iter()
        .any(|friend| friend.name.eq_ignore_ascii_case(name))
        || state
            .friend_requests
            .iter()
            .any(|request| request.name.eq_ignore_ascii_case(name))
        || state
            .rooms
            .iter()
            .any(|room| room.direct && room.name.eq_ignore_ascii_case(name))
        || state.messages.iter().any(|message| {
            message.author.eq_ignore_ascii_case(name) || message.sender.eq_ignore_ascii_case(name)
        })
        || state
            .members
            .as_ref()
            .and_then(|members| members.as_ref().ok())
            .is_some_and(|members| {
                members
                    .iter()
                    .any(|member| member.name.eq_ignore_ascii_case(name))
            })
        || state.rooms.iter().any(|room| {
            super::preview::preview_members(&room.id)
                .iter()
                .any(|member| member.name.eq_ignore_ascii_case(name))
        });
    known.then(|| format!("@{}:preview.local", name.to_lowercase()))
}

/// The lower-case local part of a sample id.
fn preview_local(id: &str) -> String {
    id.strip_prefix('@')
        .unwrap_or(id)
        .strip_suffix(":preview.local")
        .unwrap_or(id)
        .to_lowercase()
}

/// A sample id's display name when nothing else names them.
fn preview_display_name(id: &str) -> String {
    let local = preview_local(id);
    let mut chars = local.chars();
    match chars.next() {
        Some(first) => {
            let mut name = first.to_uppercase().collect::<String>();
            name.push_str(chars.as_str());
            name
        }
        None => String::new(),
    }
}

fn preview_role_rank(role: Role) -> u8 {
    match role {
        Role::Admin => 2,
        Role::Moderator => 1,
        Role::Member => 0,
    }
}

/// Keeps every field a sample member has across its rooms: the highest
/// role, and the first known picture, style, presence and activity.
fn merge_preview_member(current: &mut Option<ChatMember>, candidate: ChatMember) {
    let Some(existing) = current.as_mut() else {
        *current = Some(candidate);
        return;
    };
    if preview_role_rank(candidate.role) > preview_role_rank(existing.role) {
        existing.role = candidate.role;
    }
    if existing.name.is_empty() {
        existing.name = candidate.name;
    }
    existing.username = existing.username.take().or(candidate.username);
    existing.avatar = existing.avatar.take().or(candidate.avatar);
    existing.decoration = existing.decoration.take().or(candidate.decoration);
    existing.nameplate = existing.nameplate.take().or(candidate.nameplate);
    existing.style = existing.style.take().or(candidate.style);
    existing.group = existing.group.take().or(candidate.group);
    existing.presence = existing.presence.or(candidate.presence);
    existing.color = existing.color.or(candidate.color);
    existing.color_end = existing.color_end.or(candidate.color_end);
    existing.activity = existing.activity.take().or(candidate.activity);
    if existing.activities.is_empty() {
        existing.activities = candidate.activities;
    }
    existing.roles = if existing.roles.is_empty() {
        candidate.roles
    } else {
        existing.roles.clone()
    };
    existing.timed_out_until = existing.timed_out_until.or(candidate.timed_out_until);
    existing.tag = existing.tag.take().or(candidate.tag);
    existing.group_icon = existing.group_icon.take().or(candidate.group_icon);
    existing.role_icon = existing.role_icon.take().or(candidate.role_icon);
    existing.boosting_since = existing.boosting_since.or(candidate.boosting_since);
}

/// What a one-to-one DM knows of its other person's profile.
pub(super) fn dm_profile(room: &ChatRoom, person: String) -> Profile {
    let preview = person.starts_with('@') && person.ends_with(":preview.local");
    let roles = if preview {
        super::preview::preview_members(&room.id)
            .into_iter()
            .find(|member| member.id == person)
            .and_then(|member| match member.role {
                Role::Admin => Some("Admin"),
                Role::Moderator => Some("Moderator"),
                Role::Member => None,
            })
            .map(|name| {
                vec![ProfileRole {
                    name: name.into(),
                    color: None,
                }]
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Profile {
        name: if preview && room.name.is_empty() {
            preview_display_name(&person)
        } else {
            room.name.clone()
        },
        // A Discord username comes with the profile.
        handle: if room.network == Network::Discord {
            String::new()
        } else {
            person.clone()
        },
        avatar: room.avatar.clone(),
        decoration: room.decoration.clone(),
        style: room.style.clone(),
        presence: room.presence,
        activity: room.activity.clone(),
        activities: room.activities.clone(),
        roles,
        id: person,
        ..Default::default()
    }
}

/// How many activities' Rich Presence button addresses are kept, one a
/// person: those of the cards looked at lately. Discord's client sets no
/// such bound; this is Dislarp's own.
const ACTIVITY_LINKS: usize = 16;

/// The addresses Discord gave for people's Rich Presence buttons, one
/// activity a person, the newest last and at most [`ACTIVITY_LINKS`], so a
/// second click asks no more. Discord's client keeps them by person
/// (`getActivityMetadata(userId)`) and forgets them on every change of that
/// person's presence; here each is kept with its activity's session and
/// application, and one of another activity is asked again. They go when
/// the account does.
#[derive(Default)]
pub(super) struct ActivityLinks(std::collections::VecDeque<Kept>);

/// One person's activity's button addresses.
struct Kept {
    user: String,
    session: String,
    /// Its application's id, `0` without one, as Discord's client asks.
    application: String,
    links: Links,
}

enum Links {
    /// Discord is asked; its answer opens this button's.
    Asked(usize),
    /// Each button's address, in their order.
    Came(Vec<Option<String>>),
}

impl Application {
    /// A Rich Presence button clicked. Its address is found as Discord's
    /// client finds it: in the presence's own metadata, else in what Discord
    /// gave for the person's activity, else asked of Discord, only on a
    /// click. Found, it asks before it opens; without one for the button,
    /// nothing happens, as in Discord's.
    pub(super) fn open_activity_button(&mut self, press: ActivityButtonPress) -> Vec<Effect> {
        if press.metadata {
            return press.url.map(Effect::AskToOpen).into_iter().collect();
        }
        // Discord's client can't ask without the activity's session either.
        let Some(session) = press.session else {
            return vec![];
        };
        let application = press.application.unwrap_or_else(|| "0".to_owned());
        let links = &mut self.activity_links.0;
        if let Some(at) = links.iter().position(|kept| kept.user == press.user) {
            let kept = &links[at];
            if kept.session == session && kept.application == application {
                return match &kept.links {
                    Links::Came(urls) => urls
                        .get(press.index)
                        .cloned()
                        .flatten()
                        .map(Effect::AskToOpen)
                        .into_iter()
                        .collect(),
                    // Its answer is on its way, and opens the first click's.
                    Links::Asked(_) => vec![],
                };
            }
            // Another activity's, which Discord's client would have
            // forgotten as the presence changed.
            links.remove(at);
        }
        if links.len() == ACTIVITY_LINKS {
            links.pop_front();
        }
        links.push_back(Kept {
            user: press.user.clone(),
            session: session.clone(),
            application: application.clone(),
            links: Links::Asked(press.index),
        });
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::ActivityLinks {
                user: press.user,
                session,
                application,
            },
        ))]
    }

    /// Discord's answer for an activity's buttons: kept, and the button
    /// clicked opens, once asked. One for an activity no longer kept, as
    /// the person's changed since, does nothing. A failure is asked again
    /// on the next click.
    pub(super) fn activity_links_came(
        &mut self,
        user: &str,
        session: &str,
        application: &str,
        result: Result<Vec<Option<String>>, String>,
    ) -> Vec<Effect> {
        let links = &mut self.activity_links.0;
        let Some(at) = links.iter().position(|kept| {
            kept.user == user && kept.session == session && kept.application == application
        }) else {
            return vec![];
        };
        let Links::Asked(index) = links[at].links else {
            return vec![];
        };
        match result {
            Ok(urls) => {
                let url = urls.get(index).cloned().flatten();
                links[at].links = Links::Came(urls);
                url.map(Effect::AskToOpen).into_iter().collect()
            }
            Err(error) => {
                links.remove(at);
                self.state.notice = Some(format!("Couldn't open the button's link: {error}"));
                vec![]
            }
        }
    }

    /// Another account, or none: what Discord gave the last one goes.
    pub(super) fn forget_activity_links(&mut self) {
        self.activity_links = ActivityLinks::default();
    }
}
