//! Writes settings profiles the way OneConfig (1.9) keeps them in a game
//! folder
//!
//! - `config/` is OneConfig's default profile, shown as "Default"; any other
//!   profile is a full stand-in for it at `profiles/<name>/`
//! - each HUD is its own file in `<profile>/huds/`, its `hudClass` naming
//!   the element; `hud-registry.json` lists the classes the profile already
//!   decided about, so OneConfig does not add their default copy back
//! - a mod's settings are `<profile>/<id>.json`; keys left out keep their
//!   values, so only the keys a mapping manages are merged in
//! - `oneconfig/profiles.json` names the active profile
//!
//! Anything replaced is copied to `oneconfig/backup/client-import-<time>/`
//! first, so a run can be undone by hand

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::model::SettingsProfile;
use super::mods;
use crate::LauncherResult;

/// The name OneConfig shows for `config/`
pub(super) const DEFAULT_PROFILE: &str = "Default";

/// What an import wrote, for the summary after setup
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedSettings {
    /// OneConfig profile names, the active one first
    pub profiles: Vec<String>,
    pub active: String,
    pub huds: usize,
    pub unmatched: Vec<String>,
    /// Where the files this run replaced were copied, if any were
    pub backup: Option<PathBuf>,
}

/// Every file one profile gets, relative to its folder
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ProfileFiles {
    /// `(file name in huds/, contents)`
    pub huds: Vec<(String, Map<String, Value>)>,
    /// HUD classes this profile decided about, shown or not
    pub known_huds: BTreeSet<String>,
    /// `<id>.json` → the keys to merge into it
    pub configs: BTreeMap<String, Map<String, Value>>,
    /// Mods OneConfig switches through `disabled-mods`: `true` turns one off
    pub disabled_mods: BTreeMap<String, bool>,
    /// Files outside OneConfig, read from `config/` whatever profile is
    /// active; only the active profile's are written
    pub global: Global,
}

/// What mods outside OneConfig read, and PolyPlus's first-run choices
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Global {
    /// `config/<file>` JSON merged in
    pub json: BTreeMap<String, Map<String, Value>>,
    /// `config/<file>` TOML lines (`key = value`) set
    pub toml: BTreeMap<String, Vec<(String, String)>>,
    /// `options.txt` lines (`key:value`) set
    pub options: Vec<(String, String)>,
    /// Empty files under `config/` whose presence tells a mod it was set up
    pub markers: Vec<String>,
    /// Keys merged into the active profile's PolyPlus config, so its
    /// in-game setup starts from what the player had
    pub polyplus: Map<String, Value>,
    /// VanillaHUD files moved off their vanilla spot; VanillaHUD puts any
    /// element not listed in `config/vanillahud-customized` back each tick
    pub vanilla_moved: Vec<String>,
}

/// VanillaHUD's last migration; below it, a start rewrites its HUD files
const VANILLAHUD_MIGRATION: &str = "17";

/// A OneConfig-safe folder name for a profile: no separators, no `$`, not
/// hidden, not empty
pub(super) fn folder_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | '$' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim_start_matches('.').trim().to_string();
    if cleaned.is_empty() {
        "Imported".to_string()
    } else {
        cleaned
    }
}

/// Profile names as they will be on disk: the source's default profile is
/// OneConfig's own, the others keep their names, made unique
pub(super) fn profile_names(profiles: &[SettingsProfile]) -> Vec<String> {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    taken.insert(DEFAULT_PROFILE.to_lowercase());
    let mut out = Vec::with_capacity(profiles.len());
    let mut default_used = false;
    for profile in profiles {
        if !default_used && profile.is_default {
            default_used = true;
            out.push(DEFAULT_PROFILE.to_string());
            continue;
        }
        let base = folder_name(&profile.name);
        let mut name = base.clone();
        let mut n = 2;
        while taken.contains(&name.to_lowercase()) {
            name = format!("{base} ({n})");
            n += 1;
        }
        taken.insert(name.to_lowercase());
        out.push(name);
    }
    out
}

/// A profile's folder under the game folder
fn profile_dir(game_dir: &Path, name: &str) -> PathBuf {
    if name == DEFAULT_PROFILE {
        game_dir.join("config")
    } else {
        game_dir.join("profiles").join(name)
    }
}

/// Merges `patch` over `base`, objects key by key
fn merge(base: &mut Map<String, Value>, patch: &Map<String, Value>) {
    for (key, value) in patch {
        match (base.get_mut(key), value) {
            (Some(Value::Object(existing)), Value::Object(incoming))
                if !incoming.contains_key("class") =>
            {
                merge(existing, incoming);
            }
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
}

struct Writer {
    game_dir: PathBuf,
    backup: PathBuf,
    backed_up: bool,
    /// Files this run already wrote, never worth a backup
    written: BTreeSet<PathBuf>,
}

impl Writer {
    async fn read_object(path: &Path) -> Option<Map<String, Value>> {
        let text = polyio::read_to_string(path).await.ok()?;
        match serde_json::from_str::<Value>(&text).ok()? {
            Value::Object(map) => Some(map),
            _ => None,
        }
    }

    /// Copies `path` aside before it is changed
    async fn keep(&mut self, path: &Path) -> LauncherResult<()> {
        if !self.written.insert(path.to_path_buf()) || !path.is_file() {
            return Ok(());
        }
        let Ok(relative) = path.strip_prefix(&self.game_dir) else {
            return Ok(());
        };
        let target = self.backup.join(relative);
        if target.exists() {
            return Ok(());
        }
        if let Some(parent) = target.parent() {
            polyio::create_dir_all(parent).await?;
        }
        polyio::copy(path, &target).await?;
        self.backed_up = true;
        Ok(())
    }

    async fn write_json(&mut self, path: &Path, value: &Map<String, Value>) -> LauncherResult<()> {
        self.keep(path).await?;
        if let Some(parent) = path.parent() {
            polyio::create_dir_all(parent).await?;
        }
        let text = serde_json::to_string_pretty(value)?;
        polyio::write(path, text.into_bytes()).await?;
        Ok(())
    }

    async fn merge_json(&mut self, path: &Path, patch: &Map<String, Value>) -> LauncherResult<()> {
        let mut base = Self::read_object(path).await.unwrap_or_default();
        let before = base.clone();
        merge(&mut base, patch);
        if base != before || !path.is_file() {
            self.write_json(path, &base).await?;
        }
        Ok(())
    }

    /// Lays one profile's files down. HUDs of the classes this import
    /// manages that are already there go (to the backup) first, so nothing
    /// shows twice
    async fn write_profile(&mut self, dir: &Path, files: &ProfileFiles) -> LauncherResult<()> {
        let huds_dir = dir.join("huds");
        let fixed: BTreeSet<&str> = files
            .huds
            .iter()
            .filter(|(name, _)| mods::is_fixed_hud_file(name))
            .map(|(name, _)| name.as_str())
            .collect();
        if let Ok(mut entries) = polyio::read_dir(&huds_dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                if fixed.contains(name.as_str()) || !path.is_file() {
                    continue;
                }
                let class = Self::read_object(&path).await.and_then(|map| {
                    map.get("hudClass")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                });
                if class.is_some_and(|class| mods::is_replaceable_hud(&class)) {
                    self.keep(&path).await?;
                    polyio::remove_file(&path).await?;
                }
            }
        }

        for (name, hud) in &files.huds {
            let path = huds_dir.join(name);
            if mods::is_fixed_hud_file(name) {
                self.merge_json(&path, hud).await?;
            } else {
                self.write_json(&path, hud).await?;
            }
        }

        let registry_path = dir.join("hud-registry.json");
        let mut registry = Self::read_object(&registry_path).await.unwrap_or_default();
        let mut known: BTreeSet<String> = registry
            .get("knownHuds")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let before = known.len();
        known.extend(files.known_huds.iter().cloned());
        if known.len() != before || !registry_path.is_file() {
            registry.insert("knownHuds".into(), json!(known));
            registry
                .entry("knownGroups")
                .or_insert_with(|| Value::Array(Vec::new()));
            self.write_json(&registry_path, &registry).await?;
        }

        for (file, patch) in &files.configs {
            self.merge_json(&dir.join(file), patch).await?;
        }

        // Without its migration mark VanillaHUD treats the files above as
        // old ones and takes their positions away
        if files
            .huds
            .iter()
            .any(|(name, _)| mods::is_fixed_hud_file(name))
        {
            let mark = self.game_dir.join("config").join("vanillahud-migration");
            if !mark.exists() {
                self.write_text(&mark, VANILLAHUD_MIGRATION.to_string())
                    .await?;
            }
        }

        if !files.disabled_mods.is_empty() {
            let path = dir.join("disabled-mods");
            let text = polyio::read_to_string(&path).await.unwrap_or_default();
            let mut ids: BTreeSet<String> = text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect();
            for (id, disabled) in &files.disabled_mods {
                if *disabled {
                    ids.insert(id.clone());
                } else {
                    ids.remove(id);
                }
            }
            let mut out: String = ids.into_iter().collect::<Vec<_>>().join("\n");
            if !out.is_empty() {
                out.push('\n');
            }
            if out != text {
                self.write_text(&path, out).await?;
            }
        }
        Ok(())
    }

    async fn write_text(&mut self, path: &Path, text: String) -> LauncherResult<()> {
        self.keep(path).await?;
        if let Some(parent) = path.parent() {
            polyio::create_dir_all(parent).await?;
        }
        polyio::write(path, text.into_bytes()).await?;
        Ok(())
    }

    /// Sets `key<sep>value` lines in a flat text config, keeping the rest
    async fn set_lines(
        &mut self,
        path: &Path,
        sep: &str,
        pairs: &[(String, String)],
    ) -> LauncherResult<()> {
        let text = polyio::read_to_string(path).await.unwrap_or_default();
        let updated = set_lines(&text, sep, pairs);
        if updated != text {
            self.write_text(path, updated).await?;
        }
        Ok(())
    }

    /// What only one profile can say: files outside OneConfig, and
    /// PolyPlus's first-run choices in the profile that opens first
    async fn write_global(&mut self, active_dir: &Path, global: &Global) -> LauncherResult<()> {
        let config = self.game_dir.join("config");
        for (file, patch) in &global.json {
            self.merge_json(&config.join(file), patch).await?;
        }
        for (file, pairs) in &global.toml {
            self.set_lines(&config.join(file), " = ", pairs).await?;
        }
        if !global.options.is_empty() {
            let options = self.game_dir.join("options.txt");
            self.set_lines(&options, ":", &global.options).await?;
        }
        for marker in &global.markers {
            let path = config.join(marker);
            if !path.exists() {
                self.write_text(&path, String::new()).await?;
            }
        }
        if !global.vanilla_moved.is_empty() {
            let path = config.join("vanillahud-customized");
            let text = polyio::read_to_string(&path).await.unwrap_or_default();
            let mut names: BTreeSet<String> = text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect();
            let before = names.len();
            names.extend(global.vanilla_moved.iter().cloned());
            if names.len() != before {
                let mut out = names.into_iter().collect::<Vec<_>>().join("\n");
                out.push('\n');
                self.write_text(&path, out).await?;
            }
        }
        if !global.polyplus.is_empty() {
            self.merge_json(&active_dir.join("polyplus.json"), &global.polyplus)
                .await?;
        }
        Ok(())
    }
}

/// Replaces each `key<sep>...` line, appending keys not there yet
pub(super) fn set_lines(text: &str, sep: &str, pairs: &[(String, String)]) -> String {
    let key_sep = sep.trim();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for (key, value) in pairs {
        let line = format!("{key}{sep}{value}");
        let existing = lines.iter_mut().find(|l| {
            l.split_once(key_sep)
                .is_some_and(|(k, _)| k.trim() == key.as_str())
        });
        match existing {
            Some(existing) => *existing = line,
            None => lines.push(line),
        }
    }
    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Writes every profile into `game_dir` and makes the source's active one
/// OneConfig's active profile
pub(super) async fn write(
    profiles: &[SettingsProfile],
    game_dir: &Path,
) -> LauncherResult<AppliedSettings> {
    if profiles.is_empty() {
        return Ok(AppliedSettings::default());
    }
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let mut writer = Writer {
        game_dir: game_dir.to_path_buf(),
        backup: game_dir
            .join("oneconfig")
            .join("backup")
            .join(format!("client-import-{stamp}")),
        backed_up: false,
        written: BTreeSet::new(),
    };

    let names = profile_names(profiles);
    let active_index = profiles.iter().position(|p| p.active).unwrap_or(0);
    let mut applied = AppliedSettings::default();
    for (i, (profile, name)) in profiles.iter().zip(&names).enumerate() {
        let files = mods::render(profile);
        let dir = profile_dir(game_dir, name);
        if i == active_index {
            applied.huds = files
                .huds
                .iter()
                .filter(|(_, hud)| hud.get("hidden") != Some(&Value::Bool(true)))
                .count();
            writer.write_global(&dir, &files.global).await?;
        }
        writer.write_profile(&dir, &files).await?;
    }
    applied.active = names[active_index].clone();

    let mut state = serde_json::Map::new();
    state.insert(
        "activeProfile".into(),
        json!(if applied.active == DEFAULT_PROFILE {
            ""
        } else {
            applied.active.as_str()
        }),
    );
    let state_path = game_dir.join("oneconfig").join("profiles.json");
    let existing = Writer::read_object(&state_path).await;
    let mut full = existing.unwrap_or_else(|| {
        let mut defaults = Map::new();
        defaults.insert("ownedProfileSubdirs".into(), json!(["huds"]));
        defaults.insert("profileIcons".into(), json!([]));
        defaults.insert("profileSpecificControls".into(), json!(true));
        defaults.insert("favoriteProfiles".into(), json!([]));
        defaults
    });
    merge(&mut full, &state);
    writer.write_json(&state_path, &full).await?;

    let mut ordered: Vec<String> = names.clone();
    ordered.sort_by_key(|name| *name != applied.active);
    ordered.dedup();
    applied.profiles = ordered;
    let mut unmatched: Vec<String> = profiles
        .iter()
        .flat_map(|p| p.unmatched.iter().cloned())
        .collect();
    unmatched.sort_by_key(|name| name.to_lowercase());
    unmatched.dedup();
    applied.unmatched = unmatched;
    applied.backup = writer.backed_up.then_some(writer.backup);
    tracing::info!(
        profiles = applied.profiles.len(),
        active = %applied.active,
        huds = applied.huds,
        "brought the client's HUD and mod settings over"
    );
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migration::launchers::client_settings::model::Features;

    fn profile(name: &str, is_default: bool, active: bool) -> SettingsProfile {
        SettingsProfile {
            name: name.to_string(),
            is_default,
            active,
            huds: Vec::new(),
            features: Features::default(),
            unmatched: Vec::new(),
        }
    }

    #[test]
    fn folder_names_are_safe_for_oneconfig() {
        assert_eq!(folder_name("1.8"), "1.8");
        assert_eq!(folder_name("  Bed/Wars $ "), "Bed-Wars -");
        assert_eq!(folder_name(".hidden"), "hidden");
        assert_eq!(folder_name("   "), "Imported");
    }

    #[test]
    fn the_default_profile_is_oneconfigs_own_and_names_stay_unique() {
        let names = profile_names(&[
            profile("Default", true, false),
            profile("Hypixel", false, false),
            profile("default", false, false),
            profile("Hypixel", false, true),
        ]);
        assert_eq!(
            names,
            vec!["Default", "Hypixel", "default (2)", "Hypixel (2)"]
        );
    }

    #[test]
    fn flat_configs_change_only_the_lines_asked_for() {
        let toml = "heartBlink = true\nmultiplier = 1.0\n";
        let out = set_lines(
            toml,
            " = ",
            &[
                ("multiplier".into(), "0.0".into()),
                ("configVersion".into(), "1".into()),
            ],
        );
        assert_eq!(
            out,
            "heartBlink = true\nmultiplier = 0.0\nconfigVersion = 1\n"
        );

        let options = "version:3955\nkey_key.attack:key.mouse.left\n";
        let out = set_lines(options, ":", &[("toggleSprint".into(), "true".into())]);
        assert_eq!(
            out,
            "version:3955\nkey_key.attack:key.mouse.left\ntoggleSprint:true\n"
        );
        assert_eq!(set_lines("", ":", &[("a".into(), "b".into())]), "a:b\n");
    }

    #[test]
    fn merging_keeps_keys_it_does_not_touch() {
        let mut base = json!({"a": 1, "nested": {"x": 1, "y": 2}, "color": {"class": "C", "value": [1, 2, 3, 4]}})
            .as_object()
            .unwrap()
            .clone();
        let patch =
            json!({"nested": {"y": 3}, "color": {"class": "C", "value": [9, 9, 9, 9]}, "b": true});
        merge(&mut base, patch.as_object().unwrap());
        assert_eq!(
            Value::Object(base),
            json!({"a": 1, "nested": {"x": 1, "y": 3}, "color": {"class": "C", "value": [9, 9, 9, 9]}, "b": true})
        );
    }
}
