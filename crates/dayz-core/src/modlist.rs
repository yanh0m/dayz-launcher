//! The mod list a server needs, enriched with Steam Workshop metadata.
//!
//! Two sources are merged:
//! * `A2S_RULES` (via [`crate::rules`]) — authoritative *which* mods, but only
//!   id + in-game name, and only if the server answers the query.
//! * `ISteamRemoteStorage/GetPublishedFileDetails` (via [`crate::workshop`]) —
//!   display name, size, update time, preview image and Workshop URL.
//!
//! The local [`ModLibrary`] adds the installed/disabled/missing state. The
//! result is what both the details panel and the CLI render.

use crate::mods::{ModLibrary, ModSource};
use crate::rules::ServerRules;
use crate::workshop::{WorkshopCache, WorkshopItem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModState {
    Installed,
    Disabled,
    Missing,
}

impl ModState {
    pub fn label(self) -> &'static str {
        match self {
            ModState::Installed => "Installed",
            ModState::Disabled => "Disabled",
            ModState::Missing => "Missing",
        }
    }
}

/// One mod as needed by a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerMod {
    pub id: u64,
    pub name: String,
    /// Size reported by the Workshop API (0 when unknown).
    pub size: u64,
    /// `time_updated` in unix seconds (0 when unknown).
    pub updated: u64,
    pub preview_url: String,
    pub state: ModState,
    /// True when the Workshop API had metadata for this id.
    pub has_metadata: bool,
    /// Local install path, when present.
    pub path: Option<std::path::PathBuf>,
    /// Timestamp of the locally installed copy (Workshop manifest
    /// `timeupdated`, or the folder mtime). 0 when unknown.
    pub local_updated: u64,
    /// True when the Workshop has a newer revision than the local copy.
    pub outdated: bool,
}

impl ServerMod {
    pub fn workshop_url(&self) -> String {
        crate::workshop::workshop_url(self.id)
    }

    pub fn needs_download(&self) -> bool {
        self.state != ModState::Installed
    }

    /// Installed, but older than what the Workshop currently serves.
    /// Disabled copies are handled by [`ServerMod::needs_download`] instead.
    pub fn needs_update(&self) -> bool {
        self.outdated && self.state == ModState::Installed
    }
}

#[derive(Clone, Debug, Default)]
pub struct ServerModList {
    pub mods: Vec<ServerMod>,
    /// The server never answered `A2S_RULES`.
    pub unknown: bool,
    /// True when at least one item has Workshop metadata.
    pub enriched: bool,
}

impl ServerModList {
    pub fn is_empty(&self) -> bool {
        self.mods.is_empty()
    }

    pub fn missing(&self) -> Vec<&ServerMod> {
        self.mods
            .iter()
            .filter(|m| m.state == ModState::Missing)
            .collect()
    }

    /// Ids to hand to the Steam client: everything not fully installed.
    pub fn to_download(&self) -> Vec<u64> {
        self.mods
            .iter()
            .filter(|m| m.needs_download())
            .map(|m| m.id)
            .collect()
    }

    /// Ids whose local copy is older than the Workshop revision.
    pub fn to_update(&self) -> Vec<u64> {
        self.mods
            .iter()
            .filter(|m| m.needs_update())
            .map(|m| m.id)
            .collect()
    }

    /// Number of installed mods that have a newer Workshop revision.
    pub fn outdated_count(&self) -> usize {
        self.mods.iter().filter(|m| m.needs_update()).count()
    }

    pub fn total_size(&self) -> u64 {
        self.mods.iter().map(|m| m.size).sum()
    }

    pub fn is_ready(&self) -> bool {
        self.unknown || self.mods.iter().all(|m| m.state == ModState::Installed)
    }

    pub fn find(&self, id: u64) -> Option<&ServerMod> {
        self.mods.iter().find(|m| m.id == id)
    }

    /// Absolute paths of the installed mods, in server order (for `-mod=`).
    pub fn mod_paths(&self) -> Vec<std::path::PathBuf> {
        self.mods
            .iter()
            .filter(|m| m.state == ModState::Installed)
            .filter_map(|m| m.path.clone())
            .collect()
    }
}

/// Build the list from rules + local library, using whatever the cache already
/// knows. Call [`WorkshopCache::fill`] first for full metadata.
pub fn build(
    rules: Option<&ServerRules>,
    library: &ModLibrary,
    cache: Option<&WorkshopCache>,
) -> ServerModList {
    let Some(rules) = rules else {
        return ServerModList {
            unknown: true,
            ..Default::default()
        };
    };
    let mut list = ServerModList::default();
    for rule in rules.mods.iter().filter(|m| m.workshop_id > 0) {
        let id = rule.workshop_id;
        let installed = library.find(id);
        let state = match installed {
            Some(m) if m.enabled => ModState::Installed,
            Some(_) => ModState::Disabled,
            None => ModState::Missing,
        };
        let meta: Option<&WorkshopItem> = cache.and_then(|c| c.get(id));
        let name = meta
            .map(|m| m.title.clone())
            .filter(|t| !t.trim().is_empty())
            .or_else(|| {
                let n = rule.name.trim();
                (!n.is_empty()).then(|| n.to_string())
            })
            .or_else(|| installed.map(|m| m.name.clone()))
            .unwrap_or_else(|| format!("Workshop item {id}"));
        let has_metadata = meta.map(|m| m.is_available()).unwrap_or(false);
        if has_metadata {
            list.enriched = true;
        }
        let remote_updated = meta.map(|m| m.time_updated).unwrap_or(0);
        let local_updated = installed.map(|m| m.updated).unwrap_or(0);
        // Steam writes the Workshop `time_updated` it downloaded into
        // `appworkshop_221100.acf`; a strictly newer Workshop timestamp means
        // the local copy lags behind and would be rejected by the server.
        let outdated = state != ModState::Missing
            && has_metadata
            && remote_updated > 0
            && local_updated > 0
            && remote_updated > local_updated;
        list.mods.push(ServerMod {
            id,
            name,
            size: meta.map(|m| m.file_size).unwrap_or(0),
            updated: remote_updated,
            preview_url: meta.map(|m| m.preview_url.clone()).unwrap_or_default(),
            state,
            has_metadata,
            path: installed.map(|m| m.path.clone()),
            local_updated,
            outdated,
        });
    }
    // A server that answered rules without mods is a vanilla server, not an
    // unknown one: `unknown` stays false so the UI can say "no mods needed".
    list
}

/// Ids worth asking the Workshop API about.
pub fn ids_to_fetch(rules: Option<&ServerRules>) -> Vec<u64> {
    match rules {
        Some(rules) => {
            let mut ids = rules.mod_ids();
            ids.sort_unstable();
            ids.dedup();
            ids
        }
        None => Vec::new(),
    }
}

/// Where an installed mod came from, for the details panel.
///
/// `!Workshop` copies return `None`: the mod list does not advertise a
/// "game folder" source at all, it only lists the mods a server needs.
pub fn source_label(library: &ModLibrary, id: u64) -> Option<&'static str> {
    library.find(id).and_then(|m| match m.source {
        ModSource::Workshop => Some("创意工坊"),
        ModSource::GameFolder => None,
        ModSource::Local => Some("本地"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::{InstalledMod, ModSource};
    use crate::rules::DayzMod;
    use std::path::PathBuf;

    fn rules() -> ServerRules {
        ServerRules {
            mods: vec![
                DayzMod {
                    hash: 1,
                    workshop_id: 1559212036,
                    name: "CF".into(),
                },
                DayzMod {
                    hash: 2,
                    workshop_id: 42,
                    name: "".into(),
                },
                DayzMod {
                    hash: 3,
                    workshop_id: 77,
                    name: "Expansion".into(),
                },
                DayzMod {
                    hash: 4,
                    workshop_id: 0,
                    name: "no id".into(),
                },
            ],
            ..Default::default()
        }
    }

    fn library() -> ModLibrary {
        ModLibrary {
            mods: vec![
                InstalledMod {
                    id: 1559212036,
                    name: "Local CF".into(),
                    path: PathBuf::from("/w/1559212036"),
                    size: 10,
                    updated: 0,
                    source: ModSource::Workshop,
                    enabled: true,
                    order: 0,
                },
                InstalledMod {
                    id: 42,
                    name: "Local 42".into(),
                    path: PathBuf::from("/w/42"),
                    size: 10,
                    updated: 0,
                    source: ModSource::Workshop,
                    enabled: false,
                    order: 1,
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn unknown_without_rules() {
        let list = build(None, &library(), None);
        assert!(list.unknown);
        assert!(list.is_empty());
        assert!(list.to_download().is_empty());
    }

    #[test]
    fn vanilla_server_is_ready_and_not_unknown() {
        let list = build(Some(&ServerRules::default()), &library(), None);
        assert!(!list.unknown);
        assert!(list.is_empty());
        assert!(list.is_ready());
    }

    #[test]
    fn merges_state_names_and_metadata() {
        let mut cache = WorkshopCache::new();
        cache.insert(WorkshopItem {
            id: 1559212036,
            title: "Community Framework".into(),
            file_size: 538_560,
            time_updated: 1_700_000_000,
            preview_url: "https://example.invalid/cf.jpg".into(),
            result: 1,
            ..Default::default()
        });
        let list = build(Some(&rules()), &library(), Some(&cache));
        assert_eq!(list.mods.len(), 3, "id 0 must be skipped");
        assert!(list.enriched);

        let cf = list.find(1559212036).unwrap();
        assert_eq!(cf.name, "Community Framework");
        assert_eq!(cf.size, 538_560);
        assert_eq!(cf.state, ModState::Installed);
        assert!(cf.has_metadata);
        assert!(cf.workshop_url().contains("1559212036"));

        // No metadata: falls back to the local name, then the rule name.
        let second = list.find(42).unwrap();
        assert_eq!(second.name, "Local 42");
        assert_eq!(second.state, ModState::Disabled);

        let third = list.find(77).unwrap();
        assert_eq!(third.name, "Expansion");
        assert_eq!(third.state, ModState::Missing);
        assert!(!third.has_metadata);
    }

    #[test]
    fn download_list_covers_missing_and_disabled() {
        let list = build(Some(&rules()), &library(), None);
        let mut ids = list.to_download();
        ids.sort_unstable();
        assert_eq!(ids, vec![42, 77]);
        assert_eq!(list.missing().len(), 1);
        assert!(!list.is_ready());
        assert_eq!(
            list.mod_paths(),
            vec![PathBuf::from("/w/1559212036")],
            "only enabled mods are passed to -mod="
        );
    }

    #[test]
    fn fetch_ids_are_unique() {
        assert_eq!(ids_to_fetch(Some(&rules())), vec![42, 77, 1559212036]);
        assert!(ids_to_fetch(None).is_empty());
    }

    #[test]
    fn source_label_is_localised() {
        assert_eq!(source_label(&library(), 42), Some("创意工坊"));
        assert_eq!(source_label(&library(), 999), None);
    }

    #[test]
    fn game_folder_mods_have_no_source_label() {
        let library = ModLibrary {
            mods: vec![InstalledMod {
                id: 12_345,
                name: "Loose copy".into(),
                path: PathBuf::from("/d/!Workshop/Loose copy"),
                size: 1,
                updated: 0,
                source: ModSource::GameFolder,
                enabled: true,
                order: 0,
            }],
            ..Default::default()
        };
        assert_eq!(source_label(&library, 12_345), None);
    }

    #[test]
    fn flags_installed_mods_older_than_the_workshop() {
        let mut cache = WorkshopCache::new();
        cache.insert(WorkshopItem {
            id: 1559212036,
            title: "Community Framework".into(),
            time_updated: 1_700_000_000,
            result: 1,
            ..Default::default()
        });
        cache.insert(WorkshopItem {
            id: 42,
            title: "Disabled mod".into(),
            time_updated: 1_700_000_000,
            result: 1,
            ..Default::default()
        });
        let mut library = library();
        library.mods[0].updated = 1_600_000_000;
        library.mods[1].updated = 1_600_000_000;

        let list = build(Some(&rules()), &library, Some(&cache));
        let cf = list.find(1559212036).unwrap();
        assert!(cf.outdated);
        assert!(cf.needs_update());
        assert_eq!(cf.local_updated, 1_600_000_000);
        assert_eq!(cf.updated, 1_700_000_000);
        assert_eq!(list.to_update(), vec![1559212036]);
        assert_eq!(list.outdated_count(), 1);
        assert!(!list.to_download().contains(&1559212036));
        assert!(list.to_download().contains(&42));
        assert!(!list.find(42).unwrap().needs_update());
    }

    #[test]
    fn matching_stamps_mean_up_to_date() {
        let mut cache = WorkshopCache::new();
        cache.insert(WorkshopItem {
            id: 1559212036,
            title: "Community Framework".into(),
            time_updated: 1_700_000_000,
            result: 1,
            ..Default::default()
        });
        let mut library = library();
        library.mods[0].updated = 1_700_000_000;

        let list = build(Some(&rules()), &library, Some(&cache));
        assert!(!list.find(1559212036).unwrap().outdated);
        assert!(list.to_update().is_empty());
        assert_eq!(list.outdated_count(), 0);
    }

    #[test]
    fn unknown_local_stamp_never_claims_an_update() {
        let mut cache = WorkshopCache::new();
        cache.insert(WorkshopItem {
            id: 1559212036,
            title: "Community Framework".into(),
            time_updated: 1_700_000_000,
            result: 1,
            ..Default::default()
        });
        // library() has updated == 0 for every item.
        let list = build(Some(&rules()), &library(), Some(&cache));
        assert!(!list.find(1559212036).unwrap().outdated);
        assert!(list.to_update().is_empty());
    }
}
