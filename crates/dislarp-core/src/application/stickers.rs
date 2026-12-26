//! The sticker picker, as Discord's client has it beside the GIFs and the
//! emoji: every server's stickers, Discord's default packs, and the account's
//! favorites and most sent. A click sends the sticker as a message of its own.
//!
//! Every server's stickers show, as the emoji picker shows every server's
//! emoji: the open server's list first, since they're usable there without
//! Nitro, and the rest greyed with a lock until Nitro. Discord's default packs
//! are anyone's to send, as its client has them. A server's stickers come with
//! the snapshot, as READY and GUILD_STICKERS_UPDATE give them, and one its
//! boosts no longer cover isn't listed. The default packs are kept on disk for
//! a day and the pictures are fetched ahead into the disk cache; the pictures
//! decoded for the tiles, and the lists, are held only while the picker is
//! open.

use super::place_search;
use super::*;
use crate::chat::{Permission, PlaceUses, Sticker, StickerCollection};

/// A picture the picker shows, by its address.
#[derive(Clone, Debug)]
pub enum StickerPicture {
    Loading,
    Shown(Arc<Picture>),
    Failed,
}

/// A sticker this device sent, and how often, which Frequently Used lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StickerUse {
    pub sticker: Sticker,
    pub uses: u32,
}

/// A FakeNitro message held back until the user confirms sending it in a
/// channel without Embed Links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingEmbedSend {
    pub room: String,
    pub body: String,
}

/// How many stickers Frequently Used offers: Discord's client keeps twenty.
pub const FREQUENT_STICKERS: usize = 20;

/// The id of the one collection a search lists, the stickers matching ranked
/// as Discord's client ranks them, under no heading.
pub const SEARCH_RESULTS: &str = "results";

/// A server's own stickers, by its id.
#[derive(Clone, Debug, Default)]
pub struct ServerStickers {
    pub id: String,
    pub name: String,
    pub stickers: Vec<Sticker>,
}

#[derive(Clone, Debug, Default)]
pub struct StickerPicker {
    pub open: bool,
    /// The open room's server: its stickers are usable without Nitro and list
    /// first. A DM has none.
    pub server_for: Option<String>,
    /// The open room lets this account send another server's stickers, with
    /// Nitro: a DM does, and a server's channel with Use External Stickers.
    pub external: bool,
    /// Every server's own stickers that came, as the snapshot or Discord gave
    /// them.
    pub servers: Vec<ServerStickers>,
    /// What the search field says: the stickers whose names hold it list.
    pub query: String,
    /// The stickers this device sent, the most used first: Frequently Used.
    pub uses: Vec<StickerUse>,
    /// The stickers this device keeps, which Favorites lists after the
    /// account's.
    pub favorites: Vec<Sticker>,
    /// The Discord account's favourite stickers, by id, in the order it
    /// favourited them: every client of the account shares them.
    pub discord_favorites: Vec<String>,
    /// The stickers the Discord account uses, by id, which Frequently Used
    /// ranks as its clients do.
    pub discord_used: Vec<(String, PlaceUses)>,
    /// A sticker link being sent as a message of its own that Discord hasn't
    /// answered yet: its room and URL, so a failure can put it back in the
    /// composer instead of losing it. `None` when nothing is waiting.
    pub pending_direct_sticker: Option<(String, String)>,
    /// A FakeNitro message (a sticker link, or composer content carrying a
    /// fake emoji/sticker link) waiting for Embed Links confirmation. Sending
    /// the same body in the same room again confirms it.
    pub pending_embed_send: Option<PendingEmbedSend>,
    /// Discord's default packs: those kept on disk until its answer comes.
    pub packs: Vec<StickerCollection>,
    /// Discord is being asked for the packs.
    pub loading: bool,
    /// Why the packs couldn't be fetched.
    pub error: Option<String>,
    /// The pictures of the tiles shown, and how to show them.
    pub pictures: HashMap<String, StickerPicture>,
    /// The packs and favourites whose pictures were fetched ahead, by id.
    prefetched: HashSet<String>,
    /// Each server's list of stickers whose pictures were fetched ahead, by
    /// its id: the snapshot shares a list until it changes.
    #[cfg(feature = "discord")]
    prefetched_servers: HashMap<String, Arc<Vec<dislarp_discord::stickers::Sticker>>>,
    /// Discord was asked for the packs, so a snapshot doesn't ask again;
    /// opening the picker does, which retries what failed.
    pub(super) asked: bool,
}

/// A collection the picker lists, its stickers borrowed: what the grid lays
/// out from, so a refresh with nothing new copies no sticker.
pub struct ListedCollection<'a> {
    pub id: &'a str,
    pub name: &'a str,
    /// A pack's cover sticker's id; empty for any other collection.
    pub cover: &'a str,
    /// Each sticker it lists, and whether this account may use it where the
    /// picker is looking.
    pub stickers: Vec<(&'a Sticker, bool)>,
}

impl<'a> ListedCollection<'a> {
    /// The collection, or none when it has no sticker.
    fn of(
        id: &'a str,
        name: &'a str,
        cover: &'a str,
        stickers: impl Iterator<Item = &'a Sticker>,
        usable: impl Fn(&Sticker) -> bool,
    ) -> Option<Self> {
        let stickers: Vec<(&'a Sticker, bool)> =
            stickers.map(|sticker| (sticker, usable(sticker))).collect();
        (!stickers.is_empty()).then_some(Self {
            id,
            name,
            cover,
            stickers,
        })
    }
}

/// How well a sticker matches `query`, as Discord's client scores one: its
/// name, its collection's name and a server sticker's tags (its related
/// emoji, `tags` set for a server's only), each the whole of it, its start,
/// or (names only) within it, weighted by which it is. Zero is no match.
/// Discord's client matches a pack's stickers by their names and the pack's
/// alone.
fn search_score(sticker: &Sticker, collection: &str, tags: bool, query: &str) -> u32 {
    fn field(value: &str, query: &str, weight: u32, within: bool) -> u32 {
        let value = value.trim().to_lowercase();
        if value == query {
            10 * weight
        } else if value.starts_with(query) {
            7 * weight
        } else if within && value.contains(query) {
            5 * weight
        } else {
            0
        }
    }
    let tags = if tags && !sticker.tags.is_empty() {
        field(&sticker.tags, query, 1, false)
    } else {
        0
    };
    field(&sticker.name, query, 11, true)
        .max(field(collection, query, 8, true))
        .max(tags)
}

impl StickerPicker {
    /// The collections the picker lists: Favorites, Frequently Used, then
    /// every server's own stickers — the open server's first — and Discord's
    /// default packs. A search lists the stickers matching it alone, ranked
    /// as Discord's client ranks them. A sticker this account may not use
    /// where it is looking is `usable` false, which the picker shows greyed
    /// with a lock.
    pub fn collections(&self, nitro: bool) -> Vec<StickerCollection> {
        self.listed(nitro)
            .into_iter()
            .map(|listed| StickerCollection {
                id: listed.id.to_owned(),
                name: listed.name.to_owned(),
                cover: listed.cover.to_owned(),
                stickers: listed
                    .stickers
                    .into_iter()
                    .map(|(sticker, usable)| Sticker {
                        usable,
                        ..sticker.clone()
                    })
                    .collect(),
            })
            .collect()
    }

    /// The same collections, their stickers borrowed: what the picker's grid
    /// lays out from, so a scroll or a refresh that brings nothing new copies
    /// no sticker.
    pub fn listed(&self, nitro: bool) -> Vec<ListedCollection<'_>> {
        let search = self.query.trim().to_lowercase();
        let here = self.server_for.as_deref();
        // FakeNitro's sticker bypass makes every sticker sendable here, as
        // upstream's `canUseCustomStickersEverywhere` patch does; without it
        // only real Nitro with the channel's Use External Stickers permission
        // reaches another server's stickers.
        let bypass = crate::plugins::fake_nitro::sticker_bypass();
        let nitro = nitro || bypass;
        let external = bypass || (nitro && self.external);
        // Where each sticker is from, by id: Discord's packs are anyone's, the
        // open server's are usable here without Nitro, and another server's
        // with it, as Discord's client has them. One from nowhere this account
        // is, as a favourite of a server it left, is no one's.
        let mut from: HashMap<&str, Option<&str>> = HashMap::new();
        let mut known: HashMap<&str, &Sticker> = HashMap::new();
        for server in &self.servers {
            for sticker in &server.stickers {
                from.insert(sticker.id.as_str(), Some(server.id.as_str()));
                known.insert(sticker.id.as_str(), sticker);
            }
        }
        for pack in &self.packs {
            for sticker in &pack.stickers {
                from.insert(sticker.id.as_str(), None);
                known.insert(sticker.id.as_str(), sticker);
            }
        }
        let usable = |sticker: &Sticker| match from.get(sticker.id.as_str()) {
            Some(None) => true,
            Some(Some(server)) => here == Some(*server) || external,
            None => false,
        };
        // The open server's first, then the rest in the order of the server
        // list, as Discord's client and the emoji picker have them.
        let mut servers: Vec<&ServerStickers> = self
            .servers
            .iter()
            .filter(|server| !server.stickers.is_empty())
            .collect();
        servers.sort_by_key(|server| here != Some(server.id.as_str()));
        let in_server = |server: &ServerStickers| {
            let usable = here == Some(server.id.as_str()) || external;
            move |_: &Sticker| usable
        };
        if !search.is_empty() {
            // A search lists the matches alone, the best first.
            let mut found: Vec<(u32, &Sticker, bool)> = vec![];
            for server in &servers {
                let usable = in_server(server);
                for sticker in &server.stickers {
                    found.push((
                        search_score(sticker, &server.name, true, &search),
                        sticker,
                        usable(sticker),
                    ));
                }
            }
            for pack in &self.packs {
                for sticker in &pack.stickers {
                    found.push((
                        search_score(sticker, &pack.name, false, &search),
                        sticker,
                        true,
                    ));
                }
            }
            found.retain(|(score, ..)| *score > 0);
            // Those this account may send here first, then those it needs
            // Nitro for, as Discord's client splits them; the best first in
            // each.
            found.sort_by_key(|(score, _, usable)| (!*usable, std::cmp::Reverse(*score)));
            let mut seen = HashSet::new();
            let stickers: Vec<(&Sticker, bool)> = found
                .into_iter()
                .filter(|(_, sticker, _)| seen.insert(sticker.id.as_str()))
                .map(|(_, sticker, usable)| (sticker, usable))
                .collect();
            return if stickers.is_empty() {
                vec![]
            } else {
                vec![ListedCollection {
                    id: SEARCH_RESULTS,
                    name: "Search results",
                    cover: "",
                    stickers,
                }]
            };
        }
        let mut listed = vec![];
        if let Some(collection) = ListedCollection::of(
            "favorites",
            "Favorites",
            "",
            self.favorite_stickers(&known).into_iter(),
            usable,
        ) {
            listed.push(collection);
        }
        if let Some(collection) = ListedCollection::of(
            "frequent",
            "Frequently Used",
            "",
            self.frequent_stickers(&known).into_iter(),
            usable,
        ) {
            listed.push(collection);
        }
        for server in servers {
            if let Some(collection) = ListedCollection::of(
                &server.id,
                &server.name,
                "",
                server.stickers.iter(),
                in_server(server),
            ) {
                listed.push(collection);
            }
        }
        for pack in &self.packs {
            if let Some(collection) = ListedCollection::of(
                &pack.id,
                &pack.name,
                &pack.cover,
                pack.stickers.iter(),
                |_| true,
            ) {
                listed.push(collection);
            }
        }
        listed
    }

    /// The stickers Favorites lists: the account's, in the order it
    /// favourited them, those whose server or pack is known; then those only
    /// this device keeps.
    fn favorite_stickers<'a>(&'a self, known: &HashMap<&str, &'a Sticker>) -> Vec<&'a Sticker> {
        let mut listed: Vec<&Sticker> = self
            .discord_favorites
            .iter()
            .filter_map(|id| known.get(id.as_str()).copied())
            .collect();
        for sticker in &self.favorites {
            if !self.discord_favorites.contains(&sticker.id) {
                listed.push(sticker);
            }
        }
        listed
    }

    /// Whether `id` is among the favourites, the account's or this device's.
    pub fn is_favorite_sticker(&self, id: &str) -> bool {
        self.discord_favorites.iter().any(|known| known == id)
            || self.favorites.iter().any(|sticker| sticker.id == id)
    }

    /// The stickers Frequently Used lists: those the Discord account uses,
    /// ranked as its clients rank them, and then the ones this device sent,
    /// the most sent first; at most [`FREQUENT_STICKERS`].
    fn frequent_stickers<'a>(&'a self, known: &HashMap<&str, &'a Sticker>) -> Vec<&'a Sticker> {
        let now = crate::clock::now_ms();
        let mut listed: Vec<&Sticker> = place_search::rank_used(self.discord_used.clone(), now)
            .iter()
            .filter_map(|id| known.get(id.as_str()).copied())
            .collect();
        listed.truncate(FREQUENT_STICKERS);
        let mut used: Vec<&StickerUse> = self.uses.iter().filter(|used| used.uses > 0).collect();
        used.sort_by(|a, b| {
            b.uses
                .cmp(&a.uses)
                .then_with(|| a.sticker.name.cmp(&b.sticker.name))
        });
        for used in used {
            if listed.len() >= FREQUENT_STICKERS {
                break;
            }
            if !listed.iter().any(|known| known.id == used.sticker.id) {
                listed.push(&used.sticker);
            }
        }
        listed
    }
}

impl AppState {
    /// The sticker picker is offered: in a Discord room this account can
    /// write in, as the GIFs are.
    pub fn can_pick_stickers(&self) -> bool {
        self.can_pick_gifs()
    }
}

impl Application {
    pub(super) fn open_stickers(&mut self) -> Vec<Effect> {
        // The stickers load even before the room says this account may write
        // in it: a channel's permissions come with its snapshot, and the
        // picker can open before it. The button that opens it is offered only
        // where it may.
        self.state.stickers.open = true;
        self.follow_sticker_server();
        self.state.stickers.asked = false;
        let mut effects = self.load_sticker_packs();
        // The account's favourite and most used stickers come with the
        // settings that hold its favourite GIFs and emoji.
        effects.extend(self.load_favorite_gifs());
        effects.extend(self.prefetch_stickers());
        effects
    }

    /// Closes the picker, letting go of the pictures it decoded and the
    /// lists it made of the snapshot's, which its next opening makes again.
    pub(super) fn close_stickers(&mut self) -> Vec<Effect> {
        let picker = &mut self.state.stickers;
        picker.open = false;
        picker.pictures = HashMap::new();
        picker.servers = Vec::new();
        vec![]
    }

    /// Takes the open room's server, and the stickers the snapshot carries of
    /// every server, while the picker is open.
    pub(super) fn follow_sticker_server(&mut self) {
        self.state.stickers.server_for = self.state.selected.as_deref().and_then(room_server);
        self.state.stickers.external = self.may_use_external(Permission::UseExternalStickers);
        if !self.state.stickers.open {
            return;
        }
        self.state.stickers.servers = self
            .snapshot_stickers()
            .into_iter()
            .map(|(id, name, stickers)| ServerStickers { id, name, stickers })
            .collect();
    }

    /// Every server this account is in, its name and the stickers the
    /// snapshot gave it that its boosts cover, by id.
    #[cfg(feature = "discord")]
    fn snapshot_stickers(&self) -> Vec<(String, String, Vec<Sticker>)> {
        let Some(snapshot) = &self.discord else {
            return vec![];
        };
        snapshot
            .servers
            .iter()
            .map(|server| {
                let stickers = server
                    .stickers
                    .iter()
                    .filter(|sticker| !sticker.unavailable)
                    .map(|sticker| Sticker {
                        picture: dislarp_discord::ready::sticker_at(
                            &sticker.id,
                            sticker.format,
                            dislarp_discord::stickers::TILE_SIZE,
                        ),
                        id: sticker.id.clone(),
                        name: sticker.name.clone(),
                        format: sticker.format,
                        usable: true,
                        tags: sticker.tags.clone(),
                    })
                    .collect();
                (server.id.clone(), server.name.clone(), stickers)
            })
            .collect()
    }

    #[cfg(not(feature = "discord"))]
    fn snapshot_stickers(&self) -> Vec<(String, String, Vec<Sticker>)> {
        vec![]
    }

    /// The name of the server `id`, as the snapshot has it.
    #[cfg(feature = "discord")]
    fn server_name(&self, id: &str) -> String {
        self.discord
            .as_ref()
            .and_then(|snapshot| snapshot.servers.iter().find(|server| server.id == id))
            .map(|server| server.name.clone())
            .unwrap_or_default()
    }

    /// Asks Discord for its default sticker packs, unless Dislarp has them
    /// for this session or is asking already.
    pub(super) fn load_sticker_packs(&mut self) -> Vec<Effect> {
        let picker = &mut self.state.stickers;
        if picker.loading || picker.asked || !picker.packs.is_empty() {
            return vec![];
        }
        picker.asked = true;
        picker.loading = true;
        picker.error = None;
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::StickerPacks,
        ))]
    }

    /// The default packs as Discord answered them.
    pub(super) fn sticker_packs_came(
        &mut self,
        result: Result<Vec<StickerCollection>, String>,
    ) -> Vec<Effect> {
        let picker = &mut self.state.stickers;
        picker.loading = false;
        match result {
            Ok(packs) => {
                picker.packs = packs;
                picker.error = None;
            }
            // What Dislarp kept stays, if anything did.
            Err(error) => picker.error = Some(error),
        }
        self.prefetch_stickers()
    }

    /// The default packs as Dislarp kept them, shown until Discord's come.
    pub(super) fn kept_sticker_packs_came(&mut self, packs: Vec<StickerCollection>) -> Vec<Effect> {
        let picker = &mut self.state.stickers;
        picker.loading = false;
        if !picker.packs.is_empty() {
            return vec![];
        }
        picker.packs = packs;
        // A start shows these without Discord's answer, so their pictures are
        // fetched ahead here too.
        self.prefetch_stickers()
    }

    /// Takes the server's stickers as a change gave them, when the picker
    /// lists that server.
    #[cfg_attr(
        not(feature = "discord"),
        allow(
            clippy::needless_pass_by_ref_mut,
            reason = "builds with Discord change it"
        )
    )]
    pub(super) fn follow_picker_stickers(
        &mut self,
        server: &str,
        stickers: &[crate::chat::ServerSticker],
    ) {
        #[cfg(feature = "discord")]
        {
            let Some(guild) = server.strip_prefix("discord:") else {
                return;
            };
            // A closed picker lists the snapshot's as it opens.
            if !self.state.stickers.open {
                return;
            }
            let stickers: Vec<Sticker> = stickers
                .iter()
                .filter(|sticker| sticker.available)
                .map(|sticker| Sticker {
                    picture: dislarp_discord::ready::sticker_at(
                        &sticker.id,
                        sticker.format.into(),
                        dislarp_discord::stickers::TILE_SIZE,
                    ),
                    id: sticker.id.clone(),
                    name: sticker.form.name.clone(),
                    format: sticker.format.into(),
                    usable: true,
                    tags: sticker.form.tags.clone(),
                })
                .collect();
            let name = self.server_name(guild);
            let picker = &mut self.state.stickers;
            match picker.servers.iter_mut().find(|known| known.id == guild) {
                Some(known) => known.stickers = stickers,
                None => picker.servers.push(ServerStickers {
                    id: guild.to_owned(),
                    name,
                    stickers,
                }),
            }
        }
        #[cfg(not(feature = "discord"))]
        let _ = (server, stickers);
    }

    /// Fetches the pictures of every sticker the picker offers into the disk
    /// cache, ahead of it showing them, once a collection: nothing is decoded
    /// or held, and a tile then reads its picture from the disk.
    pub(super) fn prefetch_stickers(&mut self) -> Vec<Effect> {
        let picker = &mut self.state.stickers;
        let mut wanted = vec![];
        for pack in &picker.packs {
            if picker.prefetched.insert(pack.id.clone()) {
                wanted.extend(pictures(pack));
            }
        }
        // Each server's list once, and again once it changed.
        #[cfg(feature = "discord")]
        for server in self.discord.iter().flat_map(|snapshot| &snapshot.servers) {
            let fetched = picker.prefetched_servers.get(&server.id);
            if fetched.is_some_and(|fetched| Arc::ptr_eq(fetched, &server.stickers)) {
                continue;
            }
            picker
                .prefetched_servers
                .insert(server.id.clone(), server.stickers.clone());
            wanted.extend(
                server
                    .stickers
                    .iter()
                    .filter(|sticker| !sticker.unavailable)
                    .map(|sticker| {
                        dislarp_discord::ready::sticker_at(
                            &sticker.id,
                            sticker.format,
                            dislarp_discord::stickers::TILE_SIZE,
                        )
                    }),
            );
        }
        for sticker in &picker.favorites {
            if picker.prefetched.insert(format!("favorite:{}", sticker.id)) {
                wanted.push(sticker.picture.clone());
            }
        }
        // What the disk already holds needs no download: the check is a stat,
        // and keeps a cache that lost a picture from staying short one.
        #[cfg(feature = "discord")]
        wanted.retain(|url| !dislarp_discord::cache::picture_is_kept(url));
        (!wanted.is_empty())
            .then_some(Effect::Backend(Command::Discord(
                DiscordCommand::PrefetchPictures(wanted),
            )))
            .into_iter()
            .collect()
    }

    /// The pictures of the picker's tiles in sight: those are asked for and
    /// the rest let go, so a tile scrolled away or a closed picker costs no
    /// memory.
    pub(super) fn stickers_shown(&mut self, shown: Vec<String>) -> Vec<Effect> {
        let picker = &mut self.state.stickers;
        if !picker.open {
            return vec![];
        }
        let kept: HashSet<&str> = shown.iter().map(String::as_str).collect();
        picker.pictures.retain(|url, _| kept.contains(url.as_str()));
        let mut effects = vec![];
        for url in shown {
            if url.is_empty() || picker.pictures.contains_key(&url) {
                continue;
            }
            picker.pictures.insert(url.clone(), StickerPicture::Loading);
            effects.push(Effect::Backend(Command::Discord(
                DiscordCommand::StickerPicture { url },
            )));
        }
        effects
    }

    /// A sticker's picture came, or failed to.
    pub(super) fn sticker_picture_came(&mut self, url: String, picture: Option<Arc<Picture>>) {
        let picker = &mut self.state.stickers;
        let Some(shown) = picker.pictures.get_mut(&url) else {
            return;
        };
        *shown = match picture {
            Some(picture) => StickerPicture::Shown(picture),
            None => StickerPicture::Failed,
        };
    }

    /// A sticker clicked: sends it as a message of its own in the open room,
    /// and the picker closes. One this account may not use goes nothing, as
    /// the picker shows it locked, unless the Send Stickers As Links
    /// plugin turns it into a link.
    pub(super) fn pick_sticker(&mut self, id: String) -> Vec<Effect> {
        let Some(room) = self.state.selected.clone() else {
            return vec![];
        };
        if !self.state.can_pick_stickers() || self.slowmode_holds(&room) {
            return vec![];
        }
        // Frequently Used counts it, by id; the server's list or a pack names
        // the one picked.
        let picked = self
            .state
            .stickers
            .listed(self.discord_nitro())
            .into_iter()
            .flat_map(|collection| collection.stickers)
            .find(|(sticker, _)| sticker.id == id)
            .map(|(sticker, _)| sticker.clone());
        let Some(sticker) = picked else {
            return vec![];
        };
        // FakeNitro's send-side sticker rules: another server's sticker this
        // account cannot use as a real sticker goes as a link (or, for an
        // animated APNG, its media link here when upload conversion is not
        // available); Discord's own packs are always sendable.
        if crate::plugins::fake_nitro::enabled() {
            use crate::plugins::fake_nitro::StickerPlan;
            let sticker_guild = self.state.stickers.servers.iter().find_map(|server| {
                server
                    .stickers
                    .iter()
                    .any(|known| known.id == sticker.id)
                    .then(|| server.id.clone())
            });
            if let Some(guild) = sticker_guild {
                let current = self.state.stickers.server_for.clone();
                let listed = self.state.rooms.iter().find(|listed| listed.id == room);
                // Upstream checks the channel's Attach Files permission and how
                // many files the message already carries before converting an
                // APNG sticker: the real room and staged files decide the
                // `CancelNeedsAttach` and `CancelUploadLimit` branches.
                let has_attach = listed.map_or(true, |listed| listed.can_attach);
                let upload_limit = listed.map_or(u64::MAX, |listed| listed.upload_limit);
                let upload_count = self.state.staged.get(&room).map_or(0, Vec::len);
                let plan = crate::plugins::fake_nitro::plan_sticker(
                    &sticker.id,
                    &sticker.name,
                    sticker.format,
                    true,
                    Some(guild.as_str()),
                    current.as_deref(),
                    self.discord_premium_type(),
                    self.state.stickers.external,
                    has_attach,
                    upload_count,
                );
                let content = match plan {
                    StickerPlan::SendSticker => None,
                    StickerPlan::Link(content) => Some(content),
                    StickerPlan::AnimatedUpload {
                        sticker_id,
                        name,
                        url,
                    } => {
                        // Download, conversion and sending happen off the UI
                        // thread in the chat actor; this closes the picker
                        // and queues that work, as upstream's async preSend
                        // adds the `.gif` upload and clears `stickerIds`.
                        let (reply, quiet_reply) = match self.state.compose.get(&room) {
                            Some(Compose::Reply { item, ping, .. }) => (Some(item.clone()), !ping),
                            _ => (None, false),
                        };
                        let mut effects = self.close_stickers();
                        effects.push(Effect::Backend(Command::Discord(
                            DiscordCommand::FakeNitroStickerUpload {
                                room,
                                sticker_id,
                                name,
                                url,
                                reply,
                                quiet_reply,
                                upload_limit,
                            },
                        )));
                        return effects;
                    }
                    StickerPlan::CancelNeedsAttach => {
                        self.state.notice = Some(
                            "You cannot send this message because you lack permission to attach files. Remove the sticker and try again."
                                .into(),
                        );
                        return vec![];
                    }
                    StickerPlan::CancelUploadLimit => {
                        self.state.notice =
                            Some("You have reached the maximum number of files.".into());
                        return vec![];
                    }
                };
                if let Some(body) = content {
                    let has_embed = self
                        .state
                        .rooms
                        .iter()
                        .find(|listed| listed.id == room)
                        .map(|listed| listed.can_embed_links)
                        .unwrap_or(true);
                    if confirm_embed_send(
                        &mut self.state.stickers.pending_embed_send,
                        &room,
                        &body,
                        has_embed,
                    ) == EmbedGate::Confirm
                    {
                        self.state.notice =
                            Some(crate::plugins::fake_nitro::EMBED_CONFIRM_NOTICE.into());
                        return vec![];
                    }
                    let (reply, quiet_reply) = match self.state.compose.get(&room) {
                        Some(Compose::Reply { item, ping, .. }) => (Some(item.clone()), !ping),
                        _ => (None, false),
                    };
                    let mut effects = self.close_stickers();
                    effects.push(Effect::Backend(Command::Send {
                        room,
                        body,
                        reply,
                        options: crate::chat::SendOptions {
                            quiet_reply,
                            silent: false,
                        },
                        files: vec![],
                    }));
                    return effects;
                }
            }
        }
        // A sticker this account may not use (a lock in the picker) goes
        // nothing unless the Send Stickers As Links plugin turns it
        // into a link.
        let links = crate::send_stickers_as_links::enabled();
        if !sticker.usable && !links {
            return vec![];
        }
        // For a sticker this account may not use, the plugin decides
        // whether its link is sent in place of the sticker. Sendable
        // stickers always go as stickers.
        let channel_has_embed_links = self
            .state
            .rooms
            .iter()
            .find(|r| r.id == room)
            .map(|r| r.can_embed_links)
            .unwrap_or(true);
        let settings = crate::send_stickers_as_links::settings();
        use crate::send_stickers_as_links::SendPlan;
        let plan = crate::send_stickers_as_links::plan_send(
            &sticker,
            &settings,
            sticker.usable,
            channel_has_embed_links,
            links,
        );
        if let Some(message) = plan.message() {
            // Upstream shows an info toast and aborts the send.
            self.state.notice = Some(message.to_owned());
            return vec![];
        }
        // The account's own count too, as Discord's client counts a send, so
        // Frequently Used lists it at once; the account's settings aren't
        // written, as an emoji's aren't.
        let now = crate::clock::now_ms();
        let used = &mut self.state.stickers.discord_used;
        let entry = match used.iter().position(|(known, _)| *known == sticker.id) {
            Some(index) => &mut used[index].1,
            None => {
                used.push((sticker.id.clone(), PlaceUses::default()));
                &mut used.last_mut().expect("just pushed").1
            }
        };
        entry.total = entry.total.saturating_add(1);
        entry.recent.push(now);
        let over = entry.recent.len().saturating_sub(10);
        entry.recent.drain(..over);
        let uses = &mut self.state.stickers.uses;
        match uses.iter_mut().find(|used| used.sticker.id == sticker.id) {
            Some(used) => used.uses = used.uses.saturating_add(1),
            None => uses.push(StickerUse {
                sticker: sticker.clone(),
                uses: 1,
            }),
        }
        // As a reply when the composer replies, as Discord's client sends
        // it; the reply bar goes once Discord took it (`sticker_sent`).
        let (reply, quiet_reply) = match self.state.compose.get(&room) {
            Some(Compose::Reply { item, ping, .. }) => (Some(item.clone()), !ping),
            _ => (None, false),
        };
        let mut effects = self.close_stickers();
        match plan {
            SendPlan::SendSticker => {
                effects.push(Effect::Backend(Command::Discord(
                    DiscordCommand::SendSticker {
                        room,
                        id,
                        reply,
                        quiet_reply,
                    },
                )));
            }
            SendPlan::SendLink { url, direct } => {
                // The plugin is on and the sticker was not sendable: the
                // link is sent instead of the sticker.
                if direct {
                    self.state.stickers.pending_direct_sticker = Some((room.clone(), url.clone()));
                    effects.push(Effect::Backend(Command::Send {
                        room: room.clone(),
                        body: url,
                        reply,
                        options: crate::chat::SendOptions {
                            quiet_reply,
                            silent: false,
                        },
                        files: vec![],
                    }));
                } else {
                    // The link goes into the chat box, appended to any draft.
                    let existing = self.state.drafts.get(&room).cloned().unwrap_or_default();
                    let body = crate::send_stickers_as_links::insert_link(&existing, &url);
                    self.state.drafts.insert(room.clone(), body);
                }
            }
            SendPlan::SkipAnimated | SendPlan::SkipEmbedPerms => {
                // Handled above, with the toast.
            }
        }
        effects
    }

    /// Upstream's direct-send failure fallback: when a direct sticker link
    /// could not be sent, show its error toast and put the link back in the
    /// composer, appended to any draft. The message-send error handler calls
    /// this for a room with a pending direct sticker link.
    pub fn sticker_direct_failed(&mut self, room: &str, url: &str) {
        if self
            .state
            .stickers
            .pending_direct_sticker
            .as_ref()
            .is_some_and(|(pending_room, pending_url)| pending_room == room && pending_url == url)
        {
            self.state.stickers.pending_direct_sticker = None;
        }
        self.state.notice = Some(crate::send_stickers_as_links::DIRECT_FAILED_MESSAGE.to_owned());
        let existing = self.state.drafts.get(room).cloned().unwrap_or_default();
        let body = crate::send_stickers_as_links::insert_link(&existing, url);
        self.state.drafts.insert(room.to_owned(), body);
    }

    /// Drops the pending direct sticker link for `room`, if it is that room's,
    /// and returns its URL. `None` when no direct link is waiting for it.
    pub(super) fn take_pending_direct_sticker(&mut self, room: &str) -> Option<String> {
        if self
            .state
            .stickers
            .pending_direct_sticker
            .as_ref()
            .is_some_and(|(pending_room, _)| pending_room == room)
        {
            self.state
                .stickers
                .pending_direct_sticker
                .take()
                .map(|(_, url)| url)
        } else {
            None
        }
    }

    /// The FakeNitro message waiting for Embed Links confirmation, as its
    /// room and body; sending the same body there again confirms it.
    pub fn pending_embed_send(&self) -> Option<(&str, &str)> {
        self.state
            .stickers
            .pending_embed_send
            .as_ref()
            .map(|pending| (pending.room.as_str(), pending.body.as_str()))
    }

    /// The search field changed.
    pub(super) fn search_stickers(&mut self, query: String) -> Vec<Effect> {
        self.state.stickers.query = query;
        vec![]
    }

    /// A sticker's star: keeps it among the favorites, or lets it go. With a
    /// Discord account the star is the account's, shared with its other
    /// clients as an emoji's is, and refused past
    /// [`dislarp_discord::frecency::MOST_FAVORITE_STICKERS`] as Discord's
    /// client refuses it; without one it is this device's.
    pub(super) fn favorite_sticker(&mut self, id: String) -> Vec<Effect> {
        #[cfg(feature = "discord")]
        let account = !self.state.preview && self.discord.is_some();
        #[cfg(not(feature = "discord"))]
        let account = false;
        let picker = &mut self.state.stickers;
        if picker.is_favorite_sticker(&id) {
            picker.favorites.retain(|sticker| sticker.id != id);
            picker.discord_favorites.retain(|known| *known != id);
        } else {
            let nitro = self.discord_nitro();
            let Some(sticker) = self
                .state
                .stickers
                .listed(nitro)
                .into_iter()
                .flat_map(|collection| collection.stickers)
                .find(|(sticker, _)| sticker.id == id)
                .map(|(sticker, _)| sticker.clone())
            else {
                return vec![];
            };
            if !account {
                self.state.stickers.favorites.push(sticker);
                return vec![];
            }
            #[cfg(feature = "discord")]
            {
                let most = dislarp_discord::frecency::MOST_FAVORITE_STICKERS;
                if self.state.stickers.discord_favorites.len() >= most {
                    self.state.notice =
                        Some(format!("You can have up to {most} favourite stickers."));
                    return vec![];
                }
                self.state.stickers.discord_favorites.push(id);
            }
        }
        #[cfg(feature = "discord")]
        if account {
            return vec![Effect::Backend(Command::Discord(
                DiscordCommand::SetFavoriteStickers(self.state.stickers.discord_favorites.clone()),
            ))];
        }
        vec![]
    }

    /// A sticker was sent, or why it couldn't be.
    pub(super) fn sticker_sent(&mut self, room: String, result: Result<(), String>) {
        if result.is_ok() {
            self.slowmode_starts(&room);
            // Sent as the reply, as a message from the composer is.
            if matches!(self.state.compose.get(&room), Some(Compose::Reply { .. })) {
                self.state.compose.remove(&room);
            }
        }
        if self.state.selected.as_ref() != Some(&room) {
            return;
        }
        if let Err(error) = result {
            self.state.notice = Some(error);
        }
    }

    /// The stickers this device sent, the most used first, for an adapter to
    /// keep across runs.
    pub fn sticker_uses(&self) -> &[StickerUse] {
        &self.state.stickers.uses
    }

    /// Restores what [`Self::sticker_uses`] kept, keeping any higher count.
    pub fn remember_sticker_uses(&mut self, uses: Vec<StickerUse>) {
        for used in uses {
            match self
                .state
                .stickers
                .uses
                .iter_mut()
                .find(|known| known.sticker.id == used.sticker.id)
            {
                Some(known) => known.uses = known.uses.max(used.uses),
                None => self.state.stickers.uses.push(used),
            }
        }
    }

    /// The stickers this device keeps, for an adapter to keep across runs.
    pub fn sticker_favorites(&self) -> &[Sticker] {
        &self.state.stickers.favorites
    }

    /// Restores what [`Self::sticker_favorites`] kept.
    pub fn remember_sticker_favorites(&mut self, favorites: Vec<Sticker>) {
        let kept = &mut self.state.stickers.favorites;
        for sticker in favorites {
            if !kept.iter().any(|known| known.id == sticker.id) {
                kept.push(sticker);
            }
        }
    }

    /// Resolves the StaffTag for `user` in `channel` (a Discord room id), as
    /// the message/popout/profile/member-list UI asks for it. Uses the
    /// message's own channel rather than the selected one, the guild owner
    /// id, group DM/thread/forum owners, member roles and channel permission
    /// overwrites, and the member's highest colored role for `useRoleColor`.
    #[cfg(feature = "discord")]
    pub fn staff_tag_for(
        &self,
        user: &str,
        channel: &str,
        is_bot: bool,
        place: crate::staff_tag::TagPlace,
    ) -> Option<crate::staff_tag::StaffTag> {
        use crate::staff_tag::TagContext;
        if !crate::staff_tag::enabled() || user.is_empty() || user.starts_with('@') {
            return None;
        }
        let settings = crate::staff_tag::settings();
        if !settings.tag_places.allows(place) {
            return None;
        }
        let snapshot = self.discord.as_ref()?;
        let (guild, channel_id) = crate::discord::parse_room(channel)?;
        let me = snapshot.user_id.as_deref();
        if guild == crate::discord::DM_GUILD {
            let conversation = snapshot
                .conversations
                .iter()
                .find(|conversation| conversation.id == channel_id);
            let group = conversation.is_some_and(|conversation| conversation.group);
            let owner = conversation.and_then(|conversation| conversation.owner.as_deref());
            let ctx = TagContext {
                user_id: user,
                is_bot,
                me_id: me,
                channel_id: Some(channel_id),
                guild_owner_id: None,
                group_dm: group,
                channel_owner_id: owner,
                is_thread: false,
                is_forum_post: false,
                permissions: 0,
                role_color: None,
            };
            return crate::staff_tag::resolve(&ctx, &settings);
        }
        let server = snapshot.servers.iter().find(|server| server.id == guild)?;
        let channel_object = server.server.channel(channel_id);
        let roles = self.member_roles(channel, user);
        let permissions = match channel_object {
            Some(object) => server.channel_permissions(object, user, &roles),
            None => server.server_permissions(user, &roles),
        };
        let is_thread = channel_object
            .and_then(|object| object.thread.as_deref())
            .is_some();
        let is_forum_post = is_thread
            && channel_object
                .and_then(|object| server.server.parent(object))
                .is_some_and(|parent| parent.forum.is_some() || parent.media);
        let channel_owner = channel_object
            .and_then(|object| object.thread.as_deref())
            .and_then(|thread| thread.owner.as_deref());
        let role_color = server.server.color(&roles);
        let ctx = TagContext {
            user_id: user,
            is_bot,
            me_id: me,
            channel_id: Some(channel_id),
            guild_owner_id: server.owner_id.as_deref(),
            group_dm: false,
            channel_owner_id: channel_owner,
            is_thread,
            is_forum_post,
            permissions,
            role_color,
        };
        let _ = place;
        crate::staff_tag::resolve(&ctx, &settings)
    }

    /// Without Discord no staff tag can be resolved.
    #[cfg(not(feature = "discord"))]
    pub fn staff_tag_for(
        &self,
        _user: &str,
        _channel: &str,
        _is_bot: bool,
        _place: crate::staff_tag::TagPlace,
    ) -> Option<crate::staff_tag::StaffTag> {
        None
    }
}

/// What the embed-permission gate decided for a FakeNitro send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EmbedGate {
    /// Send as usual: either no confirmation is needed, or a matching
    /// pending send was confirmed by sending it again.
    Send,
    /// Hold the send and wait for confirmation.
    Confirm,
}

/// Checks whether sending FakeNitro `body` in `room` must wait for the
/// user's Embed Links confirmation. A matching pending send counts as
/// confirmed and is cleared; a new one is recorded as pending.
pub(super) fn confirm_embed_send(
    pending: &mut Option<PendingEmbedSend>,
    room: &str,
    body: &str,
    has_embed_permission: bool,
) -> EmbedGate {
    use crate::plugins::fake_nitro;
    if !fake_nitro::has_fake_nitro_content(body)
        || !fake_nitro::should_confirm_embed(true, has_embed_permission)
    {
        if pending.as_ref().is_some_and(|waiting| waiting.room == room) {
            *pending = None;
        }
        return EmbedGate::Send;
    }
    if pending
        .as_ref()
        .is_some_and(|waiting| waiting.room == room && waiting.body == body)
    {
        *pending = None;
        return EmbedGate::Send;
    }
    *pending = Some(PendingEmbedSend {
        room: room.to_owned(),
        body: body.to_owned(),
    });
    EmbedGate::Confirm
}

/// Converts `apng` to a GIF at `resolution`×`resolution` and writes it to
/// the temporary sticker directory, returning it as a staged `.gif` file
/// that fits `upload_limit`.
#[cfg(test)]
pub(super) fn stage_apng_gif(
    apng: &[u8],
    name: &str,
    resolution: u32,
    upload_limit: u64,
) -> Result<chat::Staged, String> {
    crate::plugins::fake_nitro::stage_sticker_gif(apng, name, resolution, upload_limit)
}

/// The server the room `id` names, if it is in one: a DM's room names `@me`
/// where a server's names its id, and a DM has no server stickers.
pub(super) fn room_server(id: &str) -> Option<String> {
    let (guild, _) = discord::parse_room(id)?;
    guild
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| guild.to_owned())
}

/// The pictures of a collection's stickers, at the size the picker's tiles
/// show them.
fn pictures(collection: &StickerCollection) -> impl Iterator<Item = String> + '_ {
    collection
        .stickers
        .iter()
        .map(|sticker| sticker.picture.clone())
}

#[cfg(test)]
mod tests {
    use super::{
        EmbedGate, PendingEmbedSend, PlaceUses, SEARCH_RESULTS, ServerStickers, StickerPicker,
        confirm_embed_send, room_server, stage_apng_gif,
    };
    use crate::chat::{Sticker, StickerCollection};

    fn sticker(id: &str, name: &str, tags: &str) -> Sticker {
        Sticker {
            id: id.into(),
            name: name.into(),
            tags: tags.into(),
            ..Sticker::default()
        }
    }

    fn picker() -> StickerPicker {
        StickerPicker {
            // The list's order is kept, whatever the names are.
            servers: ["Zed", "Alpha", "Mid"]
                .into_iter()
                .enumerate()
                .map(|(index, name)| ServerStickers {
                    id: format!("{index}"),
                    name: name.into(),
                    stickers: vec![sticker(&format!("10{index}"), &format!("{name} one"), "")],
                })
                .collect(),
            packs: vec![
                StickerCollection {
                    id: "p1".into(),
                    name: "Wumpus Beyond".into(),
                    cover: "202".into(),
                    stickers: vec![
                        sticker("201", "Smile", "wumpus, smile, grin, :D"),
                        sticker("202", "Love", "wumpus, heart, <3"),
                    ],
                },
                StickerCollection {
                    id: "p2".into(),
                    name: "Chaos Cat".into(),
                    cover: String::new(),
                    stickers: vec![sticker("301", "Wumpus lookalike", "cat")],
                },
            ],
            ..StickerPicker::default()
        }
    }

    fn ids(picker: &StickerPicker) -> Vec<(String, Vec<String>)> {
        picker
            .listed(true)
            .into_iter()
            .map(|collection| {
                (
                    collection.id.to_owned(),
                    collection
                        .stickers
                        .iter()
                        .map(|(sticker, _)| sticker.id.clone())
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn the_rail_lists_servers_in_the_servers_order_then_discords_packs() {
        let mut picker = picker();
        let order = |picker: &StickerPicker| {
            ids(picker)
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&picker), ["0", "1", "2", "p1", "p2"]);
        // The open server comes first, the rest keep their order.
        picker.server_for = Some("2".into());
        assert_eq!(order(&picker), ["2", "0", "1", "p1", "p2"]);
    }

    #[test]
    fn a_pack_carries_its_cover_for_the_rail() {
        let picker = picker();
        let covers: Vec<(String, String)> = picker
            .listed(true)
            .into_iter()
            .map(|collection| (collection.id.to_owned(), collection.cover.to_owned()))
            .filter(|(id, _)| id.starts_with('p'))
            .collect();
        assert_eq!(
            covers,
            [("p1".into(), "202".into()), ("p2".into(), String::new())]
        );
    }

    #[test]
    fn a_search_finds_packs_by_name_and_stickers_by_name_and_tags() {
        let mut picker = picker();
        picker.servers[2].stickers[0].tags = "heart".into();
        picker.query = "wumpus".into();
        // The pack's name matches, and a name with the word first.
        let found = ids(&picker);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, SEARCH_RESULTS);
        assert_eq!(found[0].1, ["301", "201", "202"], "name, then pack");
        // A server sticker's tag finds it; a pack sticker's tags don't, as
        // Discord's client doesn't match them.
        picker.query = "heart".into();
        assert_eq!(ids(&picker)[0].1, ["102"]);
        // The word within a name finds it, as Discord's does.
        picker.query = "one".into();
        assert_eq!(ids(&picker)[0].1, ["100", "101", "102"]);
        // Those usable here come before those that need Nitro.
        picker.server_for = Some("1".into());
        assert_eq!(ids(&picker)[0].1, ["101", "100", "102"]);
        picker.query = "nothing like it".into();
        assert!(ids(&picker).is_empty());
    }

    #[test]
    fn favorites_and_most_used_come_from_the_discord_account() {
        let mut picker = picker();
        let now = crate::clock::now_ms();
        let used = |total: u32| PlaceUses {
            total,
            recent: vec![now; total as usize],
        };
        picker.discord_favorites = vec!["202".into(), "999".into(), "100".into()];
        picker.discord_used = vec![
            ("101".into(), used(2)),
            ("201".into(), used(9)),
            // One no server or pack has is left out, as Discord's client does.
            ("888".into(), used(30)),
        ];
        let listed = ids(&picker);
        assert_eq!(
            listed[0],
            ("favorites".into(), vec!["202".into(), "100".into()])
        );
        assert_eq!(
            listed[1],
            ("frequent".into(), vec!["201".into(), "101".into()])
        );
        // None used, none favourite: neither is listed, nor made up.
        let none = StickerPicker {
            discord_favorites: vec![],
            discord_used: vec![],
            ..picker
        };
        assert!(
            ids(&none)
                .iter()
                .all(|(id, _)| id != "favorites" && id != "frequent")
        );
    }

    #[test]
    fn a_dm_names_no_server_for_stickers() {
        // A server's room names the server before its channel; a DM's names
        // `@me`, which is no server to ask for stickers.
        assert_eq!(
            room_server("discord:1400000000000000100:1400000000000000102"),
            Some("1400000000000000100".into())
        );
        assert_eq!(room_server("discord:@me:1400000000000000120"), None);
        assert_eq!(room_server("matrix:!room:example.org"), None);
    }

    #[test]
    #[cfg(feature = "discord")]
    fn staff_tag_uses_guild_channel_thread_and_group_owner_data() {
        use crate::staff_tag::{TagPlace, TagType};
        use dislarp_discord::marked::MarkedServer;
        use dislarp_discord::ready::{Channel, Server, Thread};
        use dislarp_discord::service::{Conversation, Snapshot, Status};
        use std::sync::Arc;

        let mut app = crate::application::Application::default();
        let thread = Channel {
            id: "31".into(),
            name: "post".into(),
            parent: Some("21".into()),
            thread: Some(Box::new(Thread {
                owner: Some("creator".into()),
                ..Thread::default()
            })),
            ..Channel::default()
        };
        let server = MarkedServer::from(Server {
            id: "10".into(),
            name: "Test".into(),
            owner_id: Some("owner".into()),
            text_channels: vec![
                Channel {
                    id: "21".into(),
                    name: "general".into(),
                    ..Channel::default()
                },
                Channel {
                    id: "22".into(),
                    name: "forum".into(),
                    forum: Some(Box::new(dislarp_discord::forum::Forum::default())),
                    ..Channel::default()
                },
            ],
            threads: vec![
                thread,
                Channel {
                    id: "32".into(),
                    name: "forum post".into(),
                    parent: Some("22".into()),
                    thread: Some(Box::new(Thread {
                        owner: Some("poster".into()),
                        ..Thread::default()
                    })),
                    ..Channel::default()
                },
            ],
            ..Server::default()
        });
        app.discord = Some(Arc::new(Snapshot {
            status: Status::Online,
            user_id: Some("me".into()),
            servers: vec![server],
            conversations: vec![Arc::new(Conversation {
                id: "50".into(),
                name: "group".into(),
                group: true,
                owner: Some("gowner".into()),
                ..Conversation::default()
            })],
            ..Snapshot::default()
        }));
        crate::staff_tag::set_enabled(true);
        crate::staff_tag::set(crate::staff_tag::Settings::default());
        let owner = app
            .staff_tag_for("owner", "discord:10:21", false, TagPlace::Chat)
            .expect("server owner tag");
        assert_eq!(owner.tag_type, TagType::Owner);
        assert!(owner.use_crown);
        let thread = app
            .staff_tag_for("creator", "discord:10:31", false, TagPlace::Chat)
            .expect("thread creator tag");
        assert_eq!(thread.tag_type, TagType::ThreadCreator);
        let poster = app
            .staff_tag_for("poster", "discord:10:32", false, TagPlace::Chat)
            .expect("forum creator tag");
        assert_eq!(poster.tag_type, TagType::ForumCreator);
        let group = app
            .staff_tag_for("gowner", "discord:@me:50", false, TagPlace::Chat)
            .expect("group owner tag");
        assert_eq!(group.tag_type, TagType::GroupOwner);
        // A one-to-one DM has no group owner tag.
        assert!(
            app.staff_tag_for("gowner", "discord:@me:51", false, TagPlace::Chat)
                .is_none()
        );
        // Place gating comes from settings.
        let mut settings = crate::staff_tag::Settings::default();
        settings.tag_places.chat = false;
        crate::staff_tag::set(settings);
        assert!(
            app.staff_tag_for("owner", "discord:10:21", false, TagPlace::Chat)
                .is_none()
        );
        crate::staff_tag::set_enabled(false);
        assert!(
            app.staff_tag_for("owner", "discord:10:21", false, TagPlace::Chat)
                .is_none()
        );
        crate::staff_tag::set(crate::staff_tag::Settings::default());
    }

    #[test]
    fn an_apng_sticker_stages_as_a_gif_attachment() {
        let mut apng = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut apng, 4, 4);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_animated(2, 0).unwrap();
            let mut writer = encoder.write_header().unwrap();
            writer.set_frame_delay(1, 10).unwrap();
            writer.write_image_data(&[200; 4 * 4 * 4]).unwrap();
            writer.set_frame_delay(1, 10).unwrap();
            writer.write_image_data(&[100; 4 * 4 * 4]).unwrap();
            writer.finish().unwrap();
        }
        let staged = stage_apng_gif(&apng, "Waving hand!", 32, 1_000_000).expect("staged GIF");
        assert_eq!(
            staged.path.extension().and_then(|ext| ext.to_str()),
            Some("gif")
        );
        assert!(staged.name.ends_with(".gif"));
        assert!(staged.image);
        let bytes = std::fs::read(&staged.path).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let decoded = image::load_from_memory(&bytes).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (32, 32));
        let _ = std::fs::remove_file(&staged.path);
        // A non-APNG and a too-small limit are refused, and a refused file is
        // cleaned up rather than left in the temporary sticker folder.
        assert!(stage_apng_gif(b"not an apng", "bad", 32, 1_000_000).is_err());
        let big = format!("big-{}", uuid::Uuid::new_v4());
        assert!(stage_apng_gif(&apng, &big, 32, 8).is_err());
        let directory = std::env::temp_dir().join("dislarp-fake-nitro-stickers");
        assert!(
            !std::fs::read_dir(&directory)
                .into_iter()
                .flatten()
                .flatten()
                .any(|entry| { entry.file_name().to_string_lossy().contains(&big) })
        );
    }

    #[test]
    fn apng_sticker_picker_uses_real_attach_permission_and_upload_count() {
        use crate::application::{Action, Application, Effect};
        use crate::chat::{Command, DiscordCommand, Staged};
        use std::sync::Arc;
        let _guard = crate::plugins::fake_nitro::FAKE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        crate::plugins::fake_nitro::set_fake_nitro(true);
        crate::plugins::fake_nitro::set(crate::plugins::fake_nitro::Settings::default());
        let make_app = |can_attach: bool| {
            let mut app = Application::default();
            let mut room =
                super::super::preview::preview_room("discord:10:21", "general", false, 3);
            room.can_attach = can_attach;
            app.state.rooms.push(Arc::new(room));
            app.state.selected = Some("discord:10:21".into());
            app.state.room_ready = true;
            app.state.discord_online = true;
            app.state.stickers.servers.push(ServerStickers {
                id: "10".into(),
                name: "Other".into(),
                stickers: vec![Sticker {
                    id: "5".into(),
                    name: "Wave".into(),
                    format: 2,
                    ..Sticker::default()
                }],
            });
            app.state.stickers.server_for = Some("99".into());
            app.state.stickers.external = true;
            app
        };
        // Without Attach Files the APNG sticker is refused with the modal text.
        let mut app = make_app(false);
        let refused = app.dispatch(Action::PickSticker("5".into()));
        assert!(
            !refused
                .iter()
                .any(|effect| matches!(effect, Effect::Backend(_)))
        );
        assert_eq!(
            app.state.notice.as_deref(),
            Some(
                "You cannot send this message because you lack permission to attach files. Remove the sticker and try again."
            )
        );
        // With ten staged files the upload limit is reached and the sticker is
        // refused before any download starts.
        let mut app = make_app(true);
        let staged: Vec<Staged> = (0..crate::plugins::fake_nitro::MAX_UPLOADS)
            .map(|index| Staged {
                path: std::path::PathBuf::from(format!("/tmp/staged-{index}.png")),
                name: format!("staged-{index}.png"),
                size: 1,
                image: true,
                spoiler: false,
            })
            .collect();
        app.state.staged.insert("discord:10:21".into(), staged);
        let limited = app.dispatch(Action::PickSticker("5".into()));
        assert!(
            !limited
                .iter()
                .any(|effect| matches!(effect, Effect::Backend(_)))
        );
        assert_eq!(
            app.state.notice.as_deref(),
            Some("You have reached the maximum number of files.")
        );

        // With Attach Files and room to upload, the picker queues the async
        // APNG download/conversion/send command and closes.
        app.state.staged.remove("discord:10:21");
        let sent = app.dispatch(Action::PickSticker("5".into()));
        let command = sent
            .into_iter()
            .find_map(|effect| match effect {
                Effect::Backend(Command::Discord(command)) => Some(command),
                _ => None,
            })
            .expect("APNG upload command");
        assert!(matches!(
            command,
            DiscordCommand::FakeNitroStickerUpload {
                ref room,
                ref sticker_id,
                ref name,
                ref url,
                reply: None,
                quiet_reply: false,
                upload_limit,
            } if room == "discord:10:21"
                && sticker_id == "5"
                && name == "Wave"
                && url == "https://media.discordapp.net/stickers/5.png?size=160&name=Wave&lossless=true"
                && upload_limit > 0
        ));
        assert!(!app.state.stickers.open);
        crate::plugins::fake_nitro::set_fake_nitro(false);
        crate::plugins::fake_nitro::set(crate::plugins::fake_nitro::Settings::default());
    }

    #[test]
    fn sticker_links_confirm_once_without_embed_links() {
        use crate::application::{Action, Application, Effect};
        use crate::chat::{Command, Sticker};
        use std::sync::Arc;
        let _guard = crate::plugins::fake_nitro::FAKE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        crate::plugins::fake_nitro::set_fake_nitro(true);
        crate::plugins::fake_nitro::set(crate::plugins::fake_nitro::Settings::default());
        let mut app = Application::default();
        let mut room = super::super::preview::preview_room("discord:10:21", "general", false, 3);
        room.can_embed_links = false;
        app.state.rooms.push(Arc::new(room));
        app.state.selected = Some("discord:10:21".into());
        app.state.room_ready = true;
        app.state.discord_online = true;
        app.state.stickers.servers.push(ServerStickers {
            id: "10".into(),
            name: "Other".into(),
            stickers: vec![Sticker {
                id: "5".into(),
                name: "Wave".into(),
                format: 1,
                ..Sticker::default()
            }],
        });
        app.state.stickers.server_for = Some("99".into());
        app.state.stickers.external = true;
        let held = app.dispatch(Action::PickSticker("5".into()));
        assert!(
            !held
                .iter()
                .any(|effect| matches!(effect, Effect::Backend(_)))
        );
        assert_eq!(
            app.state.notice.as_deref(),
            Some(crate::plugins::fake_nitro::EMBED_CONFIRM_NOTICE)
        );
        assert!(app.pending_embed_send().is_some());
        let sent = app.dispatch(Action::PickSticker("5".into()));
        assert!(sent.iter().any(|effect| matches!(
            effect,
            Effect::Backend(Command::Send { room, body, .. })
                if room == "discord:10:21"
                    && body.contains("https://media.discordapp.net/stickers/5.png?size=160")
        )));
        assert!(app.pending_embed_send().is_none());
        crate::plugins::fake_nitro::set_fake_nitro(false);
        crate::plugins::fake_nitro::set(crate::plugins::fake_nitro::Settings::default());
    }

    #[test]
    fn embed_gate_only_holds_fake_nitro_content_without_embed_permission() {
        let _guard = crate::plugins::fake_nitro::FAKE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        crate::plugins::fake_nitro::set_fake_nitro(true);
        crate::plugins::fake_nitro::set(crate::plugins::fake_nitro::Settings::default());
        let body = "hi https://media.discordapp.net/emojis/9.gif?size=48";
        let mut pending: Option<PendingEmbedSend> = None;
        assert_eq!(
            confirm_embed_send(&mut pending, "room", body, false),
            EmbedGate::Confirm
        );
        assert_eq!(
            confirm_embed_send(&mut pending, "room", body, false),
            EmbedGate::Send
        );
        assert!(pending.is_none());
        crate::plugins::fake_nitro::set_fake_nitro(false);
    }
}
