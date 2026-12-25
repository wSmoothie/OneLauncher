//! Imports instances from third-party launchers: Prism and its MultiMC
//! relatives and the Modrinth App
//!
//! An imported instance normally becomes its own isolated cluster with its
//! content registered in the package store. Any instance can instead be
//! poured into one of OneClient's own clusters (see
//! [`ImportChoices::into_cluster`]): its worlds, servers and settings come
//! along, its mods stay behind

mod archive;
mod import;
mod ini;
mod java;
pub mod modrinth_app;
mod nbt_peek;
mod parts;
pub mod prism;
mod screen;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{LauncherError, LauncherResult};
use oneclient_common::domain::{ContentType, GameLoader, ProviderId};

pub use archive::{
    InstanceArchive, discard_instance_archive, is_instance_archive, open_instance_archive,
    sweep_instance_archives,
};
pub use import::{ExternalImportReport, ImportChoices, alternative_version_id, import_instance};
pub use parts::{Part, PartSet};
pub use screen::{
    FlaggedImportMod, ImportAlternative, ImportBadModCheck, ScreenedInstance, UnpublishedCheck,
    UnpublishedFile, check_import_bad_mods, find_unpublished_mods, instance_mods_stamp,
    screen_instances, screen_modpack_file,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExternalLauncher {
    Prism,
    PolyMc,
    MultiMc,
    ModrinthApp,
}

impl ExternalLauncher {
    pub const ALL: &[Self] = &[
        Self::Prism,
        Self::PolyMc,
        Self::MultiMc,
        Self::ModrinthApp,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Prism => "prism",
            Self::PolyMc => "polymc",
            Self::MultiMc => "multimc",
            Self::ModrinthApp => "modrinth_app",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Prism => "Prism Launcher",
            Self::PolyMc => "PolyMC",
            Self::MultiMc => "MultiMC",
            Self::ModrinthApp => "Modrinth App",
        }
    }

    /// Whether players come from here for the product's own built-in
    /// features (a client) or for instances they made themselves (a
    /// launcher). Decides the import screens' wording, grouping and
    /// defaults; where each instance goes is still decided per instance
    pub fn kind(self) -> SourceKind {
        match self {
            // The Minecraft Launcher and its look-alikes run versions and
            // loaders the player picked and add no features of their own;
            // their vanilla installs still go into OneClient's versions per
            // instance (`ImportHints::client_profile`)
            Self::Prism
            | Self::PolyMc
            | Self::MultiMc
            | Self::ModrinthApp => SourceKind::Launcher,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceKind {
    /// Players run its built-in features; its versions become OneClient's own
    Client,
    /// Players keep instances of their own there, each with its mod list
    Launcher,
}

/// Only the overrides the source instance actually set; anything left `None`
/// falls back to OneClient's global settings
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExternalSettings {
    pub mem_max: Option<u32>,
    pub jvm_args: Option<String>,
    pub env: Vec<(String, String)>,
    pub resolution: Option<(u32, u32)>,
    pub fullscreen: Option<bool>,
    pub hook_pre: Option<String>,
    pub hook_wrapper: Option<String>,
    pub hook_post: Option<String>,
    /// The Java major the instance ran on, when the source records one;
    /// `jvm_args` were written for it
    pub java_major: Option<u32>,
}

impl ExternalSettings {
    pub(super) fn drop_commands(&mut self) {
        self.hook_pre = None;
        self.hook_wrapper = None;
        self.hook_post = None;
        self.env.clear();
        self.jvm_args = None;
    }

    /// Nothing to write into a settings profile; `java_major` describes the
    /// source rather than being a setting itself
    pub fn is_empty(&self) -> bool {
        *self
            == Self {
                java_major: self.java_major,
                ..Self::default()
            }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LinkedPack {
    pub provider: ProviderId,
    pub project_id: String,
    pub version_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExternalInstance {
    pub launcher: ExternalLauncher,
    /// Source-local key (Prism folder name, Modrinth profile path)
    pub id: String,
    pub name: String,
    /// The `.minecraft` the game ran in
    pub game_dir: PathBuf,
    pub mc_version: String,
    pub loader: GameLoader,
    pub loader_version: Option<String>,
    pub icon: Option<PathBuf>,
    pub notes: Option<String>,
    pub groups: Vec<String>,
    pub played_secs: u64,
    pub settings: ExternalSettings,
    pub linked_pack: Option<LinkedPack>,
    #[serde(default)]
    pub unsupported_loader: Option<String>,
    #[serde(default)]
    pub skipped_parts: Vec<String>,
    #[serde(default)]
    pub layout: GameLayout,
    #[serde(default)]
    pub hints: ImportHints,
}

/// How a launcher spreads one profile over the disk, for the ones that do
/// not keep everything in `game_dir` the way Prism and Modrinth do
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GameLayout {
    /// Where a kind of content is read from instead of `game_dir/<folder>`
    /// (Lunar keeps a version's mods in `mods/fabric-<version>`, its shaders
    /// in `shaders`)
    pub content_dirs: Vec<(ContentType, PathBuf)>,
    /// A folder the profile shares with others (Lunar's `.minecraft`, a Dawn
    /// sync group). Its worlds and settings are laid down first and the
    /// profile's own files win over them; its content folders are not read
    pub shared_dir: Option<PathBuf>,
    pub exclude: Vec<String>,
    /// `(source, relative destination)` copied only where the profile has
    /// no file of its own (Dawn keeps synced options in
    /// `feather/mc_options_v2.txt`)
    pub fallback_files: Vec<(PathBuf, String)>,
    /// The client's own in-game settings (Lunar's `settings/game`, Dawn's
    /// `feather` folder), brought over when the profile goes into one of
    /// OneClient's versions with its setup
    #[serde(default)]
    pub settings_dir: Option<PathBuf>,
}

impl GameLayout {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// What the import screens show and pick defaults from; nothing here
/// changes what an import copies
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ImportHints {
    /// Runs the client's built-in features and nothing of the player's own,
    /// so OneClient's own cluster for the version is its closest match
    pub client_profile: bool,
    /// Unix seconds
    pub last_played: Option<i64>,
    pub mods: usize,
    pub resource_packs: usize,
    pub shaders: usize,
    pub worlds: usize,
    /// A wide picture the launcher shows for the profile (Lunar's featured
    /// image), drawn behind the profile on the import screens
    pub banner: Option<PathBuf>,
    /// Added to the launcher but never downloaded: the import fetches the
    /// linked modpack instead of copying files
    pub not_installed: bool,
    /// The client whose logo marks the profile, when it is not the
    /// launcher's own (Lunar runs Badlion and plain vanilla profiles too)
    pub badge: Option<ExternalLauncher>,
    /// The icon the launcher's own list has for it, by the launcher's name
    /// for it: Prism's `grass`, the Minecraft Launcher's `Furnace` (or a
    /// picture of the player's, as a `data:` address)
    pub builtin_icon: Option<String>,
    pub poster: Option<PathBuf>,
    /// The loader the launcher says the profile runs, when the import takes
    /// it as plain (Dawn's own features ride on Fabric)
    pub shown_loader: Option<GameLoader>,
    /// The picture the launcher shows for it, drawn for the import screens
    /// alone: unlike `icon`, the imported instance doesn't get it
    pub drawn_icon: Option<PathBuf>,
}

pub type InstanceKey = (PathBuf, String);

impl ExternalInstance {
    /// Tells this profile from every other one found. The launcher is part of
    /// it: Badlion and Feather both list `1.8.9` in the same `.minecraft`
    pub fn key(&self) -> InstanceKey {
        (
            self.game_dir.clone(),
            format!("{}/{}", self.launcher.id(), self.id),
        )
    }

    pub fn content_dir(&self, content_type: ContentType) -> PathBuf {
        self.layout
            .content_dirs
            .iter()
            .find(|(ty, _)| *ty == content_type)
            .map_or_else(
                || self.game_dir.join(content_type.folder_name()),
                |(_, dir)| dir.clone(),
            )
    }

    /// Fills in [`ImportHints`] counts and a last-played time from the disk,
    /// for launchers that do not record one
    pub async fn fill_hints(&mut self) {
        let count = |dir: PathBuf, want: fn(&std::fs::DirEntry) -> bool| async move {
            tokio::task::spawn_blocking(move || {
                std::fs::read_dir(dir)
                    .map(|entries| entries.flatten().filter(want).count())
                    .unwrap_or(0)
            })
            .await
            .unwrap_or(0)
        };
        let is_jar = |e: &std::fs::DirEntry| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.ends_with(".jar") || name.ends_with(".jar.disabled")
        };
        // The game also reads a zip right in the mods folder
        let is_mod = |e: &std::fs::DirEntry| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            let name = name.strip_suffix(".disabled").unwrap_or(&name);
            name.ends_with(".jar") || name.ends_with(".zip")
        };
        let is_pack = |e: &std::fs::DirEntry| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.ends_with(".zip") || name.ends_with(".zip.disabled") || e.path().is_dir()
        };
        let is_world = |e: &std::fs::DirEntry| e.path().join("level.dat").is_file();

        // Older Forge also loads the folder named for the game's version
        let mods = self.content_dir(ContentType::Mod);
        self.hints.mods =
            count(mods.join(&self.mc_version), is_jar).await + count(mods, is_mod).await;
        self.hints.resource_packs =
            count(self.content_dir(ContentType::ResourcePack), is_pack).await;
        self.hints.shaders = count(self.content_dir(ContentType::Shader), is_pack).await;
        self.hints.worlds = count(self.game_dir.join("saves"), is_world).await;
        if let Some(shared) = &self.layout.shared_dir {
            self.hints.worlds += count(shared.join("saves"), is_world).await;
        }

        if self.hints.last_played.is_none() {
            let options = self.game_dir.join("options.txt");
            self.hints.last_played = modified_secs(&options).await;
        }
    }
}

pub(crate) async fn modified_secs(path: &Path) -> Option<i64> {
    let modified = tokio::fs::metadata(path).await.ok()?.modified().ok()?;
    let secs = modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    i64::try_from(secs).ok()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalDetection {
    pub launcher: ExternalLauncher,
    pub root: PathBuf,
    pub instances: Vec<ExternalInstance>,
    #[serde(default)]
    pub problem: Option<String>,
}

impl ExternalDetection {
    fn unreadable(launcher: ExternalLauncher, root: PathBuf, err: &LauncherError) -> Self {
        Self {
            launcher,
            root,
            instances: Vec::new(),
            problem: Some(err.to_string()),
        }
    }

    /// Whether `other` is this same install, so one picked by hand is not
    /// listed a second time next to its detected self. Several launchers
    /// can be picked by more than one of their folders (`Instances` inside
    /// CurseForge's, `.minecraft` inside PCL's), so holding nothing but
    /// profiles already listed here counts too
    pub fn covers(&self, other: &Self) -> bool {
        self.launcher == other.launcher
            && (same_folder(&self.root, &other.root)
                || (!other.instances.is_empty() && other.instances.iter().all(|i| self.lists(i))))
    }

    fn lists(&self, instance: &ExternalInstance) -> bool {
        self.launcher == instance.launcher
            && self.instances.iter().any(|ours| {
                ours.id == instance.id && same_folder(&ours.game_dir, &instance.game_dir)
            })
    }
}

/// Every install found on this machine, each launcher at most once per root
///
/// A launcher that cannot be read is logged and skipped so one corrupt
/// install never hides the others
#[tracing::instrument]
pub async fn detect_all() -> Vec<ExternalDetection> {
    let mut found = Vec::new();

    for (launcher, root) in prism::default_roots() {
        if found.iter().any(|d: &ExternalDetection| d.root == root) {
            continue;
        }
        match prism::detect_at(launcher, &root).await {
            Ok(Some(detection)) if !detection.instances.is_empty() => found.push(detection),
            Ok(_) => {}
            Err(err) => {
                tracing::warn!(root = %root.display(), error = %err, "could not read {} install", launcher.display_name());
                found.push(ExternalDetection::unreadable(launcher, root, &err));
            }
        }
    }

    if let Some(root) = modrinth_app::default_root() {
        let detected = modrinth_app::detect_at(&root).await;
        push_detection(&mut found, ExternalLauncher::ModrinthApp, root, detected);
    }

    for detection in &mut found {
        for instance in &mut detection.instances {
            instance.fill_hints().await;
        }
    }

    found
}

fn push_detection(
    found: &mut Vec<ExternalDetection>,
    launcher: ExternalLauncher,
    root: PathBuf,
    detected: LauncherResult<Option<ExternalDetection>>,
) {
    match detected {
        Ok(Some(mut detection)) => {
            // HMCL's own list and the regular `.minecraft` can both name the
            // same profiles
            detection
                .instances
                .retain(|instance| !found.iter().any(|d| d.lists(instance)));
            if !detection.instances.is_empty() {
                found.push(detection);
            }
        }
        Ok(None) => {}
        Err(err) => {
            tracing::warn!(root = %root.display(), error = %err, "could not read {} install", launcher.display_name());
            found.push(ExternalDetection::unreadable(launcher, root, &err));
        }
    }
}

/// For portable installs the user points at by hand
#[tracing::instrument]
pub async fn detect_folder(root: PathBuf) -> LauncherResult<Option<ExternalDetection>> {
    let mut detection = if modrinth_app::looks_like_root(&root) {
        modrinth_app::detect_at(&root).await?
    } else if let Some(launcher) = prism::looks_like_root(&root) {
        prism::detect_at(launcher, &root).await?
    } else {
        None
    };
    if let Some(detection) = &mut detection {
        for instance in &mut detection.instances {
            instance.fill_hints().await;
        }
    }
    Ok(detection)
}

/// Whether two paths are the same folder however they are spelled (case,
/// separators, a trailing slash, links)
fn same_folder(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// What clients leave in a `.minecraft` they share with other launchers;
/// none of it is the player's game, whichever launcher is being imported
const CLIENT_LEFTOVERS: &[&str] = &[
    "feather",
    "feather-mods",
    "feather-versions",
    "BLClient-*",
    "badlion_settings.json",
    "labymod-neo",
    "sklauncher",
    ".ichor",
    "optionsLC.txt",
    "GPUCache",
];

/// Whether the whole drive `dir` is on is missing. Windows loses the drive's
/// root; elsewhere the folders drives are mounted in are what is left
pub(super) fn drive_gone(dir: &Path) -> bool {
    dir.is_absolute()
        && match dir.ancestors().find(|ancestor| ancestor.exists()) {
            Some(nearest) => !cfg!(windows) && nearest != dir && holds_drives(nearest),
            None => true,
        }
}

/// Whether `dir`, or a folder around it, is a link to something that isn't
/// there, as when it leads to a drive that was unplugged
pub(super) fn broken_link(dir: &Path) -> bool {
    dir.ancestors()
        .any(|part| part.is_symlink() && !part.exists())
}

fn holds_drives(dir: &Path) -> bool {
    let parts: Vec<_> = dir
        .iter()
        .skip(1)
        .map(|part| part.to_string_lossy())
        .collect();
    let parts: Vec<&str> = parts.iter().map(AsRef::as_ref).collect();
    matches!(
        parts[..],
        [] | ["Volumes" | "mnt" | "media"] | ["media", _] | ["run", "media"] | ["run", "media", _]
    )
}

#[cfg(target_os = "linux")]
fn home_relative(path: &str) -> Option<PathBuf> {
    directories::BaseDirs::new().map(|dirs| dirs.home_dir().join(path))
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_same_folder_matches_however_it_is_spelled() {
        let a = polyio::tempdir().await.unwrap();
        let b = polyio::tempdir().await.unwrap();
        let root = a.dir_path();
        polyio::create_dir(root.join("sub")).await.unwrap();

        assert!(same_folder(root, &root.join(".")));
        assert!(same_folder(root, &root.join("sub").join("..")));
        #[cfg(windows)]
        assert!(same_folder(
            root,
            Path::new(&root.to_string_lossy().to_uppercase())
        ));
        assert!(!same_folder(root, b.dir_path()));
    }
}
