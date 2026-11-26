//! Imports instances from third-party launchers (Prism and its MultiMC
//! relatives, the Modrinth App, the Minecraft Launcher, Lunar Client and Dawn)
//!
//! An imported instance normally becomes its own isolated cluster with its
//! content registered in the package store. A profile that only ran the
//! other client's built-in features can instead be poured into one of
//! OneClient's own clusters (see [`ImportChoices::into_cluster`])

mod archive;
pub mod client_settings;
pub mod dawn;
mod import;
mod ini;
mod java;
pub mod lunar;
pub mod minecraft_launcher;
pub mod modrinth_app;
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
pub use import::{
    ExternalImportReport, ImportChoices, ImportParts, alternative_version_id, import_instance,
};
pub use screen::{
    FlaggedImportMod, ImportAlternative, ScreenedInstance, UnpublishedCheck, UnpublishedFile,
    find_unpublished_mods, instance_mods_stamp, screen_instances, screen_modpack_file,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExternalLauncher {
    Prism,
    PolyMc,
    MultiMc,
    ModrinthApp,
    MinecraftLauncher,
    Lunar,
    Dawn,
}

impl ExternalLauncher {
    pub fn id(self) -> &'static str {
        match self {
            Self::Prism => "prism",
            Self::PolyMc => "polymc",
            Self::MultiMc => "multimc",
            Self::ModrinthApp => "modrinth_app",
            Self::MinecraftLauncher => "minecraft_launcher",
            Self::Lunar => "lunar",
            Self::Dawn => "dawn",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Prism => "Prism Launcher",
            Self::PolyMc => "PolyMC",
            Self::MultiMc => "MultiMC",
            Self::ModrinthApp => "Modrinth App",
            Self::MinecraftLauncher => "Minecraft Launcher",
            Self::Lunar => "Lunar Client",
            Self::Dawn => "Dawn",
        }
    }

    /// Clients whose players mostly run the built-in features rather than
    /// their own mod lists, so their profiles are offered a place in
    /// OneClient's own versions first
    pub fn is_client(self) -> bool {
        matches!(self, Self::MinecraftLauncher | Self::Lunar | Self::Dawn)
    }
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
    /// Top-level entries of `game_dir` that belong to the launcher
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
}

impl ExternalInstance {
    /// Where `content_type` lives for this profile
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
                    .map(|entries| entries.flatten().filter(|e| want(e)).count())
                    .unwrap_or(0)
            })
            .await
            .unwrap_or(0)
        };
        let is_jar = |e: &std::fs::DirEntry| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.ends_with(".jar") || name.ends_with(".jar.disabled")
        };
        let is_pack = |e: &std::fs::DirEntry| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.ends_with(".zip") || e.path().is_dir()
        };
        let is_world = |e: &std::fs::DirEntry| e.path().join("level.dat").is_file();

        self.hints.mods = count(self.content_dir(ContentType::Mod), is_jar).await;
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

/// Unix seconds a file was last written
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
    /// The client's in-game settings profiles, for Lunar and Dawn
    #[serde(default)]
    pub settings: Option<client_settings::ClientSettingsSummary>,
}

impl ExternalDetection {
    fn unreadable(launcher: ExternalLauncher, root: PathBuf, err: &LauncherError) -> Self {
        Self {
            launcher,
            root,
            instances: Vec::new(),
            problem: Some(err.to_string()),
            settings: None,
        }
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

    if let Some(root) = minecraft_launcher::default_root() {
        let detected = minecraft_launcher::detect_at(&root).await;
        push_detection(
            &mut found,
            ExternalLauncher::MinecraftLauncher,
            root,
            detected,
        );
    }

    for root in lunar::default_roots() {
        if found.iter().any(|d| same_folder(&d.root, &root)) {
            continue;
        }
        let detected = lunar::detect_at(&root).await;
        push_detection(&mut found, ExternalLauncher::Lunar, root, detected);
    }

    if let Some(root) = dawn::default_root() {
        let detected = dawn::detect_at(&root).await;
        push_detection(&mut found, ExternalLauncher::Dawn, root, detected);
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
        Ok(Some(detection)) if !detection.instances.is_empty() => found.push(detection),
        Ok(_) => {}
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
    } else if lunar::looks_like_root(&root) {
        lunar::detect_at(&root).await?
    } else if dawn::looks_like_root(&root) {
        dawn::detect_at(&root).await?
    } else if minecraft_launcher::looks_like_root(&root) {
        minecraft_launcher::detect_at(&root).await?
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

/// Whether two install roots are the same folder however they are spelled
/// (case, separators, a trailing slash, links), so one install picked by
/// hand is not listed a second time next to its detected self
pub fn same_folder(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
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
