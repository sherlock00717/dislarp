//! Staff Tag (DevilBro StaffTag 1.7.4): adds a crown or BotTag-style label to
//! server owners, group DM owners, thread/forum creators, administrators and
//! management in chat, member lists, voice lists, user popouts and profiles.
//!
//! This module holds the plugin's settings and its pure resolver: priority,
//! ignore rules, granular management permissions, labels, custom titles and
//! locale strings. The application layer gathers the guild/channel/member
//! data it needs in `Application::staff_tag_for`.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Discord permission bits this resolver inspects (same values as
/// `dislarp_discord::ready::permission`).
const ADMINISTRATOR: u64 = 1 << 3;
const MANAGE_CHANNELS: u64 = 1 << 4;
const MANAGE_GUILD: u64 = 1 << 5;
const KICK_MEMBERS: u64 = 1 << 1;
const BAN_MEMBERS: u64 = 1 << 2;
const MANAGE_MESSAGES: u64 = 1 << 13;
const MUTE_MEMBERS: u64 = 1 << 22;
const DEAFEN_MEMBERS: u64 = 1 << 23;
const MOVE_MEMBERS: u64 = 1 << 24;
const MANAGE_ROLES: u64 = 1 << 28;
const MANAGE_EVENTS: u64 = 1 << 33;
const MANAGE_THREADS: u64 = 1 << 34;

/// Default tag color when the member has no role color or role colors are off.
pub const BLURPLE: u32 = 0x5865f2;
/// Crown color for administrators (`#aaa9ad`).
pub const ADMIN_COLOR: u32 = 0xaaa9ad;
/// Crown color for management (`#88540b`).
pub const MANAGEMENT_COLOR: u32 = 0x88540b;

/// The plugin's general settings, matching upstream `defaults.general`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct General {
    pub use_crown: bool,
    pub use_role_color: bool,
    pub use_black_font: bool,
    pub ignore_bots: bool,
    pub ignore_myself: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            use_crown: true,
            use_role_color: true,
            use_black_font: false,
            ignore_bots: false,
            ignore_myself: false,
        }
    }
}

/// Which tag types are enabled, matching upstream `defaults.tagTypes`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TagTypes {
    pub owners: bool,
    pub group_owners: bool,
    pub thread_creators: bool,
    pub forum_creators: bool,
    pub admins: bool,
    pub management_g: bool,
    pub management_c: bool,
    pub management_t: bool,
    pub management_e: bool,
    pub management_r: bool,
    pub management_u: bool,
    pub management_v: bool,
    pub management_m: bool,
}

impl Default for TagTypes {
    fn default() -> Self {
        Self {
            owners: true,
            group_owners: true,
            thread_creators: true,
            forum_creators: true,
            admins: true,
            management_g: true,
            management_c: true,
            management_t: true,
            management_e: true,
            management_r: true,
            management_u: true,
            management_v: true,
            management_m: true,
        }
    }
}

/// Where tags appear, matching upstream `defaults.tagPlaces`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TagPlaces {
    pub chat: bool,
    pub member_list: bool,
    pub voice_list: bool,
    pub user_popout: bool,
    pub user_profile: bool,
}

impl Default for TagPlaces {
    fn default() -> Self {
        Self {
            chat: true,
            member_list: true,
            voice_list: true,
            user_popout: true,
            user_profile: true,
        }
    }
}

/// A place a staff tag can appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TagPlace {
    Chat,
    MemberList,
    VoiceList,
    UserPopout,
    UserProfile,
}

impl TagPlaces {
    pub fn allows(&self, place: TagPlace) -> bool {
        match place {
            TagPlace::Chat => self.chat,
            TagPlace::MemberList => self.member_list,
            TagPlace::VoiceList => self.voice_list,
            TagPlace::UserPopout => self.user_popout,
            TagPlace::UserProfile => self.user_profile,
        }
    }
}

/// Custom titles, empty means use the localized default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CustomTitles {
    pub owner: String,
    pub group_owner: String,
    pub forum_creator: String,
    pub thread_creator: String,
    pub admin: String,
    pub management: String,
}

impl CustomTitles {
    pub fn get(&self, tag_type: TagType) -> &str {
        match tag_type {
            TagType::Owner => &self.owner,
            TagType::GroupOwner => &self.group_owner,
            TagType::ForumCreator => &self.forum_creator,
            TagType::ThreadCreator => &self.thread_creator,
            TagType::Admin => &self.admin,
            TagType::Management => &self.management,
            TagType::None => "",
        }
    }

    pub fn get_mut(&mut self, tag_type: TagType) -> Option<&mut String> {
        match tag_type {
            TagType::Owner => Some(&mut self.owner),
            TagType::GroupOwner => Some(&mut self.group_owner),
            TagType::ForumCreator => Some(&mut self.forum_creator),
            TagType::ThreadCreator => Some(&mut self.thread_creator),
            TagType::Admin => Some(&mut self.admin),
            TagType::Management => Some(&mut self.management),
            TagType::None => None,
        }
    }
}

/// The plugin's settings, grouped as upstream's `defaults`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub general: General,
    pub tag_types: TagTypes,
    pub tag_places: TagPlaces,
    pub custom_titles: CustomTitles,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            general: General::default(),
            tag_types: TagTypes::default(),
            tag_places: TagPlaces::default(),
            custom_titles: CustomTitles::default(),
        }
    }
}

/// Which tag a user gets. The order is upstream's priority, first match wins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TagType {
    #[default]
    None,
    Management,
    Admin,
    ForumCreator,
    ThreadCreator,
    GroupOwner,
    Owner,
}

impl TagType {
    /// The key upstream's `labelMap` names this type by.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Management => "management",
            Self::Admin => "admin",
            Self::ForumCreator => "forumCreator",
            Self::ThreadCreator => "threadCreator",
            Self::GroupOwner => "groupOwner",
            Self::Owner => "owner",
        }
    }

    /// The placeholder upstream's `customTitles` shows for empty titles.
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Management => "Management",
            Self::Admin => "Admin",
            Self::ForumCreator => "Creator",
            Self::ThreadCreator => "Creator",
            Self::GroupOwner => "Group Owner",
            Self::Owner => "Owner",
        }
    }
}

/// The localized words upstream's `setLabelsByLanguage` provides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Labels {
    pub management: &'static str,
    /// The thread-creator template, with `{{var0}}` for the localized
    /// "Thread" word.
    pub creator: &'static str,
}

/// Localized management/creator labels for a Discord language code.
pub fn labels(language: &str) -> Labels {
    let (management, creator) = match language {
        "bg" => ("Управление", "Cъздател {{var0}}"),
        "cs" => ("Řízení", "{{var0}} autor"),
        "da" => ("Ledelse", "{{var0}} skaber"),
        "de" => ("Verwaltung", "{{var0}}ersteller"),
        "el" => ("Διαχείριση", "{{var0}} δημιουργός"),
        "es" => ("Administración", "{{var0}} creador"),
        "fi" => ("Johto", "{{var0}} luoja"),
        "fr" => ("La gestion", "{{var0}}créateur"),
        "hi" => ("प्रबंध", "{{var0}}निर्माता"),
        "hr" => ("Upravljanje", "{{var0}} kreator"),
        "hu" => ("Menedzsment", "{{var0}} alkotója"),
        "it" => ("Gestione", "{{var0}}creatore"),
        "ja" => ("管理", "{{var0}}作成者"),
        "ko" => ("조치", "{{var0}}창조자"),
        "lt" => ("Valdymas", "{{var0}} kūrėjas"),
        "nl" => ("Beheer", "{{var0}}maker"),
        "no" => ("Ledelse", "{{var0}} skaperen"),
        "pl" => ("Zarządzanie", "{{var0}}twórca"),
        "pt-BR" => ("Gestão", "{{var0}} criador"),
        "ro" => ("Administrare", "{{var0}} creator"),
        "ru" => ("Управление", "Cоздатель {{var0}}"),
        "sv" => ("Förvaltning", "{{var0}} skapare"),
        "th" => ("การจัดการ", "{{var0}}ผู้สร้าง"),
        "tr" => ("Yönetim", "{{var0}}yaratıcı"),
        "uk" => ("Управління", "{{var0}} творець"),
        "vi" => ("Sự quản lý", "Người tạo {{var0}}"),
        "zh-CN" => ("管理", "{{var0}} 创建者"),
        "zh-TW" => ("管理", "{{var0}} 建立者"),
        _ => ("Management", "{{var0}} Creator"),
    };
    Labels {
        management,
        creator,
    }
}

/// The data the resolver needs for one user in one channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TagContext<'a> {
    pub user_id: &'a str,
    pub is_bot: bool,
    /// This account's id, for `ignoreMyself`.
    pub me_id: Option<&'a str>,
    /// The channel the user is seen in; none means no tag.
    pub channel_id: Option<&'a str>,
    /// The server's owner id.
    pub guild_owner_id: Option<&'a str>,
    /// The channel is a group DM.
    pub group_dm: bool,
    /// The channel's owner/creator: group DM owner, thread or forum post
    /// creator (`channel.owner_id`).
    pub channel_owner_id: Option<&'a str>,
    pub is_thread: bool,
    pub is_forum_post: bool,
    /// The user's effective permissions in the channel context (channel
    /// overwrites applied, or server permissions when there is no channel).
    pub permissions: u64,
    /// The user's highest colored role's RGB value.
    pub role_color: Option<u32>,
}

/// Whether permission bits grant any staff permission (administrator or any
/// granular management area).
pub fn is_staff(bits: u64) -> bool {
    bits & (ADMINISTRATOR
        | MANAGE_GUILD
        | MANAGE_CHANNELS
        | MANAGE_THREADS
        | MANAGE_EVENTS
        | MANAGE_ROLES
        | BAN_MEMBERS
        | KICK_MEMBERS
        | MUTE_MEMBERS
        | DEAFEN_MEMBERS
        | MOVE_MEMBERS
        | MANAGE_MESSAGES)
        != 0
}

fn has_management_trigger(permissions: u64, tag_types: &TagTypes) -> bool {
    (tag_types.management_g && permissions & MANAGE_GUILD != 0)
        || (tag_types.management_c && permissions & MANAGE_CHANNELS != 0)
        || (tag_types.management_r && permissions & MANAGE_ROLES != 0)
        || (tag_types.management_u && permissions & (BAN_MEMBERS | KICK_MEMBERS) != 0)
        || (tag_types.management_m && permissions & MANAGE_MESSAGES != 0)
}

/// Resolves the single tag type for a user, exactly as upstream's
/// `getUserType`: ignore rules, then owner > group owner > forum creator >
/// thread creator > admin > management. T/E/V management areas only affect
/// the label extras, not eligibility.
pub fn user_type(ctx: &TagContext<'_>, settings: &Settings) -> TagType {
    if ctx.user_id.is_empty()
        || (settings.general.ignore_bots && ctx.is_bot)
        || (settings.general.ignore_myself && ctx.me_id.is_some_and(|me| me == ctx.user_id))
    {
        return TagType::None;
    }
    if ctx.channel_id.is_none() {
        return TagType::None;
    }
    let types = &settings.tag_types;
    if types.owners && ctx.guild_owner_id == Some(ctx.user_id) {
        return TagType::Owner;
    }
    if types.group_owners && ctx.group_dm && ctx.channel_owner_id == Some(ctx.user_id) {
        return TagType::GroupOwner;
    }
    if types.forum_creators && ctx.is_forum_post && ctx.channel_owner_id == Some(ctx.user_id) {
        return TagType::ForumCreator;
    }
    if types.thread_creators
        && ctx.is_thread
        && !ctx.is_forum_post
        && ctx.channel_owner_id == Some(ctx.user_id)
    {
        return TagType::ThreadCreator;
    }
    if types.admins && ctx.permissions & ADMINISTRATOR != 0 {
        return TagType::Admin;
    }
    if has_management_trigger(ctx.permissions, types) {
        return TagType::Management;
    }
    TagType::None
}

/// Capitalizes the first character, as upstream's `upperCaseFirstChar`.
fn upper_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The management label extras: comma-joined, capitalized areas the user
/// manages, respecting `tagTypes`, as upstream's `getManagementLabel`.
pub fn management_label(permissions: u64, tag_types: &TagTypes) -> Option<String> {
    let words: Vec<String> = [
        (
            tag_types.management_g && permissions & MANAGE_GUILD != 0,
            "server",
        ),
        (
            tag_types.management_c && permissions & MANAGE_CHANNELS != 0,
            "Channels",
        ),
        (
            tag_types.management_t && permissions & MANAGE_THREADS != 0,
            "Threads",
        ),
        (
            tag_types.management_e && permissions & MANAGE_EVENTS != 0,
            "Events",
        ),
        (
            tag_types.management_r && permissions & MANAGE_ROLES != 0,
            "Roles",
        ),
        (
            tag_types.management_u && permissions & (BAN_MEMBERS | KICK_MEMBERS) != 0,
            "Members",
        ),
        (
            tag_types.management_v
                && permissions & (MUTE_MEMBERS | DEAFEN_MEMBERS | MOVE_MEMBERS) != 0,
            "Voice and Video",
        ),
        (
            tag_types.management_m && permissions & MANAGE_MESSAGES != 0,
            "Messages",
        ),
    ]
    .into_iter()
    .filter(|(holds, _)| *holds)
    .map(|(_, words)| upper_first(words))
    .collect();
    (!words.is_empty()).then(|| words.join(", "))
}

/// The fallback label used while `useCrown` is on, as upstream's
/// `getLabelFallback`.
pub fn fallback_label(tag_type: TagType, language: &str) -> String {
    let labels = labels(language);
    match tag_type {
        TagType::None => String::new(),
        TagType::Owner => "Server Owner".into(),
        TagType::GroupOwner => "Group Owner".into(),
        TagType::ForumCreator => "OP".into(),
        TagType::ThreadCreator => labels.creator.replace("{{var0}}", "Thread"),
        TagType::Admin => "Administrator".into(),
        TagType::Management => labels.management.into(),
    }
}

/// The displayed label, applying custom titles with upstream's rule: with
/// the crown, a custom title overrides unless it equals the placeholder;
/// without the crown, a custom title overrides the placeholder and the
/// fallback is not used.
pub fn tag_label(tag_type: TagType, settings: &Settings, language: &str) -> String {
    if tag_type == TagType::None {
        return String::new();
    }
    let placeholder = tag_type.placeholder();
    let custom = settings.custom_titles.get(tag_type);
    if settings.general.use_crown {
        let fallback = fallback_label(tag_type, language);
        if !custom.is_empty() && !custom.eq_ignore_ascii_case(placeholder) {
            custom.to_owned()
        } else {
            fallback
        }
    } else if !custom.is_empty() {
        custom.to_owned()
    } else {
        placeholder.to_owned()
    }
}

/// The resolved tag to draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffTag {
    pub tag_type: TagType,
    pub label: String,
    /// "OP" for forum creators; the management area list for management.
    pub label_extra: Option<String>,
    /// The tooltip: with the crown, `label (extra)` when there is an extra,
    /// else `label`; without the crown, the extra alone when present.
    pub tooltip: String,
    pub role_color: Option<u32>,
    pub use_crown: bool,
    pub use_role_color: bool,
    pub use_black_font: bool,
}

/// The BotTag-style colors, after role color, brightness and font rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagStyle {
    pub fill: u32,
    pub ink: u32,
}

/// Whether a color is bright, as BDFDB's `ColorUtils.isBright` with its
/// default compare value of 160.
pub fn is_bright(rgb: u32) -> bool {
    let r = ((rgb >> 16) & 0xff) as f32;
    let g = ((rgb >> 8) & 0xff) as f32;
    let b = (rgb & 0xff) as f32;
    (0.299 * r * r + 0.587 * g * g + 0.144 * b * b).sqrt() > 160.0
}

/// Darkens a color by `amount` (0..=1), as `ColorUtils.change(color, -0.3)`.
pub fn darken(rgb: u32, amount: f32) -> u32 {
    let amount = amount.clamp(0.0, 1.0);
    let scale = |channel: u32| {
        let value = (channel as f32 * (1.0 - amount)).round().clamp(0.0, 255.0) as u32;
        value
    };
    (scale((rgb >> 16) & 0xff) << 16) | (scale((rgb >> 8) & 0xff) << 8) | scale(rgb & 0xff)
}

impl StaffTag {
    /// Whether this tag takes the place of Discord's native server/group
    /// owner crown, as upstream removes the native owner label before
    /// inserting its own tag.
    pub fn replaces_native_owner_crown(&self) -> bool {
        matches!(self.tag_type, TagType::Owner | TagType::GroupOwner)
    }

    /// The BotTag colors the UI uses when the crown is off.
    pub fn style(&self) -> TagStyle {
        // Role colour 0 is Discord's "no colour", not black.
        let raw = if self.use_role_color {
            self.role_color
                .filter(|&color| color != 0)
                .unwrap_or(BLURPLE)
        } else {
            BLURPLE
        };
        let bright = is_bright(raw);
        let fill = if bright && !self.use_black_font {
            darken(raw, 0.3)
        } else {
            raw
        };
        let ink = if bright && self.use_black_font {
            0x000000
        } else {
            0xffffff
        };
        TagStyle { fill, ink }
    }
}

/// Resolves the full tag for `ctx` in `language` (English when unknown),
/// returning None when the user gets no tag.
pub fn resolve_in(ctx: &TagContext<'_>, settings: &Settings, language: &str) -> Option<StaffTag> {
    let tag_type = user_type(ctx, settings);
    if tag_type == TagType::None {
        return None;
    }
    let label = tag_label(tag_type, settings, language);
    let label_extra = match tag_type {
        TagType::ForumCreator => Some("OP".to_owned()),
        TagType::Management => management_label(ctx.permissions, &settings.tag_types),
        _ => None,
    };
    let tooltip = match (&label_extra, settings.general.use_crown) {
        (Some(extra), true) => format!("{label} ({extra})"),
        (Some(extra), false) => extra.clone(),
        (None, _) => label.clone(),
    };
    Some(StaffTag {
        tag_type,
        label,
        label_extra,
        tooltip,
        role_color: ctx.role_color,
        use_crown: settings.general.use_crown,
        use_role_color: settings.general.use_role_color,
        use_black_font: settings.general.use_black_font,
    })
}

/// Resolves the full tag in English.
pub fn resolve(ctx: &TagContext<'_>, settings: &Settings) -> Option<StaffTag> {
    resolve_in(ctx, settings, "en")
}

/// Whether the StaffTag plugin is enabled right now.
static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[cfg(not(test))]
static HELD: Mutex<Option<Settings>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    static HELD: Mutex<Option<Settings>> = const { Mutex::new(None) };
}

fn held<T>(with: impl FnOnce(&mut Settings) -> T) -> T {
    let run = |cell: &Mutex<Option<Settings>>| {
        let mut guard = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(guard.get_or_insert_with(Settings::default))
    };
    #[cfg(not(test))]
    return run(&HELD);
    #[cfg(test)]
    return HELD.with(run);
}

/// Sets the plugin's settings.
pub fn set(settings: Settings) {
    held(|held| *held = settings);
}

/// The plugin's settings, or the defaults when none are set.
pub fn settings() -> Settings {
    held(|held| held.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(user: &'static str) -> TagContext<'static> {
        TagContext {
            user_id: user,
            is_bot: false,
            me_id: Some("me"),
            channel_id: Some("c1"),
            ..TagContext::default()
        }
    }

    #[test]
    fn defaults_match_upstream() {
        let settings = Settings::default();
        assert!(settings.general.use_crown);
        assert!(settings.general.use_role_color);
        assert!(!settings.general.use_black_font);
        assert!(!settings.general.ignore_bots);
        assert!(!settings.general.ignore_myself);
        assert!(settings.tag_types.owners);
        assert!(settings.tag_types.group_owners);
        assert!(settings.tag_types.thread_creators);
        assert!(settings.tag_types.forum_creators);
        assert!(settings.tag_types.admins);
        assert!(settings.tag_types.management_g && settings.tag_types.management_m);
        assert!(settings.tag_places.chat && settings.tag_places.user_profile);
        assert_eq!(settings.custom_titles.owner, "");
        assert_eq!(settings.custom_titles.thread_creator, "");
    }

    #[test]
    fn staff_bits_include_all_management_areas() {
        assert!(is_staff(ADMINISTRATOR));
        assert!(is_staff(MANAGE_GUILD));
        assert!(is_staff(MANAGE_CHANNELS));
        assert!(is_staff(MANAGE_MESSAGES));
        assert!(is_staff(MANAGE_ROLES));
        assert!(is_staff(MANAGE_THREADS));
        assert!(is_staff(MANAGE_EVENTS));
        assert!(is_staff(KICK_MEMBERS));
        assert!(is_staff(MUTE_MEMBERS));
        assert!(!is_staff(0));
        assert!(!is_staff(1 << 11 | 1 << 10));
    }

    #[test]
    fn priority_owner_beats_everything() {
        let settings = Settings::default();
        let mut c = ctx("u");
        c.guild_owner_id = Some("u");
        c.channel_owner_id = Some("u");
        c.is_thread = true;
        c.permissions = ADMINISTRATOR;
        assert_eq!(user_type(&c, &settings), TagType::Owner);
    }

    #[test]
    fn group_dm_owner_and_creator_types() {
        let settings = Settings::default();
        let mut c = ctx("u");
        c.group_dm = true;
        c.channel_owner_id = Some("u");
        assert_eq!(user_type(&c, &settings), TagType::GroupOwner);
        // Group owner only works in an actual group DM.
        c.group_dm = false;
        assert_eq!(user_type(&c, &settings), TagType::None);

        let mut t = ctx("u");
        t.is_thread = true;
        t.channel_owner_id = Some("u");
        assert_eq!(user_type(&t, &settings), TagType::ThreadCreator);

        let mut f = ctx("u");
        f.is_thread = true;
        f.is_forum_post = true;
        f.channel_owner_id = Some("u");
        assert_eq!(user_type(&f, &settings), TagType::ForumCreator);
    }

    #[test]
    fn admin_beats_management_and_type_toggles_apply() {
        let settings = Settings::default();
        let mut c = ctx("u");
        c.permissions = ADMINISTRATOR | MANAGE_GUILD;
        assert_eq!(user_type(&c, &settings), TagType::Admin);
        let mut no_admins = settings.clone();
        no_admins.tag_types.admins = false;
        assert_eq!(user_type(&c, &no_admins), TagType::Management);
        let mut none = no_admins.clone();
        none.tag_types.management_g = false;
        assert_eq!(user_type(&c, &none), TagType::None);
    }

    #[test]
    fn granular_management_trigger_and_extras() {
        let settings = Settings::default();
        // T/E/V trigger the extra label but do not trigger MANAGEMENT alone.
        let mut only_threads = ctx("u");
        only_threads.permissions = MANAGE_THREADS;
        assert_eq!(user_type(&only_threads, &settings), TagType::None);
        let mut only_events = ctx("u");
        only_events.permissions = MANAGE_EVENTS;
        assert_eq!(user_type(&only_events, &settings), TagType::None);
        let mut only_voice = ctx("u");
        only_voice.permissions = MUTE_MEMBERS;
        assert_eq!(user_type(&only_voice, &settings), TagType::None);
        // U uses Ban/Kick and triggers.
        let mut only_kick = ctx("u");
        only_kick.permissions = KICK_MEMBERS;
        assert_eq!(user_type(&only_kick, &settings), TagType::Management);

        let mut all = ctx("u");
        all.permissions = MANAGE_GUILD
            | MANAGE_CHANNELS
            | MANAGE_THREADS
            | MANAGE_EVENTS
            | MANAGE_ROLES
            | BAN_MEMBERS
            | MUTE_MEMBERS
            | MANAGE_MESSAGES;
        let tag = resolve(&all, &settings).expect("management tag");
        assert_eq!(tag.tag_type, TagType::Management);
        assert_eq!(
            tag.label_extra.as_deref(),
            Some("Server, Channels, Threads, Events, Roles, Members, Voice and Video, Messages")
        );
        assert_eq!(
            tag.tooltip,
            "Management (Server, Channels, Threads, Events, Roles, Members, Voice and Video, Messages)"
        );
        // Disabled management area is left out of the extras.
        let mut trimmed = settings.clone();
        trimmed.tag_types.management_v = false;
        let tag = resolve(&all, &trimmed).expect("management tag");
        assert!(!tag.label_extra.unwrap().contains("Voice and Video"));
        let mut no_m = settings.clone();
        no_m.tag_types.management_m = false;
        let tag = resolve(&all, &no_m).expect("management tag");
        assert!(!tag.label_extra.unwrap().contains("Messages"));
    }

    #[test]
    fn ignore_bots_and_myself() {
        let settings = Settings::default();
        let mut bot = ctx("b");
        bot.is_bot = true;
        bot.permissions = ADMINISTRATOR;
        assert_eq!(user_type(&bot, &settings), TagType::Admin);
        let mut ignore_bots = settings.clone();
        ignore_bots.general.ignore_bots = true;
        assert_eq!(user_type(&bot, &ignore_bots), TagType::None);

        let mut me = ctx("me");
        me.permissions = ADMINISTRATOR;
        assert_eq!(user_type(&me, &settings), TagType::Admin);
        let mut ignore_me = settings.clone();
        ignore_me.general.ignore_myself = true;
        assert_eq!(user_type(&me, &ignore_me), TagType::None);
    }

    #[test]
    fn no_channel_or_empty_user_is_none() {
        let settings = Settings::default();
        assert_eq!(user_type(&ctx(""), &settings), TagType::None);
        let mut no_channel = ctx("u");
        no_channel.channel_id = None;
        no_channel.permissions = ADMINISTRATOR;
        assert_eq!(user_type(&no_channel, &settings), TagType::None);
    }

    #[test]
    fn labels_and_custom_titles_follow_upstream() {
        let settings = Settings::default();
        let mut c = ctx("u");
        c.guild_owner_id = Some("u");
        let tag = resolve(&c, &settings).unwrap();
        assert_eq!(tag.label, "Server Owner");
        assert!(tag.use_crown);
        assert_eq!(tag.tooltip, "Server Owner");

        let mut custom = settings.clone();
        custom.custom_titles.owner = "Boss".into();
        let tag = resolve(&c, &custom).unwrap();
        assert_eq!(tag.label, "Boss");

        // A custom title equal to the placeholder falls back while crown on.
        let mut equal = settings.clone();
        equal.custom_titles.owner = "owner".into();
        let tag = resolve(&c, &equal).unwrap();
        assert_eq!(tag.label, "Server Owner");

        // Without the crown, the placeholder is used unless customised.
        let mut text = settings.clone();
        text.general.use_crown = false;
        let tag = resolve(&c, &text).unwrap();
        assert_eq!(tag.label, "Owner");
        text.custom_titles.owner = "Owner".into();
        assert_eq!(resolve(&c, &text).unwrap().label, "Owner");
        text.custom_titles.owner = "Boss".into();
        assert_eq!(resolve(&c, &text).unwrap().label, "Boss");
    }

    #[test]
    fn forum_and_thread_creator_labels() {
        let settings = Settings::default();
        let mut f = ctx("u");
        f.is_thread = true;
        f.is_forum_post = true;
        f.channel_owner_id = Some("u");
        let tag = resolve(&f, &settings).unwrap();
        assert_eq!(tag.tag_type, TagType::ForumCreator);
        assert_eq!(tag.label, "OP");
        assert_eq!(tag.label_extra.as_deref(), Some("OP"));
        assert_eq!(tag.tooltip, "OP (OP)");
        let mut no_crown = settings.clone();
        no_crown.general.use_crown = false;
        let tag = resolve(&f, &no_crown).unwrap();
        assert_eq!(tag.label, "Creator");
        assert_eq!(tag.tooltip, "OP");

        let mut t = ctx("u");
        t.is_thread = true;
        t.channel_owner_id = Some("u");
        let tag = resolve(&t, &settings).unwrap();
        assert_eq!(tag.tag_type, TagType::ThreadCreator);
        assert_eq!(tag.label, "Thread Creator");

        let mut c = ctx("u");
        c.group_dm = true;
        c.channel_owner_id = Some("u");
        let tag = resolve(&c, &settings).unwrap();
        assert_eq!(tag.label, "Group Owner");
        let mut admin = ctx("u");
        admin.permissions = ADMINISTRATOR;
        assert_eq!(resolve(&admin, &settings).unwrap().label, "Administrator");
    }

    #[test]
    fn localized_labels_and_creator_template() {
        assert_eq!(labels("en").management, "Management");
        assert_eq!(labels("de").management, "Verwaltung");
        assert_eq!(labels("fr").management, "La gestion");
        assert_eq!(labels("ja").management, "管理");
        assert_eq!(labels("zh-TW").creator, "{{var0}} 建立者");
        let settings = Settings::default();
        let mut c = ctx("u");
        c.permissions = MANAGE_GUILD;
        let tag = resolve_in(&c, &settings, "de").unwrap();
        assert_eq!(tag.label, "Verwaltung");
        let mut t = ctx("u");
        t.is_thread = true;
        t.channel_owner_id = Some("u");
        let tag = resolve_in(&t, &settings, "de").unwrap();
        assert_eq!(tag.label, "Threadersteller");
        let tag = resolve_in(&t, &settings, "fr").unwrap();
        assert_eq!(tag.label, "Threadcréateur");
    }

    #[test]
    fn role_color_and_brightness_styling() {
        let settings = Settings::default();
        let mut c = ctx("u");
        c.permissions = ADMINISTRATOR;
        c.role_color = Some(0x123456);
        let tag = resolve(&c, &settings).unwrap();
        assert_eq!(tag.role_color, Some(0x123456));
        let style = tag.style();
        assert_eq!(style.fill, 0x123456);
        assert_eq!(style.ink, 0xffffff);

        // Bright role color is darkened unless black font is enabled.
        c.role_color = Some(0xffffff);
        let tag = resolve(&c, &settings).unwrap();
        assert!(is_bright(0xffffff));
        assert_eq!(tag.style().ink, 0xffffff);
        assert_ne!(tag.style().fill, 0xffffff);
        let mut black = settings.clone();
        black.general.use_black_font = true;
        let tag = resolve(&c, &black).unwrap();
        assert_eq!(tag.style().fill, 0xffffff);
        assert_eq!(tag.style().ink, 0x000000);

        // useRoleColor off always uses blurple; no role color too.
        let mut no_color = settings.clone();
        no_color.general.use_role_color = false;
        let tag = resolve(&c, &no_color).unwrap();
        assert_eq!(tag.style().fill, BLURPLE);
        c.role_color = None;
        assert_eq!(resolve(&c, &settings).unwrap().style().fill, BLURPLE);
    }

    #[test]
    fn places_gate_each_location() {
        let mut settings = Settings::default();
        assert!(settings.tag_places.allows(TagPlace::Chat));
        settings.tag_places.chat = false;
        assert!(!settings.tag_places.allows(TagPlace::Chat));
        assert!(settings.tag_places.allows(TagPlace::MemberList));
        settings.tag_places.voice_list = false;
        assert!(!settings.tag_places.allows(TagPlace::VoiceList));
        settings.tag_places.user_popout = false;
        assert!(!settings.tag_places.allows(TagPlace::UserPopout));
        settings.tag_places.user_profile = false;
        assert!(!settings.tag_places.allows(TagPlace::UserProfile));
    }

    #[test]
    fn crown_colors_match_upstream_css() {
        assert_eq!(ADMIN_COLOR, 0xaaa9ad);
        assert_eq!(MANAGEMENT_COLOR, 0x88540b);
    }

    #[test]
    fn only_owner_tags_replace_the_native_owner_crown() {
        let settings = Settings::default();
        let mut c = ctx("u");
        c.guild_owner_id = Some("u");
        let owner = resolve(&c, &settings).unwrap();
        assert!(owner.replaces_native_owner_crown());
        let mut group = ctx("u");
        group.group_dm = true;
        group.channel_owner_id = Some("u");
        assert!(
            resolve(&group, &settings)
                .unwrap()
                .replaces_native_owner_crown()
        );
        for tag_type in [
            TagType::ForumCreator,
            TagType::ThreadCreator,
            TagType::Admin,
            TagType::Management,
        ] {
            let mut c = ctx("u");
            c.permissions = match tag_type {
                TagType::Admin => ADMINISTRATOR,
                TagType::Management => MANAGE_GUILD,
                _ => 0,
            };
            if matches!(tag_type, TagType::ForumCreator | TagType::ThreadCreator) {
                c.is_thread = true;
                c.is_forum_post = tag_type == TagType::ForumCreator;
                c.channel_owner_id = Some("u");
            }
            let tag = resolve(&c, &settings).unwrap();
            assert_eq!(tag.tag_type, tag_type);
            assert!(!tag.replaces_native_owner_crown(), "{tag_type:?}");
        }
    }

    #[test]
    fn zero_role_color_and_brightness_boundaries() {
        let settings = Settings::default();
        let mut c = ctx("u");
        c.permissions = ADMINISTRATOR;
        // Some(0) means no role colour, as Discord's colour 0 does.
        c.role_color = Some(0);
        let tag = resolve(&c, &settings).unwrap();
        assert_eq!(tag.role_color, Some(0));
        assert_eq!(tag.style().fill, BLURPLE);
        assert_eq!(tag.style().ink, 0xffffff);
        // The brightness rule follows BDFDB's 160 RMS threshold, exclusive.
        assert!(!is_bright(0x7f7f7f));
        assert!(!is_bright(0x808080));
        assert!(!is_bright(0x9d9d9d));
        assert!(is_bright(0x9e9e9e));
        assert!(is_bright(0xffffff));
        assert!(!is_bright(0x0000ff));
        assert!(is_bright(0x00ff00));
        // Darkening rounds each channel and clamps the amount.
        assert_eq!(darken(0xffffff, 0.3), 0xb3b3b3);
        assert_eq!(darken(0x123456, 0.0), 0x123456);
        // Black font only applies to bright colours; blurple stays white.
        c.role_color = None;
        let mut black = settings.clone();
        black.general.use_black_font = true;
        let tag = resolve(&c, &black).unwrap();
        assert_eq!(tag.style().fill, BLURPLE);
        assert_eq!(tag.style().ink, 0xffffff);
    }

    #[test]
    fn settings_round_trip() {
        let value = Settings {
            general: General {
                use_crown: false,
                ignore_bots: true,
                ..General::default()
            },
            ..Settings::default()
        };
        set(value.clone());
        assert_eq!(settings(), value);
    }

    #[test]
    fn settings_serialize_with_upstream_keys() {
        let json = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(json["general"]["useCrown"], true);
        assert_eq!(json["tagTypes"]["managementG"], true);
        assert_eq!(json["tagPlaces"]["memberList"], true);
        assert_eq!(json["customTitles"]["groupOwner"], "");
        let parsed: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(parsed, Settings::default());
    }
}
