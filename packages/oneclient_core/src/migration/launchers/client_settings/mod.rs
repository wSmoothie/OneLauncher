//! Brings a client's in-game setup over: which HUD elements are on, where
//! they sit and how they look, the crosshair, zoom, toggle sprint and the
//! other features OneClient has a mod for
//!
//! Lunar Client and Dawn each keep several settings profiles; every one
//! becomes a OneConfig profile of the same name in the game folder the
//! profile is poured into, and the one the player had active stays active.
//! Mods OneClient has no counterpart for are listed instead
//!
//! The launcher only reads and converts: the result is handed to the game
//! ([`hand_over`]), whose setup brings it in where the player can see it

mod crosshair;
mod dawn;
mod handoff;
mod keys;
mod lunar;
mod model;
mod mods;
mod oneconfig;

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::ExternalLauncher;

pub use handoff::{
    HANDOFF_DIR, HANDOFF_FORMAT, Handoff, HandoffProfile, HudBox, hand_over, handoff, handoff_path,
};
pub use model::*;
pub use oneconfig::{AppliedSettings, FileOp, PlannedProfile, SettingsPlan};

/// What the import screens tell the player before anything is copied
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClientSettingsSummary {
    /// Settings profile names, the active one first
    pub profiles: Vec<String>,
    /// Mods turned on in any profile that OneClient has nothing for yet
    pub unmatched: Vec<String>,
}

impl ClientSettingsSummary {
    pub fn of(profiles: &[SettingsProfile]) -> Option<Self> {
        if profiles.is_empty() {
            return None;
        }
        let mut unmatched: Vec<String> = profiles
            .iter()
            .flat_map(|p| p.unmatched.iter().cloned())
            .collect();
        unmatched.sort_by_key(|name| name.to_lowercase());
        unmatched.dedup();
        let mut names: Vec<&SettingsProfile> = profiles.iter().collect();
        names.sort_by_key(|p| !p.active);
        Some(Self {
            profiles: names.iter().map(|p| p.name.clone()).collect(),
            unmatched,
        })
    }
}

/// Every settings profile `launcher` keeps in `dir` (Lunar's
/// `settings/game`, Dawn's `feather` folder)
pub fn read(launcher: ExternalLauncher, dir: &Path) -> Vec<SettingsProfile> {
    match launcher {
        ExternalLauncher::Lunar => lunar::read_all(dir),
        // Dawn kept the Feather Client's settings files as they were
        ExternalLauncher::Dawn | ExternalLauncher::Feather => dawn::read_all(dir),
        _ => Vec::new(),
    }
}

/// Keeps the profiles named in `wanted`. When the active one goes, the
/// first that stays opens first instead
pub fn keep_profiles(profiles: &mut Vec<SettingsProfile>, wanted: &[String]) {
    profiles.retain(|p| wanted.contains(&p.name));
    if !profiles.iter().any(|p| p.active)
        && let Some(first) = profiles.first_mut()
    {
        first.active = true;
    }
}

/// Writes `profiles` into the OneConfig files of `game_dir`
pub async fn apply(
    profiles: &[SettingsProfile],
    game_dir: &Path,
) -> crate::LauncherResult<AppliedSettings> {
    oneconfig::write(profiles, game_dir).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, active: bool) -> SettingsProfile {
        SettingsProfile {
            name: name.to_string(),
            is_default: false,
            active,
            huds: Vec::new(),
            features: Features::default(),
            unmatched: Vec::new(),
        }
    }

    #[test]
    fn only_the_profiles_picked_come_along() {
        let mut profiles = vec![
            named("Default", false),
            named("1.8", true),
            named("SMP", false),
        ];
        keep_profiles(&mut profiles, &["Default".into(), "SMP".into()]);
        let kept: Vec<(&str, bool)> = profiles
            .iter()
            .map(|p| (p.name.as_str(), p.active))
            .collect();
        assert_eq!(
            kept,
            vec![("Default", true), ("SMP", false)],
            "the first left opens first"
        );

        let mut profiles = vec![named("Default", false), named("1.8", true)];
        keep_profiles(&mut profiles, &["1.8".into()]);
        assert!(profiles[0].active);
        keep_profiles(&mut profiles, &[]);
        assert!(profiles.is_empty());
    }

    /// Converts a real install into a folder of your choosing, for checking
    /// by hand, leaving the game's handoff file there too: `ONECLIENT_SETTINGS_FROM=<lunar|dawn>:<settings dir>` and
    /// `ONECLIENT_SETTINGS_TO=<game dir>`
    #[tokio::test]
    #[ignore = "reads and writes folders named in the environment"]
    async fn convert_a_real_install() {
        let from = std::env::var("ONECLIENT_SETTINGS_FROM").expect("ONECLIENT_SETTINGS_FROM");
        let to = std::env::var("ONECLIENT_SETTINGS_TO").expect("ONECLIENT_SETTINGS_TO");
        let (launcher, dir) = from.split_once(':').expect("<lunar|dawn>:<dir>");
        let launcher = match launcher {
            "lunar" => ExternalLauncher::Lunar,
            "dawn" => ExternalLauncher::Dawn,
            other => panic!("unknown launcher {other}"),
        };
        let profiles = read(launcher, Path::new(dir));
        assert!(!profiles.is_empty(), "no settings profiles in {dir}");
        println!("{:#?}", ClientSettingsSummary::of(&profiles));
        // What the game would be handed, then the result of carrying it out
        hand_over(launcher, &profiles, Path::new(&to))
            .await
            .unwrap();
        let applied = apply(&profiles, Path::new(&to)).await.unwrap();
        println!("{applied:#?}");
    }
}
