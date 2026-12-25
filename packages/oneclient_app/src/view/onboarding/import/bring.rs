use oneclient_core::{ExternalLauncher, ImportSurvey, Part, PartFinding};

use super::ImportCtx;
use super::plan::SourcePlan;
use crate::i18n::{t, tf};

pub(crate) fn part_label(part: Part, launcher: ExternalLauncher) -> String {
    match part {
        Part::Worlds => t("oneclient.onboarding.import.parts.worlds").to_string(),
        Part::MapData => t("oneclient.onboarding.import.parts.map_data").to_string(),
        Part::FarTerrain => t("oneclient.onboarding.import.parts.far_terrain").to_string(),
        Part::Servers => t("oneclient.onboarding.import.parts.servers").to_string(),
        Part::Settings => t("oneclient.onboarding.import.parts.settings").to_string(),
        Part::ResourcePacks => t("oneclient.onboarding.import.parts.resource_packs").to_string(),
        Part::Shaders => t("oneclient.onboarding.import.parts.shaders").to_string(),
        Part::Screenshots => t("oneclient.onboarding.import.parts.screenshots").to_string(),
        Part::Replays => t("oneclient.onboarding.import.parts.replays").to_string(),
        Part::Schematics => t("oneclient.onboarding.import.parts.schematics").to_string(),
        Part::Mods => t("oneclient.onboarding.import.parts.mods").to_string(),
        Part::ModSettings => t("oneclient.onboarding.import.parts.mod_settings").to_string(),
        Part::ClientSettings => tf(
            "oneclient.onboarding.import.parts.client_settings",
            &[&launcher.display_name()],
        ),
        Part::Other => t("oneclient.onboarding.import.parts.other").to_string(),
    }
}

/// Which parts this source's picks can take at all: main versions never
/// take mods, their settings or other files; only they take HUD settings
pub(crate) fn applicable(part: Part, source: &SourcePlan) -> bool {
    let mains = source.selected().filter(|(_, p)| p.main.is_some()).count();
    let own = source.selected_count() - mains;
    if part.main_only() {
        return mains > 0;
    }
    part.fits_main() || own > 0
}

/// What the picks hold that can really be copied: parts a main version
/// takes from every pick, mods, mod settings and other files only from the
/// picks that stay instances of their own (`own`; `None` when there are
/// none). A main-bound instance's 400 mods are never counted or sized
pub(crate) fn eligible_survey(all: &ImportSurvey, own: Option<&ImportSurvey>) -> ImportSurvey {
    let mut findings: Vec<PartFinding> = all
        .findings
        .iter()
        .filter(|f| f.part.fits_main())
        .cloned()
        .collect();
    if let Some(own) = own {
        findings.extend(own.findings.iter().filter(|f| !f.part.fits_main()).cloned());
    }
    findings.sort_by_key(|f| Part::ALL.iter().position(|p| *p == f.part));
    let measured = all.total_bytes.is_some() && own.is_none_or(|own| own.total_bytes.is_some());
    let total_bytes = measured.then(|| findings.iter().filter_map(|f| f.bytes).sum());
    ImportSurvey {
        findings,
        total_bytes,
    }
}

pub(crate) fn copy_bytes(sizes: &ImportSurvey, source: &SourcePlan) -> u64 {
    sizes
        .findings
        .iter()
        .filter(|f| source.parts.contains(f.part) && applicable(f.part, source))
        .filter_map(|f| part_bytes(f, source))
        .sum()
}

fn part_bytes(finding: &PartFinding, source: &SourcePlan) -> Option<u64> {
    let left: u64 = if finding.part == Part::Other && source.parts.contains(Part::Other) {
        finding
            .largest
            .iter()
            .filter(|(name, _)| !source.brings_other(name))
            .map(|(_, bytes)| *bytes)
            .sum()
    } else {
        0
    };
    finding.bytes.map(|bytes| bytes.saturating_sub(left))
}

/// Whether going on would carry what the screen really found: the count is
/// in, and distant terrain, which is left out by default only when large,
/// has been sized (or the player decided themselves)
pub(crate) fn settled(ctx: &ImportCtx, source: &SourcePlan) -> bool {
    let Some(counts) = ctx.counts.as_ref() else {
        return false;
    };
    !source.terrain_pending(
        counts.get(Part::FarTerrain).is_some(),
        applicable(Part::FarTerrain, source),
        ctx.sizes.is_some(),
    )
}

/// The parts found that apply, in screen order. A client's HUD is not one
/// of them: it is handed to the game, whose own setup asks about it
pub(crate) fn shown_parts(survey: &ImportSurvey, source: &SourcePlan) -> Vec<Part> {
    survey
        .parts()
        .filter(|part| *part != Part::ClientSettings && applicable(*part, source))
        .collect()
}

/// What an import is worth doing for: the parts shown or, when there are
/// none, the HUD the game is handed
pub(crate) fn carried_parts(survey: &ImportSurvey, source: &SourcePlan) -> Vec<Part> {
    let shown = shown_parts(survey, source);
    if shown.is_empty()
        && survey.get(Part::ClientSettings).is_some()
        && applicable(Part::ClientSettings, source)
    {
        return vec![Part::ClientSettings];
    }
    shown
}
