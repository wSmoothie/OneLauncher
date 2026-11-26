//! Bring profiles over from the launchers already on this PC: Lunar Client,
//! Dawn, the Modrinth App, Prism and the Minecraft Launcher up front, every
//! other supported launcher on the "Find your launcher" page
//!
//! Three short screens on one route:
//! 1. where the player is coming from,
//! 2. for a client (Lunar, Dawn, the Minecraft Launcher), whether its
//!    profiles go into OneClient's own versions automatically: OneClient
//!    already brings the client-style features, so a Lunar "Minecraft 26"
//!    profile belongs in OneClient 26 rather than in a plain instance,
//! 3. everything else, each as an instance of its own.
//!
//! Nothing is copied until setup finishes

use std::collections::HashMap;

use freya::prelude::*;
use freya::router::RouterContext;
use oneclient_common::domain::GameLoader;
use oneclient_core::{
    ClientSettingsSummary, ExternalDetection, ExternalInstance, ExternalLauncher, ImportParts,
    detect_external_folder, same_external_folder,
};

use crate::AppAssets;
use crate::components::{
    ART_PREVIEW_EDGE, Button, Dropdown, DynamicArt, Icon, IconType, ScrollArea,
};
use crate::hooks::{
    Actions, ClusterBundles, ImportMode, ImportPicks, MergeTargets, external_launchers,
    onboarding_bundles_items, use_dispatch, use_external_launchers, use_onboarding_bundles,
    use_onboarding_selection,
};
use crate::i18n::{t, tf};
use crate::routes::Route;
use crate::theme::{colors, rounded, text_size};
use crate::ui::{border_all_color, relative_since};
use crate::view::onboarding::{
    StageSlide, onboarding_compact, onboarding_dense, step_heading, use_onboarding_flow,
    use_step_direction,
};

/// Recently played client modpacks come along by default; older ones wait
/// to be asked for
const RECENT_SECS: i64 = 30 * 86_400;

/// The bundle category that carries the client-style features (HUD mods,
/// keystrokes, toggle sprint) players coming from Lunar or Dawn expect
const CLIENT_CATEGORY: &str = "PvP";

const GRID_GAP: f32 = 12.;
const SUPPORTED_TILE_H: f32 = 36.;
const SUPPORTED_GAP: f32 = 6.;
const SUPPORTED_PAD: f32 = 10.;
const SUPPORTED_HEADER_H: f32 = 34.;
const SUPPORTED_TOP: f32 = 8.;
/// What a picker page spends outside its body: the onboarding bar, the
/// frame's padding, the heading and the Back/Next bar
const PAGE_CHROME_H: f32 = 310.;

pub(crate) fn import_key(instance: &ExternalInstance) -> String {
    format!(
        "{}|{}|{}",
        instance.launcher.id(),
        instance.id,
        instance.game_dir.display()
    )
}

/// The order players are offered launchers in: the featured ones, then
/// the rest by how many players use them
fn launcher_rank(launcher: ExternalLauncher) -> u8 {
    match launcher {
        ExternalLauncher::Lunar => 0,
        ExternalLauncher::Dawn => 1,
        ExternalLauncher::ModrinthApp => 2,
        ExternalLauncher::Prism => 3,
        ExternalLauncher::MinecraftLauncher => 4,
        ExternalLauncher::CurseForge => 5,
        ExternalLauncher::Badlion => 6,
        ExternalLauncher::Feather => 7,
        ExternalLauncher::LabyMod => 8,
        ExternalLauncher::TLauncher => 9,
        ExternalLauncher::AtLauncher => 10,
        ExternalLauncher::GdLauncher => 11,
        ExternalLauncher::FtbApp => 12,
        ExternalLauncher::SkLauncher => 13,
        ExternalLauncher::Technic => 14,
        ExternalLauncher::Hmcl => 15,
        ExternalLauncher::Pcl => 16,
        ExternalLauncher::Xmcl => 17,
        ExternalLauncher::LegacyLauncher => 18,
        ExternalLauncher::NoRisk => 19,
        ExternalLauncher::MultiMc => 20,
        ExternalLauncher::PolyMc => 21,
        ExternalLauncher::GdLauncherLegacy => 22,
        ExternalLauncher::BakaXl => 23,
        ExternalLauncher::Salwyrr => 24,
        ExternalLauncher::PvpLounge => 25,
        ExternalLauncher::Crystal => 26,
        ExternalLauncher::Polymerium => 27,
        ExternalLauncher::Pojav => 28,
    }
}

/// The launchers worth offering, in the order above, each listing what was
/// played last first
pub(crate) fn import_sources(found: Vec<ExternalDetection>) -> Vec<ExternalDetection> {
    let mut found: Vec<ExternalDetection> = found
        .into_iter()
        .filter(|d| d.instances.iter().any(|i| i.unsupported_loader.is_none()))
        .collect();
    for detection in &mut found {
        detection
            .instances
            .sort_by(|a, b| b.hints.last_played.cmp(&a.hints.last_played));
    }
    found.sort_by_key(|d| launcher_rank(d.launcher));
    found
}

/// What the step lists: the installs found on this PC plus any the player
/// pointed at by hand, each install once
pub(crate) fn onboarding_sources(
    found: Option<Vec<ExternalDetection>>,
    extra: &[ExternalDetection],
) -> Vec<ExternalDetection> {
    let mut all = found.unwrap_or_default();
    for added in extra {
        if !all
            .iter()
            .any(|d| same_external_folder(&d.root, &added.root))
        {
            all.push(added.clone());
        }
    }
    import_sources(all)
}

fn version_parts(version: &str) -> Vec<u32> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .map_while(|part| part.parse().ok())
        .collect()
}

/// `1.21.11` and `1.21.4` are both 1.21; `26.1.2` is 26.1
fn version_family(version: &str) -> Vec<u32> {
    version_parts(version).into_iter().take(2).collect()
}

/// OneClient's own cluster closest to the profile: its exact version, or
/// the newest one of the same family
pub(crate) fn merge_target<'a>(
    instance: &ExternalInstance,
    items: &'a [ClusterBundles],
) -> Option<&'a ClusterBundles> {
    if !instance.hints.client_profile || instance.unsupported_loader.is_some() {
        return None;
    }
    if let Some(exact) = items
        .iter()
        .find(|cb| cb.cluster.mc_version == instance.mc_version)
    {
        return Some(exact);
    }
    let family = version_family(&instance.mc_version);
    items
        .iter()
        .filter(|cb| !family.is_empty() && version_family(&cb.cluster.mc_version) == family)
        .max_by_key(|cb| version_parts(&cb.cluster.mc_version))
}

/// Whether a profile can go into one of OneClient's versions at all: it
/// runs the client's own features rather than a mod list of its own
pub(crate) fn can_merge(instance: &ExternalInstance) -> bool {
    instance.hints.client_profile && instance.unsupported_loader.is_none()
}

/// The newest OneClient version not newer than the profile, or the oldest
/// one there is, for a profile no version family matches
fn closest_version<'a>(
    instance: &ExternalInstance,
    items: &'a [ClusterBundles],
) -> Option<&'a ClusterBundles> {
    let wanted = version_parts(&instance.mc_version);
    items
        .iter()
        .filter(|cb| version_parts(&cb.cluster.mc_version) <= wanted)
        .max_by_key(|cb| version_parts(&cb.cluster.mc_version))
        .or_else(|| {
            items
                .iter()
                .min_by_key(|cb| version_parts(&cb.cluster.mc_version))
        })
}

/// Where a profile goes: the version the player picked, its automatic
/// match, or the closest OneClient version
pub(crate) fn chosen_target<'a>(
    instance: &ExternalInstance,
    items: &'a [ClusterBundles],
    targets: &MergeTargets,
) -> Option<&'a ClusterBundles> {
    if !can_merge(instance) {
        return None;
    }
    targets
        .get(&import_key(instance))
        .and_then(|id| items.iter().find(|cb| cb.cluster.id == *id))
        .or_else(|| merge_target(instance, items))
        .or_else(|| closest_version(instance, items))
}

/// Every profile of `main` that can go into OneClient's versions, played
/// last first
pub(crate) fn mergeable_profiles(main: &ExternalDetection) -> Vec<&ExternalInstance> {
    let mut all: Vec<&ExternalInstance> = main.instances.iter().filter(|i| can_merge(i)).collect();
    all.sort_by_key(|i| std::cmp::Reverse(i.hints.last_played));
    all
}

/// The profiles of `main` that go into OneClient's versions: for each
/// version, the one played on it most recently
pub(crate) fn matched_profiles<'a>(
    main: &'a ExternalDetection,
    items: &[ClusterBundles],
) -> Vec<&'a ExternalInstance> {
    let mut by_target: HashMap<i64, &ExternalInstance> = HashMap::new();
    for instance in &main.instances {
        let Some(target) = merge_target(instance, items) else {
            continue;
        };
        let newer = by_target.get(&target.cluster.id).is_none_or(|known| {
            instance.hints.last_played.unwrap_or(0) > known.hints.last_played.unwrap_or(0)
        });
        if newer {
            by_target.insert(target.cluster.id, instance);
        }
    }
    let mut matched: Vec<&ExternalInstance> = by_target.into_values().collect();
    matched.sort_by(|a, b| b.hints.last_played.cmp(&a.hints.last_played));
    matched
}

/// Whether a profile comes along as its own instance unless the player
/// says otherwise: everything from Prism, the Modrinth App and the other
/// instance launchers (their instances are what people keep there), and
/// the modpacks and modded profiles of clients that were played lately
fn extra_by_default(instance: &ExternalInstance, now: i64) -> bool {
    if instance.unsupported_loader.is_some() {
        return false;
    }
    if instance.launcher.keeps_instances() {
        return true;
    }
    !instance.hints.client_profile && now - instance.hints.last_played.unwrap_or(0) <= RECENT_SECS
}

/// Everything the step starts with once the player says where they come
/// from; `apply` is the "match my profiles automatically" answer
pub(crate) fn default_picks(
    sources: &[ExternalDetection],
    main: Option<ExternalLauncher>,
    apply: bool,
    items: &[ClusterBundles],
    now: i64,
) -> ImportPicks {
    let mut picks = ImportPicks::new();
    if let Some(main) = main
        && apply
        && let Some(detection) = sources.iter().find(|d| d.launcher == main)
    {
        for instance in matched_profiles(detection, items) {
            picks.insert(import_key(instance), ImportMode::Merge);
        }
    }
    for instance in sources.iter().flat_map(|d| &d.instances) {
        let key = import_key(instance);
        if !picks.contains_key(&key) && extra_by_default(instance, now) {
            picks.insert(key, ImportMode::Instance);
        }
    }
    picks
}

/// Every picked profile with where it goes, merges last and oldest first so
/// the most recently played settings are the ones left in place
pub(crate) fn planned_imports<'a>(
    sources: &'a [ExternalDetection],
    picks: &ImportPicks,
    items: &'a [ClusterBundles],
    targets: &MergeTargets,
) -> Vec<(&'a ExternalInstance, Option<&'a ClusterBundles>)> {
    let mut planned: Vec<(&ExternalInstance, Option<&ClusterBundles>)> = sources
        .iter()
        .flat_map(|d| &d.instances)
        .filter_map(|instance| {
            let mode = picks.get(&import_key(instance))?;
            let target = match mode {
                ImportMode::Merge => chosen_target(instance, items, targets),
                ImportMode::Instance => None,
            };
            Some((instance, target))
        })
        .collect();
    planned.sort_by_key(|(instance, target)| (target.is_some(), instance.hints.last_played));
    planned
}

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Source,
    /// "Don't see your launcher?": the less common launchers and a folder picker
    More,
    Match,
    Extras,
}

#[derive(PartialEq)]
pub struct OnboardingImport;

impl Component for OnboardingImport {
    fn render(&self) -> impl IntoElement {
        let query = use_external_launchers();
        let bundles_query = use_onboarding_bundles();
        let selection = use_onboarding_selection();
        let flow = use_onboarding_flow();
        let mut picks = selection.imports;
        let from = selection.import_from;
        let mut categories = selection.migrated_categories;
        let parts = selection.import_parts;
        let settings_profiles = selection.settings_profiles;
        let merge_targets = selection.merge_targets;
        let mut stage = use_state(|| Stage::Source);
        // Pages inside the step slide like steps do: forward from the right,
        // back from the left; the first one the way the step itself came in
        let entry_direction = use_step_direction();
        let mut stage_direction = use_state(|| None::<f32>);
        let apply = use_state(|| true);

        let extra = selection.import_extra;
        let dispatch = use_dispatch();
        let sources = onboarding_sources(external_launchers(&query), &extra.read());
        let items = onboarding_bundles_items(&bundles_query).unwrap_or_default();
        // Starting fresh needs nothing loaded; matching profiles needs
        // OneClient's versions to match them to
        let fresh_picked = from.read().is_some_and(|f| f.is_none());
        let ready = external_launchers(&query).is_some() && (fresh_picked || !items.is_empty());

        let chosen = from.read().flatten();
        let main = chosen.and_then(|l| sources.iter().find(|d| d.launcher == l));
        let matchable = main.is_some_and(|d| !mergeable_profiles(d).is_empty());
        let current = picks.read().clone().unwrap_or_default();

        let reset_picks = {
            let sources = sources.clone();
            let items = items.clone();
            move |main: Option<ExternalLauncher>, apply: bool| {
                let mut picks = picks;
                picks.set(Some(default_picks(
                    &sources,
                    main,
                    apply,
                    &items,
                    now_secs(),
                )));
            }
        };

        let current_stage = *stage.read();
        let (title, subtitle, body): (String, String, Element) = match current_stage {
            Stage::Source => (
                t("oneclient.onboarding.import.source.title").to_string(),
                t("oneclient.onboarding.import.source.subtitle").to_string(),
                source_grid(&sources, chosen, from, stage, stage_direction),
            ),
            Stage::More => (
                t("oneclient.onboarding.import.more.title").to_string(),
                t("oneclient.onboarding.import.more.subtitle").to_string(),
                more_page(&sources, chosen, from, extra, dispatch.clone()),
            ),
            Stage::Match => {
                let name = chosen.map(|l| l.display_name()).unwrap_or_default();
                (
                    tf("oneclient.onboarding.import.match.title", &[&name]),
                    t("oneclient.onboarding.import.match.subtitle").to_string(),
                    match main {
                        Some(main) => match_body(
                            main,
                            &items,
                            &current,
                            picks,
                            apply,
                            parts,
                            settings_profiles,
                            merge_targets,
                            {
                                let reset = reset_picks.clone();
                                move |on| reset(chosen, on)
                            },
                        ),
                        None => rect().into_element(),
                    },
                )
            }
            Stage::Extras => (
                t("oneclient.onboarding.import.extras.title").to_string(),
                t("oneclient.onboarding.import.extras.subtitle").to_string(),
                extras_panel(&sources, &items, &current, picks, parts),
            ),
        };

        let planned = planned_imports(&sources, &current, &items, &merge_targets.read());
        let merged = planned.iter().filter(|(_, t)| t.is_some()).count();
        let separate = planned.len() - merged;
        let tally = match (merged, separate) {
            (0, 0) => t("oneclient.onboarding.import.tally.none").to_string(),
            (m, 0) => tf("oneclient.onboarding.import.tally.merged", &[&m]),
            (0, s) => tf("oneclient.onboarding.import.tally.separate", &[&s]),
            (m, s) => tf("oneclient.onboarding.import.tally.both", &[&m, &s]),
        };
        let show_tally = matches!(current_stage, Stage::Match | Stage::Extras);

        let any_client_picked = planned
            .iter()
            .any(|(instance, target)| instance.launcher.is_client() && target.is_some());
        let leave_back = if flow.migration {
            Route::OnboardingMigration {}
        } else {
            Route::OnboardingTerms {}
        };

        let on_back = move || {
            stage_direction.set(Some(-1.));
            let at = *stage.peek();
            match at {
                Stage::Source => {
                    let _ = RouterContext::get().replace(leave_back.clone());
                }
                Stage::More => stage.set(Stage::Source),
                Stage::Match | Stage::Extras if at == Stage::Extras && matchable => {
                    stage.set(Stage::Match);
                }
                // Back to the page the launcher was picked on
                Stage::Match | Stage::Extras => {
                    stage.set(if chosen.is_some_and(|l| !is_featured(l)) {
                        Stage::More
                    } else {
                        Stage::Source
                    });
                }
            }
        };
        let on_next = {
            let reset = reset_picks.clone();
            move || {
                stage_direction.set(Some(1.));
                let at = *stage.peek();
                match at {
                    Stage::Source | Stage::More => {
                        let main = from.peek().flatten();
                        reset(main, *apply.peek());
                        match main {
                            // Starting fresh: nothing to bring
                            None => {
                                picks.set(Some(ImportPicks::new()));
                                let _ = RouterContext::get().replace(Route::OnboardingLanguage {});
                            }
                            Some(_) if matchable => stage.set(Stage::Match),
                            Some(_) => stage.set(Stage::Extras),
                        }
                    }
                    Stage::Match => stage.set(Stage::Extras),
                    Stage::Extras => {
                        // Coming from a client, OneClient's client-style bundle
                        // is the closest match to what the player had
                        if any_client_picked {
                            let mut wanted = categories.peek().clone().unwrap_or_default();
                            if !wanted
                                .iter()
                                .any(|c| c.eq_ignore_ascii_case(CLIENT_CATEGORY))
                            {
                                wanted.push(CLIENT_CATEGORY.to_string());
                            }
                            categories.set(Some(wanted));
                        }
                        let _ = RouterContext::get().replace(Route::OnboardingLanguage {});
                    }
                }
            }
        };

        rect()
            .vertical()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .child(
                rect()
                    .key(format!("{current_stage:?}"))
                    .vertical()
                    .width(Size::fill())
                    .height(Size::flex(1.0))
                    .content(Content::Flex)
                    .child(StageSlide {
                        direction: stage_direction.read().unwrap_or(entry_direction),
                        content: stage_frame(
                            format!("{current_stage:?}"),
                            &title,
                            &subtitle,
                            body,
                            show_tally.then_some(tally),
                            matches!(current_stage, Stage::Source | Stage::More),
                            current_stage != Stage::More || more_page_fits(&sources),
                        ),
                    }),
            )
            .child(import_nav(ready, on_back, on_next))
            .into_element()
    }
}

/// Where the launcher's own logo is bundled
fn logo_asset(launcher: ExternalLauncher) -> String {
    match launcher {
        ExternalLauncher::MinecraftLauncher => "launchers/minecraft.png".to_string(),
        other => format!("launchers/{}.png", other.id()),
    }
}

/// The launcher's own logo
fn launcher_logo(launcher: ExternalLauncher, size: f32) -> Element {
    let asset = logo_asset(launcher);
    match AppAssets::get_bytes(&asset) {
        Some(bytes) => ImageViewer::new((asset, bytes))
            .width(Size::px(size))
            .height(Size::px(size))
            .aspect_ratio(AspectRatio::Min)
            .into_element(),
        None => {
            let icon = match launcher {
                ExternalLauncher::ModrinthApp => IconType::Modrinth,
                _ => IconType::Cube01,
            };
            rect()
                .center()
                .width(Size::px(size))
                .height(Size::px(size))
                .child(Icon::new(icon).size(size * 0.9))
                .into_element()
        }
    }
}

fn played_ago(secs: Option<i64>) -> Option<String> {
    let at = chrono::DateTime::from_timestamp(secs?, 0)?;
    Some(tf(
        "oneclient.onboarding.import.played",
        &[&relative_since(at)],
    ))
}

pub(crate) fn profiles_text(n: usize) -> String {
    if n == 1 {
        t("oneclient.onboarding.import.profiles.one").to_string()
    } else {
        tf("oneclient.onboarding.import.profiles.other", &[&n])
    }
}

// ---------------------------------------------------------------- screen 1

/// The launchers most players come from; everything else waits on the
/// "Don't see your launcher?" page
pub(crate) fn is_featured(launcher: ExternalLauncher) -> bool {
    matches!(
        launcher,
        ExternalLauncher::Lunar
            | ExternalLauncher::Dawn
            | ExternalLauncher::ModrinthApp
            | ExternalLauncher::Prism
            | ExternalLauncher::MinecraftLauncher
    )
}

fn newest_of(detection: &ExternalDetection) -> Option<i64> {
    detection
        .instances
        .iter()
        .filter_map(|i| i.hints.last_played)
        .max()
}

/// Wide windows keep the step in a comfortable column instead of
/// stretching cards across the screen
const STAGE_MAX_WIDTH: f32 = 1080.;

/// Three across, two on narrow windows so launcher names fit
fn columns() -> usize {
    let width = Platform::get().current_window().root_size.read().width;
    if width < 1000. { 2 } else { 3 }
}

fn card_height() -> f32 {
    if onboarding_dense() { 76. } else { 152. }
}

/// Cards in rows of three; a shorter last row sits in the middle
fn card_rows(cards: Vec<Element>) -> Vec<Element> {
    let height = card_height();
    let per_row = columns();
    let mut rows: Vec<Element> = Vec::new();
    let mut cards = cards.into_iter().peekable();
    while cards.peek().is_some() {
        let row: Vec<Element> = cards.by_ref().take(per_row).collect();
        let gap = (per_row - row.len()) as f32 / 2.;
        let mut line = rect()
            .horizontal()
            .width(Size::fill())
            .height(Size::px(height))
            .content(Content::Flex)
            .spacing(GRID_GAP);
        if gap > 0. {
            line = line.child(rect().width(Size::flex(gap)));
        }
        for card in row {
            line = line.child(
                rect()
                    .width(Size::flex(1.))
                    .height(Size::fill())
                    .child(card),
            );
        }
        if gap > 0. {
            line = line.child(rect().width(Size::flex(gap)));
        }
        rows.push(line.into_element());
    }
    rows
}

fn launcher_card(
    detection: &ExternalDetection,
    chosen: Option<ExternalLauncher>,
    latest: Option<ExternalLauncher>,
    mut from: State<Option<Option<ExternalLauncher>>>,
) -> Element {
    let launcher = detection.launcher;
    let mut meta = profiles_text(detection.instances.len());
    if let Some(played) = played_ago(newest_of(detection)) {
        meta = format!("{meta}  ·  {played}");
    }
    PickCard {
        logo: PickLogo::Launcher(launcher),
        title: launcher.display_name().to_string(),
        meta,
        trailing: Trailing::Radio(chosen == Some(launcher)),
        badge: (latest == Some(launcher))
            .then(|| t("oneclient.onboarding.import.source.recent").to_string()),
        ghost: false,
        on_press: (move |()| from.set(Some(Some(launcher)))).into(),
    }
    .into_element()
}

fn source_grid(
    sources: &[ExternalDetection],
    chosen: Option<ExternalLauncher>,
    from: State<Option<Option<ExternalLauncher>>>,
    mut stage: State<Stage>,
    mut stage_direction: State<Option<f32>>,
) -> Element {
    let featured: Vec<&ExternalDetection> =
        sources.iter().filter(|d| is_featured(d.launcher)).collect();
    let latest = sources
        .iter()
        .filter_map(|d| newest_of(d).map(|at| (at, d.launcher)))
        .max_by_key(|(at, _)| *at)
        .map(|(_, launcher)| launcher);
    let others = sources.len() - featured.len();

    let mut cards: Vec<Element> = featured
        .iter()
        .map(|d| launcher_card(d, chosen, latest, from))
        .collect();
    cards.push(
        PickCard {
            logo: PickLogo::Icon(IconType::SearchMd),
            title: t("oneclient.onboarding.import.source.other.title").to_string(),
            meta: if others == 0 {
                t("oneclient.onboarding.import.source.other.description").to_string()
            } else {
                tf("oneclient.onboarding.import.source.other.found", &[&others])
            },
            trailing: Trailing::Chevron,
            badge: None,
            ghost: true,
            on_press: (move |()| {
                stage_direction.set(Some(1.));
                stage.set(Stage::More);
            })
            .into(),
        }
        .into_element(),
    );

    let mut fresh_from = from;
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(GRID_GAP)
        .children(card_rows(cards))
        .child(FreshChoice {
            active: from.read().is_some_and(|f| f.is_none()),
            on_press: (move |()| fresh_from.set(Some(None))).into(),
        })
        .into_element()
}

fn more_page(
    sources: &[ExternalDetection],
    chosen: Option<ExternalLauncher>,
    from: State<Option<Option<ExternalLauncher>>>,
    extra: State<Vec<ExternalDetection>>,
    dispatch: Actions,
) -> Element {
    let listed: Vec<std::path::PathBuf> = sources.iter().map(|d| d.root.clone()).collect();
    let mut cards: Vec<Element> = sources
        .iter()
        .filter(|d| !is_featured(d.launcher))
        .map(|d| launcher_card(d, chosen, None, from))
        .collect();
    let pick_folder: EventHandler<()> = (move |()| {
        pick_launcher_folder(dispatch.clone(), extra, from, listed.clone());
    })
    .into();
    cards.push(
        PickCard {
            logo: PickLogo::Icon(IconType::Folder),
            title: t("oneclient.onboarding.import.more.folder.title").to_string(),
            meta: t("oneclient.onboarding.import.more.folder.description").to_string(),
            trailing: Trailing::Chevron,
            badge: None,
            ghost: true,
            on_press: pick_folder.clone(),
        }
        .into_element(),
    );

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(GRID_GAP)
        .children(card_rows(cards))
        .maybe_child(supported_section(sources, pick_folder).map(|section| {
            rect()
                .width(Size::fill())
                .padding(Gaps::new(SUPPORTED_TOP, 0., 0., 0.))
                .child(section)
                .into_element()
        }))
        .into_element()
}

/// The launchers OneClient reads that were not found on this PC
fn missing_launchers(sources: &[ExternalDetection]) -> Vec<ExternalLauncher> {
    let mut missing: Vec<ExternalLauncher> = ExternalLauncher::ALL
        .iter()
        .copied()
        .filter(|l| !is_featured(*l) && !sources.iter().any(|d| d.launcher == *l))
        .collect();
    missing.sort_by_key(|l| launcher_rank(*l));
    missing
}

/// Five across, three on narrow windows so launcher names fit
fn supported_columns() -> usize {
    if columns() < 3 { 3 } else { 5 }
}

/// Whether the "Find your launcher" page fits the window without
/// scrolling: the found cards, the folder card and the supported grid
fn more_page_fits(sources: &[ExternalDetection]) -> bool {
    let found = sources.iter().filter(|d| !is_featured(d.launcher)).count() + 1;
    let card_rows = found.div_ceil(columns()) as f32;
    let tile_rows = missing_launchers(sources)
        .len()
        .div_ceil(supported_columns()) as f32;
    let body = card_rows * (card_height() + GRID_GAP)
        + SUPPORTED_TOP
        + SUPPORTED_HEADER_H
        + tile_rows * (SUPPORTED_TILE_H + SUPPORTED_GAP)
        + SUPPORTED_PAD * 2.;
    let window = Platform::get().current_window().root_size.read().height;
    body + PAGE_CHROME_H <= window
}

/// The supported launchers that were not found, so a player can see theirs
/// is supported before pointing at its folder. Grouped in one quiet panel
/// under the cards; pressing one opens the folder picker
fn supported_section(sources: &[ExternalDetection], on_pick: EventHandler<()>) -> Option<Element> {
    let missing = missing_launchers(sources);
    if missing.is_empty() {
        return None;
    }

    let per_row = supported_columns();
    let rows: Vec<Element> = missing
        .chunks(per_row)
        .map(|chunk| {
            let mut line = rect()
                .horizontal()
                .width(Size::fill())
                .height(Size::px(SUPPORTED_TILE_H))
                .content(Content::Flex)
                .spacing(SUPPORTED_GAP);
            for launcher in chunk {
                line = line.child(rect().width(Size::flex(1.)).height(Size::fill()).child(
                    SupportedTile {
                        launcher: *launcher,
                        on_press: on_pick.clone(),
                    },
                ));
            }
            // A short last row keeps the columns of the rows above
            for _ in chunk.len()..per_row {
                line = line.child(rect().width(Size::flex(1.)));
            }
            line.into_element()
        })
        .collect();

    Some(
        rect()
            .vertical()
            .width(Size::fill())
            .spacing(SUPPORTED_GAP)
            .padding(Gaps::new_all(SUPPORTED_PAD))
            .corner_radius(rounded(16.))
            .background(colors::page_elevated().with_a(140))
            .border(
                border_all_color(1., colors::component_border()).alignment(BorderAlignment::Inner),
            )
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .height(Size::px(SUPPORTED_HEADER_H - SUPPORTED_GAP))
                    .content(Content::Flex)
                    .cross_align(Alignment::Center)
                    .spacing(8.)
                    .padding(Gaps::new_symmetric(0., 6.))
                    .child(
                        label()
                            .text(t("oneclient.onboarding.import.more.supported.title"))
                            .font_size(text_size(13.))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .color(colors::fg_primary()),
                    )
                    .child(
                        label()
                            .text(t("oneclient.onboarding.import.more.supported.description"))
                            .font_size(text_size(12.))
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .width(Size::flex(1.))
                            .color(colors::fg_secondary()),
                    ),
            )
            .children(rows)
            .into_element(),
    )
}

/// A supported launcher that was not found: dimmed until pointed at
#[derive(PartialEq)]
struct SupportedTile {
    launcher: ExternalLauncher,
    on_press: EventHandler<()>,
}

impl Component for SupportedTile {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let on_press = self.on_press.clone();
        let hovered = *hovering.read();

        rect()
            .horizontal()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .cross_align(Alignment::Center)
            .spacing(10.)
            .padding(Gaps::new_symmetric(0., 6.))
            .corner_radius(rounded(10.))
            .background(if hovered {
                colors::component_bg_hover()
            } else {
                Color::TRANSPARENT
            })
            .a11y_role(AccessibilityRole::Button)
            .cursor(CursorIcon::Pointer)
            .on_pointer_enter(move |_| hovering.set(true))
            .on_pointer_leave(move |_| hovering.set(false))
            .on_press(move |_| on_press.call(()))
            .child(
                rect()
                    .opacity(match (hovered, colors::is_light()) {
                        (true, _) => 1.,
                        (false, true) => 0.7,
                        (false, false) => 0.55,
                    })
                    .child(logo_tile(launcher_logo(self.launcher, 18.), 28.)),
            )
            .child(
                label()
                    .text(self.launcher.display_name())
                    .font_size(text_size(13.))
                    .max_lines(1)
                    .text_overflow(TextOverflow::Ellipsis)
                    .width(Size::flex(1.))
                    .color(if hovered {
                        colors::fg_primary()
                    } else {
                        colors::fg_secondary()
                    }),
            )
    }
}

#[derive(PartialEq, Clone, Copy)]
enum PickLogo {
    Launcher(ExternalLauncher),
    Icon(IconType),
}

#[derive(PartialEq, Clone, Copy)]
enum Trailing {
    Chevron,
    Radio(bool),
}

/// One choice on the "where are you coming from" pages
#[derive(PartialEq)]
struct PickCard {
    logo: PickLogo,
    title: String,
    meta: String,
    trailing: Trailing,
    badge: Option<String>,
    /// A way onward rather than a launcher: drawn quieter
    ghost: bool,
    on_press: EventHandler<()>,
}

impl Component for PickCard {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let on_press = self.on_press.clone();
        let hovered = *hovering.read();
        let active = self.trailing == Trailing::Radio(true);
        let (bg, border) = if active {
            (colors::brand().with_a(36), colors::brand())
        } else if hovered {
            (
                colors::component_bg_hover(),
                colors::component_border_hover(),
            )
        } else if self.ghost {
            (Color::TRANSPARENT, colors::component_border())
        } else {
            (colors::component_bg(), colors::component_border())
        };
        // Small windows lay each card out in one line so two rows still fit
        let compact = onboarding_dense();
        let logo = match self.logo {
            PickLogo::Launcher(launcher) => {
                launcher_logo(launcher, if compact { 26. } else { 34. })
            }
            PickLogo::Icon(icon) => Icon::new(icon)
                .size(if compact { 18. } else { 22. })
                .color(colors::fg_primary())
                .into_element(),
        };

        let card = rect()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .corner_radius(rounded(if compact { 14. } else { 16. }))
            .background(bg)
            .border(border_all_color(1.5, border).alignment(BorderAlignment::Inner))
            .a11y_role(match self.trailing {
                Trailing::Radio(_) => AccessibilityRole::RadioButton,
                Trailing::Chevron => AccessibilityRole::Button,
            })
            .cursor(CursorIcon::Pointer)
            .on_pointer_enter(move |_| hovering.set(true))
            .on_pointer_leave(move |_| hovering.set(false))
            .on_press(move |_| on_press.call(()));

        if compact {
            return card
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(12.)
                .padding(Gaps::new_symmetric(0., 14.))
                .child(logo_tile(logo, 42.))
                .child(
                    rect()
                        .vertical()
                        .width(Size::flex(1.))
                        .spacing(2.)
                        .child(
                            label()
                                .text(self.title.clone())
                                .font_size(text_size(14.))
                                .font_weight(FontWeight::SEMI_BOLD)
                                .max_lines(1)
                                .text_overflow(TextOverflow::Ellipsis)
                                .width(Size::fill())
                                .color(colors::fg_primary()),
                        )
                        .child(
                            label()
                                .text(self.meta.clone())
                                .font_size(text_size(11.))
                                .max_lines(1)
                                .text_overflow(TextOverflow::Ellipsis)
                                .width(Size::fill())
                                .color(colors::fg_secondary()),
                        ),
                )
                .child(trailing_mark(self.trailing));
        }

        card.vertical()
            .padding(Gaps::new_all(18.))
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .content(Content::Flex)
                    .cross_align(Alignment::Start)
                    .spacing(8.)
                    .child(rect().width(Size::flex(1.)).child(logo_tile(logo, 52.)))
                    .maybe_child(self.badge.clone().map(|badge| {
                        rect()
                            .padding(Gaps::new_symmetric(3., 9.))
                            .corner_radius(rounded(999.))
                            .background(colors::brand().with_a(56))
                            .child(
                                label()
                                    .text(badge)
                                    .font_size(text_size(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .color(colors::fg_primary()),
                            )
                            .into_element()
                    }))
                    .child(trailing_mark(self.trailing)),
            )
            .child(rect().height(Size::flex(1.)))
            .child(
                rect()
                    .vertical()
                    .width(Size::fill())
                    .spacing(3.)
                    .child(
                        label()
                            .text(self.title.clone())
                            .font_size(text_size(17.))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .width(Size::fill())
                            .color(colors::fg_primary()),
                    )
                    .child(
                        label()
                            .text(self.meta.clone())
                            .font_size(text_size(12.))
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .width(Size::fill())
                            .color(colors::fg_secondary()),
                    ),
            )
    }
}

fn trailing_mark(trailing: Trailing) -> Element {
    match trailing {
        Trailing::Radio(on) => radio_dot(on),
        Trailing::Chevron => rect()
            .center()
            .width(Size::px(20.))
            .height(Size::px(20.))
            .child(
                Icon::new(IconType::ChevronRight)
                    .size(18.)
                    .color(colors::fg_secondary()),
            )
            .into_element(),
    }
}

/// Not importing anything: under an "or" rule, a centred card in the same
/// style as the launchers, so it is a real answer and clearly a separate one
#[derive(PartialEq)]
struct FreshChoice {
    active: bool,
    on_press: EventHandler<()>,
}

impl Component for FreshChoice {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let on_press = self.on_press.clone();
        let hovered = *hovering.read();
        let compact = onboarding_dense();
        let (bg, border) = if self.active {
            (colors::brand().with_a(36), colors::brand())
        } else if hovered {
            (
                colors::component_bg_hover(),
                colors::component_border_hover(),
            )
        } else {
            (colors::component_bg(), colors::component_border())
        };
        let rule = || {
            rect()
                .width(Size::flex(1.))
                .height(Size::px(1.))
                .background(colors::component_border())
                .into_element()
        };

        rect()
            .vertical()
            .width(Size::fill())
            .spacing(if compact { 12. } else { 18. })
            .padding(Gaps::new(if compact { 4. } else { 12. }, 0., 0., 0.))
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .content(Content::Flex)
                    .cross_align(Alignment::Center)
                    .spacing(16.)
                    .child(rule())
                    .child(
                        label()
                            .text(t("oneclient.onboarding.import.source.or"))
                            .font_size(text_size(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .color(colors::fg_secondary()),
                    )
                    .child(rule()),
            )
            .child(
                rect()
                    .horizontal()
                    .width(Size::fill())
                    .main_align(Alignment::Center)
                    .child(
                        rect()
                            .horizontal()
                            .width(if onboarding_compact() {
                                Size::fill()
                            } else {
                                Size::percent(50.)
                            })
                            .height(Size::px(if compact { 64. } else { 80. }))
                            .content(Content::Flex)
                            .cross_align(Alignment::Center)
                            .spacing(14.)
                            .padding(Gaps::new_symmetric(0., 18.))
                            .corner_radius(rounded(16.))
                            .background(bg)
                            .border(
                                border_all_color(1.5, border).alignment(BorderAlignment::Inner),
                            )
                            .a11y_role(AccessibilityRole::RadioButton)
                            .cursor(CursorIcon::Pointer)
                            .on_pointer_enter(move |_| hovering.set(true))
                            .on_pointer_leave(move |_| hovering.set(false))
                            .on_press(move |_| on_press.call(()))
                            .child(logo_tile(
                                Icon::new(IconType::IconLogo)
                                    .size(if compact { 18. } else { 22. })
                                    .color(colors::fg_primary())
                                    .into_element(),
                                if compact { 40. } else { 48. },
                            ))
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::flex(1.))
                                    .spacing(3.)
                                    .child(
                                        label()
                                            .text(t("oneclient.onboarding.import.source.fresh.title"))
                                            .font_size(text_size(if compact { 14. } else { 17. }))
                                            .font_weight(FontWeight::SEMI_BOLD)
                                            .max_lines(1)
                                            .color(colors::fg_primary()),
                                    )
                                    .child(
                                        label()
                                            .text(t(
                                                "oneclient.onboarding.import.source.fresh.description",
                                            ))
                                            .font_size(text_size(if compact { 11. } else { 12. }))
                                            .max_lines(1)
                                            .text_overflow(TextOverflow::Ellipsis)
                                            .width(Size::fill())
                                            .color(colors::fg_secondary()),
                                    ),
                            )
                            .child(radio_dot(self.active)),
                    ),
            )
    }
}

/// Heading, body and an optional note in one column, capped in width and
/// centred; the pickers also sit in the middle of the height when there is
/// room for them (`fits`), and scroll otherwise
fn stage_frame(
    key: String,
    title: &str,
    subtitle: &str,
    body: Element,
    note: Option<String>,
    picker: bool,
    fits: bool,
) -> Element {
    let centre = picker && fits && !onboarding_dense();
    let body = if picker {
        if centre {
            body
        } else {
            // A gutter keeps the scrollbar off the cards
            ScrollArea::new()
                .width(Size::fill())
                .height(Size::fill())
                .child(
                    rect()
                        .width(Size::fill())
                        .padding(Gaps::new(0., 16., 4., 0.))
                        .child(body),
                )
                .into_element()
        }
    } else {
        body
    };

    let mut column = rect()
        .vertical()
        .width(Size::fill())
        .max_width(Size::px(STAGE_MAX_WIDTH))
        .height(Size::fill())
        .content(Content::Flex)
        .spacing(20.);
    if centre {
        column = column.child(rect().height(Size::flex(1.)));
    }
    column = column
        .child(step_heading(title, subtitle))
        .child(if centre {
            rect().width(Size::fill()).child(body).into_element()
        } else {
            rect()
                .vertical()
                .width(Size::fill())
                .height(Size::flex(1.0))
                .child(body)
                .into_element()
        })
        .maybe_child(note.map(|note| {
            rect()
                .horizontal()
                .width(Size::fill())
                .cross_align(Alignment::Center)
                .spacing(8.)
                .child(
                    Icon::new(IconType::InfoCircle)
                        .size(14.)
                        .color(colors::fg_secondary()),
                )
                .child(
                    label()
                        .text(note)
                        .font_size(text_size(12.))
                        .color(colors::fg_secondary()),
                )
                .into_element()
        }));
    if centre {
        // A little more room below than above reads as centred
        column = column.child(rect().height(Size::flex(1.3)));
    }

    rect()
        .key(key)
        .horizontal()
        .width(Size::fill())
        .height(Size::fill())
        .main_align(Alignment::Center)
        .padding(Gaps::new(32., 48., 12., 48.))
        .child(column)
        .into_element()
}

/// Reads a launcher install the player picked; a recognised one joins the
/// list and becomes the answer
fn pick_launcher_folder(
    dispatch: Actions,
    mut extra: State<Vec<ExternalDetection>>,
    mut from: State<Option<Option<ExternalLauncher>>>,
    listed: Vec<std::path::PathBuf>,
) {
    spawn(async move {
        let Some(handle) = rfd::AsyncFileDialog::new()
            .set_title(t("oneclient.clusters.instance.import.dialog.title"))
            .pick_folder()
            .await
        else {
            return;
        };
        let root = handle.path().to_path_buf();
        let found = crate::launcher::off_ui(detect_external_folder(root)).await;
        match found {
            Ok(Some(detection)) if !detection.instances.is_empty() => {
                let launcher = detection.launcher;
                let known = listed
                    .iter()
                    .any(|root| same_external_folder(root, &detection.root));
                if !known {
                    extra.write().push(detection);
                }
                from.set(Some(Some(launcher)));
            }
            Ok(_) => dispatch
                .notify(t("oneclient.clusters.instance.import.no_instances.title"))
                .body(t("oneclient.clusters.instance.import.no_instances.body"))
                .error()
                .send(),
            Err(err) => dispatch
                .notify(t("oneclient.clusters.instance.import.read_failed"))
                .body(err.to_string())
                .error()
                .send(),
        }
    });
}

fn logo_tile(logo: Element, size: f32) -> Element {
    rect()
        .center()
        .width(Size::px(size))
        .height(Size::px(size))
        .corner_radius(rounded(size * 0.26))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .child(logo)
        .into_element()
}

fn radio_dot(active: bool) -> Element {
    rect()
        .center()
        .width(Size::px(20.))
        .height(Size::px(20.))
        .corner_radius(rounded(999.))
        .border(border_all_color(
            1.5,
            if active {
                colors::brand()
            } else {
                colors::control_border()
            },
        ))
        .maybe_child(active.then(|| {
            rect()
                .width(Size::px(10.))
                .height(Size::px(10.))
                .corner_radius(rounded(999.))
                .background(colors::brand())
                .into_element()
        }))
        .into_element()
}

// ---------------------------------------------------------------- screen 2

#[allow(clippy::too_many_arguments)]
fn match_body(
    main: &ExternalDetection,
    items: &[ClusterBundles],
    current: &ImportPicks,
    picks: State<Option<ImportPicks>>,
    apply: State<bool>,
    parts: State<ImportParts>,
    settings_profiles: State<Option<Vec<String>>>,
    merge_targets: State<MergeTargets>,
    on_answer: impl Fn(bool) + Clone + 'static,
) -> Element {
    let automatic = *apply.read();
    let name = main.launcher.display_name();

    let choice = |on: bool| {
        let mut apply = apply;
        let answer = on_answer.clone();
        let (title, description) = if on {
            (
                t("oneclient.onboarding.import.match.auto.title").to_string(),
                tf(
                    "oneclient.onboarding.import.match.auto.description",
                    &[&name],
                ),
            )
        } else {
            (
                t("oneclient.onboarding.import.match.manual.title").to_string(),
                t("oneclient.onboarding.import.match.manual.description").to_string(),
            )
        };
        answer_card(title, description, on, automatic == on, move |()| {
            apply.set(on);
            answer(on);
        })
    };

    // Every OneClient version, newest first, for the picker on each row
    let mut versions: Vec<(i64, String)> = items
        .iter()
        .map(|cb| (cb.cluster.id, cb.cluster.mc_version.clone()))
        .collect();
    versions.sort_by_key(|(_, version)| std::cmp::Reverse(version_parts(version)));
    let chosen = merge_targets.read().clone();
    let rows: Vec<Element> = mergeable_profiles(main)
        .into_iter()
        .filter_map(|instance| {
            let target = chosen_target(instance, items, &chosen)?;
            let key = import_key(instance);
            Some(
                MatchRow {
                    instance: instance.clone(),
                    version: target.cluster.mc_version.clone(),
                    versions: versions.clone(),
                    on: current.get(&key) == Some(&ImportMode::Merge),
                    key,
                    picks,
                    targets: merge_targets,
                }
                .into_element(),
            )
        })
        .collect();

    let answers = rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .spacing(12.)
        .child(rect().width(Size::flex(1.0)).child(choice(true)))
        .child(rect().width(Size::flex(1.0)).child(choice(false)))
        .into_element();

    // The whole step scrolls together, so on a short window the profiles
    // are never squeezed out by what sits above them
    let mut body = vec![answers];
    if automatic {
        if let Some(settings) = &main.settings {
            body.push(settings_note(name, settings, settings_profiles));
        }
        body.push(parts_bar(parts, false));
        body.push(
            rect()
                .vertical()
                .width(Size::fill())
                .spacing(8.)
                .padding(Gaps::new_all(12.))
                .corner_radius(rounded(12.))
                .background(colors::page_elevated())
                .border(border_all_color(1., colors::component_border()))
                .children(rows)
                .into_element(),
        );
    }

    ScrollArea::new()
        .width(Size::fill())
        .height(Size::fill())
        .child(
            // Room for the scrollbar beside the cards rather than over them
            rect()
                .vertical()
                .width(Size::fill())
                .spacing(14.)
                .padding(Gaps::new(0., 16., 4., 0.))
                .children(body),
        )
        .into_element()
}

/// What happens to the client's own setup: each settings profile becomes a
/// OneConfig profile, and the mods OneClient has nothing for are named
pub(crate) fn settings_note(
    launcher: &str,
    settings: &ClientSettingsSummary,
    picked: State<Option<Vec<String>>>,
) -> Element {
    let chosen = chosen_profiles(settings, &picked.read());
    // The active profile opens first; without it, the first one kept does
    let opens = settings
        .profiles
        .iter()
        .find(|name| chosen.contains(name))
        .cloned();
    let profiles = match &opens {
        Some(opens) => tf("oneclient.onboarding.import.settings.pick", &[opens]),
        None => t("oneclient.onboarding.import.settings.none").to_string(),
    };
    let chips: Vec<Element> = settings
        .profiles
        .iter()
        .map(|name| {
            let on = chosen.contains(name);
            let all = settings.profiles.clone();
            let name = name.clone();
            let mut picked = picked;
            chip(name.clone(), on, move || {
                let mut now = chosen_profiles_of(&all, &picked.peek());
                if now.contains(&name) {
                    now.retain(|n| *n != name);
                } else {
                    now.push(name.clone());
                }
                picked.set(Some(now));
            })
        })
        .collect();
    let unmatched = if settings.unmatched.is_empty() {
        tf(
            "oneclient.onboarding.import.settings.all_matched",
            &[&launcher],
        )
    } else {
        tf(
            "oneclient.onboarding.import.settings.unmatched",
            &[&launcher, &settings.unmatched.join(", ")],
        )
    };
    let unmatched_icon = if settings.unmatched.is_empty() {
        IconType::CheckCircle
    } else {
        IconType::AlertTriangle
    };

    rect()
        .horizontal()
        .width(Size::fill())
        .spacing(14.)
        .padding(Gaps::new(12., 14., 12., 12.))
        .corner_radius(rounded(12.))
        .background(colors::component_bg())
        .border(border_all_color(1., colors::component_border()).alignment(BorderAlignment::Inner))
        .child(
            rect()
                .center()
                .width(Size::px(40.))
                .height(Size::px(40.))
                .corner_radius(rounded(10.))
                .background(colors::brand().with_a(36))
                .child(
                    Icon::new(IconType::LayoutTop)
                        .size(18.)
                        .color(colors::fg_primary()),
                ),
        )
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.0))
                .spacing(4.)
                .child(
                    label()
                        .text(t("oneclient.onboarding.import.settings.title"))
                        .font_size(text_size(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .color(colors::fg_primary()),
                )
                .child(
                    label()
                        .text(profiles)
                        .font_size(text_size(12.))
                        .width(Size::fill())
                        .color(colors::fg_secondary()),
                )
                .child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .content(Content::wrap_spacing(6.))
                        .spacing(6.)
                        .margin(Gaps::new(4., 0., 2., 0.))
                        .children(chips),
                )
                .child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .spacing(6.)
                        .margin(Gaps::new(2., 0., 0., 0.))
                        .child(
                            Icon::new(unmatched_icon)
                                .size(13.)
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            label()
                                .text(unmatched)
                                .font_size(text_size(12.))
                                .width(Size::flex(1.0))
                                .color(colors::fg_secondary()),
                        ),
                ),
        )
        .into_element()
}

/// The settings profiles that come along: all of them until the player
/// says otherwise
pub(crate) fn chosen_profiles(
    settings: &ClientSettingsSummary,
    picked: &Option<Vec<String>>,
) -> Vec<String> {
    chosen_profiles_of(&settings.profiles, picked)
}

fn chosen_profiles_of(all: &[String], picked: &Option<Vec<String>>) -> Vec<String> {
    match picked {
        Some(picked) => all.iter().filter(|n| picked.contains(n)).cloned().collect(),
        None => all.to_vec(),
    }
}

/// A pill that switches one thing on or off
fn chip(text: String, on: bool, mut on_press: impl FnMut() + 'static) -> Element {
    let (bg, border, fg) = if on {
        (
            colors::brand().with_a(36),
            colors::brand(),
            colors::fg_primary(),
        )
    } else {
        (
            colors::component_bg(),
            colors::component_border(),
            colors::fg_secondary(),
        )
    };
    rect()
        .horizontal()
        .cross_align(Alignment::Center)
        .spacing(6.)
        .padding(Gaps::new_symmetric(5., 11.))
        .corner_radius(rounded(999.))
        .background(bg)
        .border(border_all_color(1., border).alignment(BorderAlignment::Inner))
        .a11y_role(AccessibilityRole::CheckBox)
        .cursor(CursorIcon::Pointer)
        .on_press(move |_| on_press())
        .child(
            Icon::new(if on { IconType::Check } else { IconType::Plus })
                .size(12.)
                .color(fg),
        )
        .child(
            label()
                .text(text)
                .font_size(text_size(12.))
                .font_weight(FontWeight::MEDIUM)
                .max_lines(1)
                .color(fg),
        )
        .into_element()
}

/// The parts of every imported profile, as (label key, getter, setter)
type PartField = (
    &'static str,
    fn(&ImportParts) -> bool,
    fn(&mut ImportParts, bool),
);

const PARTS: [PartField; 6] = [
    (
        "oneclient.onboarding.import.parts.worlds",
        |p| p.worlds,
        |p, v| p.worlds = v,
    ),
    (
        "oneclient.onboarding.import.parts.game_settings",
        |p| p.game_settings,
        |p, v| p.game_settings = v,
    ),
    (
        "oneclient.onboarding.import.parts.servers",
        |p| p.servers,
        |p, v| p.servers = v,
    ),
    (
        "oneclient.onboarding.import.parts.packs",
        |p| p.packs,
        |p, v| p.packs = v,
    ),
    (
        "oneclient.onboarding.import.parts.screenshots",
        |p| p.screenshots,
        |p, v| p.screenshots = v,
    ),
    (
        "oneclient.onboarding.import.parts.mods",
        |p| p.mods,
        |p, v| p.mods = v,
    ),
];

/// Labels of the parts left behind, for the summary
pub(crate) fn parts_left_behind(parts: &ImportParts, with_mods: bool) -> Vec<String> {
    PARTS
        .iter()
        .filter(|(key, get, _)| (with_mods || !key.ends_with(".mods")) && !get(parts))
        .map(|(key, _, _)| t(key).to_string())
        .collect()
}

/// "What comes along": a chip per part. Mods only matter for profiles that
/// become their own instances
fn parts_bar(parts: State<ImportParts>, with_mods: bool) -> Element {
    let now = *parts.read();
    let chips: Vec<Element> = PARTS
        .iter()
        .filter(|(key, _, _)| with_mods || !key.ends_with(".mods"))
        .map(|(key, get, put)| {
            let on = get(&now);
            let put = *put;
            let mut parts = parts;
            chip(t(key).to_string(), on, move || {
                let mut next = *parts.peek();
                put(&mut next, !on);
                parts.set(next);
            })
        })
        .collect();
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(8.)
        .padding(Gaps::new(4., 2., 6., 2.))
        .child(
            label()
                .text(t("oneclient.onboarding.import.parts.title"))
                .font_size(text_size(12.))
                .font_weight(FontWeight::SEMI_BOLD)
                .color(colors::fg_secondary()),
        )
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .content(Content::wrap_spacing(6.))
                .spacing(6.)
                .children(chips),
        )
        .into_element()
}

fn answer_card(
    title: String,
    description: String,
    recommended: bool,
    active: bool,
    on_press: impl FnMut(()) + 'static,
) -> Element {
    let mut on_press = on_press;
    let (bg, border) = if active {
        (colors::brand().with_a(36), colors::brand())
    } else {
        (colors::component_bg(), colors::component_border())
    };
    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .spacing(14.)
        .padding(Gaps::new_all(16.))
        .corner_radius(rounded(14.))
        .background(bg)
        .border(border_all_color(1.5, border).alignment(BorderAlignment::Inner))
        .a11y_role(AccessibilityRole::RadioButton)
        .cursor(CursorIcon::Pointer)
        .on_press(move |_| on_press(()))
        .child(radio_dot(active))
        .child(
            rect()
                .vertical()
                .width(Size::flex(1.0))
                .spacing(4.)
                .child(
                    rect()
                        .horizontal()
                        .width(Size::fill())
                        .cross_align(Alignment::Center)
                        // On a narrow window the badge drops under the title
                        // instead of being squeezed beside it
                        .content(Content::wrap_spacing(4.))
                        .spacing(8.)
                        .child(
                            label()
                                .text(title)
                                .font_size(text_size(15.))
                                .font_weight(FontWeight::SEMI_BOLD)
                                .color(colors::fg_primary()),
                        )
                        .maybe_child(recommended.then(|| {
                            rect()
                                .padding(Gaps::new_symmetric(2., 8.))
                                .corner_radius(rounded(999.))
                                .background(colors::brand().with_a(60))
                                .child(
                                    label()
                                        .text(t("oneclient.onboarding.import.recommended"))
                                        .font_size(text_size(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .color(colors::fg_primary()),
                                )
                                .into_element()
                        })),
                )
                .child(
                    label()
                        .text(description)
                        .font_size(text_size(12.))
                        .width(Size::fill())
                        .color(colors::fg_secondary()),
                ),
        )
        .into_element()
}

/// "Minecraft 1.8 → OneClient 1.8.9", with the OneClient version open to
/// change
#[derive(PartialEq)]
struct MatchRow {
    instance: ExternalInstance,
    version: String,
    /// Every OneClient version, `(cluster id, version)`
    versions: Vec<(i64, String)>,
    key: String,
    on: bool,
    picks: State<Option<ImportPicks>>,
    targets: State<MergeTargets>,
}

impl Component for MatchRow {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let mut picks = self.picks;
        let key = self.key.clone();
        let on = self.on;
        let instance = &self.instance;

        let mods_note = (instance.hints.mods > 0).then(|| {
            tf(
                "oneclient.onboarding.import.match.mods_note",
                &[&instance.hints.mods],
            )
        });
        let mut details = vec![instance.mc_version.clone(), loader_text(instance)];
        if instance.hints.worlds > 0 {
            details.push(count_text(
                instance.hints.worlds,
                "oneclient.onboarding.import.worlds.one",
                "oneclient.onboarding.import.worlds.other",
            ));
        }
        if let Some(note) = mods_note {
            details.push(note);
        }

        let labels: Vec<String> = self
            .versions
            .iter()
            .map(|(_, version)| tf("oneclient.onboarding.import.destination.merge", &[version]))
            .collect();
        let selected = tf(
            "oneclient.onboarding.import.destination.merge",
            &[&self.version],
        );
        let picker = {
            let versions = self.versions.clone();
            let mut targets = self.targets;
            let mut picks = self.picks;
            let key = key.clone();
            Dropdown::new(selected, labels)
                .outlined()
                .width(Size::px(190.))
                .height(Size::px(28.))
                .on_select(move |index: usize| {
                    let Some((id, _)) = versions.get(index) else {
                        return;
                    };
                    targets.write().insert(key.clone(), *id);
                    // Choosing where it goes means it comes along
                    picks
                        .write()
                        .get_or_insert_with(ImportPicks::new)
                        .insert(key.clone(), ImportMode::Merge);
                })
        };

        let target = rect()
            .horizontal()
            .cross_align(Alignment::Center)
            .spacing(10.)
            .child(
                rect()
                    .width(Size::px(40.))
                    .height(Size::px(40.))
                    .corner_radius(rounded(8.))
                    .overflow(Overflow::Clip)
                    .child(version_art(&self.version, None)),
            )
            .child(
                rect().vertical().spacing(4.).child(picker).child(
                    label()
                        .text(t("oneclient.onboarding.import.match.target_note"))
                        .font_size(text_size(11.))
                        .max_lines(1)
                        .text_overflow(TextOverflow::Ellipsis)
                        .color(colors::fg_secondary()),
                ),
            );

        // Only the profile side toggles; the version picker is its own control
        let profile = rect()
            .horizontal()
            .width(Size::flex(1.0))
            .height(Size::fill())
            .cross_align(Alignment::Center)
            .content(Content::Flex)
            .spacing(14.)
            .cursor(CursorIcon::Pointer)
            .on_press(move |_| {
                let mut guard = picks.write();
                let map = guard.get_or_insert_with(ImportPicks::new);
                if map.remove(&key).is_none() {
                    map.insert(key.clone(), ImportMode::Merge);
                }
            })
            .child(check_box(on))
            .child(
                rect()
                    .width(Size::px(40.))
                    .height(Size::px(40.))
                    .corner_radius(rounded(8.))
                    .overflow(Overflow::Clip)
                    .child(version_art(&instance.mc_version, instance.icon.clone())),
            )
            .child(
                rect()
                    .vertical()
                    .width(Size::flex(1.0))
                    .spacing(3.)
                    .child(title_label(&instance.name))
                    .child(detail_label(details.join("  ·  "))),
            )
            .child(
                Icon::new(IconType::ArrowRight)
                    .size(18.)
                    .color(colors::fg_secondary()),
            );

        row_frame(on, *hovering.read())
            .height(Size::px(64.))
            .on_pointer_enter(move |_| hovering.set(true))
            .on_pointer_leave(move |_| hovering.set(false))
            .child(profile)
            .child(
                rect()
                    .width(Size::px(270.))
                    .padding(Gaps::new(0., 0., 0., 12.))
                    .child(target),
            )
    }
}

// ---------------------------------------------------------------- screen 3

fn extras_panel(
    sources: &[ExternalDetection],
    items: &[ClusterBundles],
    current: &ImportPicks,
    picks: State<Option<ImportPicks>>,
    parts: State<ImportParts>,
) -> Element {
    let mut children: Vec<Element> = vec![parts_bar(parts, true)];
    for detection in sources {
        // Profiles already going into OneClient's versions are not repeated
        let rest: Vec<&ExternalInstance> = detection
            .instances
            .iter()
            .filter(|i| current.get(&import_key(i)) != Some(&ImportMode::Merge))
            .collect();
        if rest.is_empty() {
            continue;
        }
        children.push(section_header(detection.launcher, &rest, current, picks));
        for instance in rest {
            let key = import_key(instance);
            children.push(
                ExtraRow {
                    on: current.get(&key) == Some(&ImportMode::Instance),
                    instance: instance.clone(),
                    key,
                    picks,
                }
                .into_element(),
            );
        }
    }
    let _ = items;

    panel(
        None,
        ScrollArea::new()
            .width(Size::fill())
            .height(Size::fill())
            .spacing(8.)
            .children(children)
            .into_element(),
    )
}

fn section_header(
    launcher: ExternalLauncher,
    rest: &[&ExternalInstance],
    current: &ImportPicks,
    mut picks: State<Option<ImportPicks>>,
) -> Element {
    let importable: Vec<String> = rest
        .iter()
        .filter(|i| i.unsupported_loader.is_none())
        .map(|i| import_key(i))
        .collect();
    let chosen = importable
        .iter()
        .filter(|k| current.contains_key(*k))
        .count();
    let all = chosen == importable.len() && chosen > 0;

    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(10.)
        .padding(Gaps::new(10., 22., 2., 4.))
        .child(launcher_logo(launcher, 24.))
        .child(
            label()
                .width(Size::flex(1.0))
                .text(format!(
                    "{}  ·  {}",
                    launcher.display_name(),
                    tf(
                        "oneclient.onboarding.import.extras.chosen",
                        &[&chosen, &importable.len()]
                    )
                ))
                .font_size(text_size(14.))
                .font_weight(FontWeight::SEMI_BOLD)
                .color(colors::fg_primary()),
        )
        .child(
            label()
                .text(if all {
                    t("oneclient.clusters.instance.import.clear")
                } else {
                    t("oneclient.clusters.instance.import.select_all")
                })
                .font_size(text_size(12.))
                .font_weight(FontWeight::MEDIUM)
                .color(colors::brand())
                .a11y_role(AccessibilityRole::Button)
                .cursor(CursorIcon::Pointer)
                .on_press(move |_| {
                    let mut guard = picks.write();
                    let map = guard.get_or_insert_with(ImportPicks::new);
                    for key in &importable {
                        if all {
                            map.remove(key);
                        } else {
                            map.insert(key.clone(), ImportMode::Instance);
                        }
                    }
                }),
        )
        .into_element()
}

#[derive(PartialEq)]
struct ExtraRow {
    instance: ExternalInstance,
    key: String,
    on: bool,
    picks: State<Option<ImportPicks>>,
}

impl Component for ExtraRow {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let mut picks = self.picks;
        let key = self.key.clone();
        let instance = &self.instance;
        let unsupported = instance.unsupported_loader.clone();

        let trailing = match &unsupported {
            Some(loader) => tf("oneclient.onboarding.import.unsupported", &[&loader]),
            None => played_ago(instance.hints.last_played).unwrap_or_default(),
        };

        let mut row = row_frame(self.on, *hovering.read() && unsupported.is_none())
            .child(check_box(self.on))
            .child(
                rect()
                    .width(Size::px(40.))
                    .height(Size::px(40.))
                    .corner_radius(rounded(8.))
                    .overflow(Overflow::Clip)
                    .child(version_art(&instance.mc_version, instance.icon.clone())),
            )
            .child(
                rect()
                    .vertical()
                    .width(Size::flex(1.0))
                    .spacing(3.)
                    .child(title_label(&instance.name))
                    .child(detail_label(details_line(instance))),
            )
            .child(
                label()
                    .text(trailing)
                    .font_size(text_size(12.))
                    .max_lines(1)
                    .color(colors::fg_secondary()),
            );

        if unsupported.is_some() {
            row = row.opacity(0.55).cursor(CursorIcon::NotAllowed);
        } else {
            row = row
                .on_pointer_enter(move |_| hovering.set(true))
                .on_pointer_leave(move |_| hovering.set(false))
                .on_press(move |_| {
                    let mut guard = picks.write();
                    let map = guard.get_or_insert_with(ImportPicks::new);
                    if map.remove(&key).is_none() {
                        map.insert(key.clone(), ImportMode::Instance);
                    }
                });
        }
        row
    }
}

// ---------------------------------------------------------------- shared

fn panel(header: Option<Element>, body: Element) -> Element {
    rect()
        .vertical()
        .width(Size::fill())
        .height(Size::fill())
        .content(Content::Flex)
        .corner_radius(rounded(12.))
        .background(colors::page_elevated())
        .border(border_all_color(1., colors::component_border()))
        .padding(Gaps::new_all(12.))
        .maybe_child(header)
        .child(
            rect()
                .width(Size::fill())
                .height(Size::flex(1.0))
                .child(body),
        )
        .into_element()
}

/// Shaped like the app's own instance rows
fn row_frame(on: bool, hovered: bool) -> Rect {
    let background = if on {
        colors::brand().with_a(36)
    } else if hovered {
        colors::component_bg_hover()
    } else {
        colors::component_bg()
    };
    let border = if on {
        colors::brand()
    } else if hovered {
        colors::component_border_hover()
    } else {
        colors::component_border()
    };
    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(60.))
        .padding(Gaps::new(0., 14., 0., 12.))
        .spacing(14.)
        .cross_align(Alignment::Center)
        .content(Content::Flex)
        .corner_radius(rounded(12.))
        .background(background)
        .border(border_all_color(1., border).alignment(BorderAlignment::Inner))
        .a11y_role(AccessibilityRole::CheckBox)
        .cursor(CursorIcon::Pointer)
}

fn version_art(version: &str, icon: Option<std::path::PathBuf>) -> DynamicArt {
    match oneclient_common::parse_mc_version(version) {
        Some(parsed) => DynamicArt::for_version(parsed.major, parsed.key(), None),
        None => DynamicArt::fallback(),
    }
    // The icon sits in the other launcher's folder, which the screenshot
    // loader behind a plain cover refuses
    .picked_cover(icon)
    .max_edge(ART_PREVIEW_EDGE)
}

fn title_label(text: &str) -> Element {
    label()
        .text(text.to_string())
        .font_size(text_size(14.))
        .font_weight(FontWeight::MEDIUM)
        .max_lines(1)
        .text_overflow(TextOverflow::Ellipsis)
        .width(Size::fill())
        .color(colors::fg_primary())
        .into_element()
}

fn detail_label(text: String) -> Element {
    label()
        .text(text)
        .font_size(text_size(12.))
        .max_lines(1)
        .text_overflow(TextOverflow::Ellipsis)
        .width(Size::fill())
        .color(colors::fg_secondary())
        .into_element()
}

fn check_box(checked: bool) -> Element {
    let (bg, border) = if checked {
        (colors::brand(), colors::brand())
    } else {
        (colors::component_bg(), colors::control_border())
    };
    rect()
        .center()
        .width(Size::px(18.))
        .height(Size::px(18.))
        .corner_radius(rounded(5.))
        .background(bg)
        .border(border_all_color(1.5, border))
        .maybe_child(checked.then(|| {
            Icon::new(IconType::Check)
                .size(12.)
                .color(colors::on_brand())
                .into_element()
        }))
        .into_element()
}

fn loader_text(instance: &ExternalInstance) -> String {
    match instance.loader {
        GameLoader::Vanilla
            if instance.hints.client_profile
                && instance.launcher != ExternalLauncher::MinecraftLauncher =>
        {
            tf(
                "oneclient.onboarding.import.client_features",
                &[&instance.launcher.display_name()],
            )
        }
        GameLoader::Vanilla => t("oneclient.onboarding.import.vanilla").to_string(),
        loader => loader.to_string(),
    }
}

fn count_text(n: usize, one: &'static str, many: &'static str) -> String {
    if n == 1 {
        t(one).to_string()
    } else {
        tf(many, &[&n])
    }
}

fn details_line(instance: &ExternalInstance) -> String {
    let hints = &instance.hints;
    let mut parts = vec![instance.mc_version.clone(), loader_text(instance)];
    if instance.linked_pack.is_some() {
        parts.push(t("oneclient.onboarding.import.modpack").to_string());
    } else if hints.mods > 0 {
        parts.push(count_text(
            hints.mods,
            "oneclient.onboarding.import.mods.one",
            "oneclient.onboarding.import.mods.other",
        ));
    }
    if hints.resource_packs > 0 {
        parts.push(count_text(
            hints.resource_packs,
            "oneclient.onboarding.import.packs.one",
            "oneclient.onboarding.import.packs.other",
        ));
    }
    if hints.worlds > 0 {
        parts.push(count_text(
            hints.worlds,
            "oneclient.onboarding.import.worlds.one",
            "oneclient.onboarding.import.worlds.other",
        ));
    }
    parts.join("  ·  ")
}

fn import_nav(
    next_enabled: bool,
    on_back: impl FnMut() + 'static,
    on_next: impl FnMut() + 'static,
) -> Element {
    let mut on_back = on_back;
    let mut on_next = on_next;
    rect()
        .horizontal()
        .width(Size::fill())
        .main_align(Alignment::End)
        .cross_align(Alignment::Center)
        .spacing(12.)
        .padding(Gaps::new(0., 40., 32., 40.))
        .child(
            Button::new()
                .secondary()
                .width(Size::px(128.))
                .on_press(move |_| on_back())
                .text(t("oneclient.common.back")),
        )
        .child(
            Button::new()
                .primary()
                .width(Size::px(140.))
                .enabled(next_enabled)
                .on_press(move |_| on_next())
                .text(t("oneclient.common.next"))
                .child(Icon::new(IconType::ArrowRight).size(16.)),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::onboarding::test_support::cluster;
    use std::path::PathBuf;

    fn instance(
        launcher: ExternalLauncher,
        id: &str,
        version: &str,
        client: bool,
    ) -> ExternalInstance {
        ExternalInstance {
            launcher,
            id: id.to_string(),
            name: id.to_string(),
            game_dir: PathBuf::from(id),
            mc_version: version.to_string(),
            loader: GameLoader::Vanilla,
            loader_version: None,
            icon: None,
            notes: None,
            groups: Vec::new(),
            played_secs: 0,
            settings: Default::default(),
            linked_pack: None,
            unsupported_loader: None,
            skipped_parts: Vec::new(),
            layout: Default::default(),
            hints: oneclient_core::ImportHints {
                client_profile: client,
                ..Default::default()
            },
        }
    }

    fn item(id: i64, version: &str) -> ClusterBundles {
        let mut c = cluster(id);
        c.mc_version = version.to_string();
        ClusterBundles {
            cluster: c,
            archives: Vec::new(),
        }
    }

    fn detection(
        launcher: ExternalLauncher,
        instances: Vec<ExternalInstance>,
    ) -> ExternalDetection {
        ExternalDetection {
            launcher,
            root: PathBuf::from(launcher.id()),
            instances,
            problem: None,
            settings: None,
        }
    }

    #[test]
    fn profiles_land_in_the_closest_oneclient_version() {
        let items = vec![item(1, "1.8.9"), item(2, "1.21.10"), item(3, "1.21.11")];
        let lunar = |v| instance(ExternalLauncher::Lunar, v, v, true);

        assert_eq!(
            merge_target(&lunar("1.8.9"), &items).map(|c| c.cluster.id),
            Some(1)
        );
        assert_eq!(
            merge_target(&lunar("1.21.4"), &items).map(|c| c.cluster.id),
            Some(3)
        );
        assert!(merge_target(&lunar("1.20.1"), &items).is_none());

        let modded = instance(ExternalLauncher::Prism, "p", "1.21.11", false);
        assert!(
            merge_target(&modded, &items).is_none(),
            "modded profiles stay whole"
        );
    }

    #[test]
    fn the_player_can_send_a_profile_to_another_version() {
        let items = vec![item(1, "1.8.9"), item(2, "1.21.10"), item(3, "1.21.11")];
        let lunar = |v| instance(ExternalLauncher::Lunar, v, v, true);
        let none = MergeTargets::new();

        // No family match: the newest version not newer than the profile
        let old = lunar("1.20.1");
        assert_eq!(
            chosen_target(&old, &items, &none).map(|c| c.cluster.id),
            Some(1)
        );
        // Older than everything: the oldest version there is
        assert_eq!(
            chosen_target(&lunar("1.7.10"), &items, &none).map(|c| c.cluster.id),
            Some(1)
        );

        let picked = MergeTargets::from([(import_key(&old), 2)]);
        assert_eq!(
            chosen_target(&old, &items, &picked).map(|c| c.cluster.id),
            Some(2)
        );
        // A pick of a version that is gone falls back to the automatic one
        let gone = MergeTargets::from([(import_key(&old), 99)]);
        assert_eq!(
            chosen_target(&old, &items, &gone).map(|c| c.cluster.id),
            Some(1)
        );

        let modded = instance(ExternalLauncher::Prism, "p", "1.21.11", false);
        assert!(chosen_target(&modded, &items, &picked).is_none());
    }

    #[test]
    fn the_main_client_fills_each_version_with_its_latest_profile() {
        let items = vec![item(1, "1.8.9"), item(2, "26.2")];
        let now = 1_000_000_000;
        let mut old_189 = instance(ExternalLauncher::Lunar, "old", "1.8.9", true);
        old_189.hints.last_played = Some(now - 90 * 86_400);
        let mut new_189 = instance(ExternalLauncher::Lunar, "new", "1.8.9", true);
        new_189.hints.last_played = Some(now - 86_400);
        // Lunar's own 26 profile with the player's mods still belongs in OneClient 26
        let mut lunar_26 = instance(ExternalLauncher::Lunar, "26", "26.2", true);
        lunar_26.hints.mods = 14;
        let mut pack = instance(ExternalLauncher::Lunar, "pack", "1.21.11", false);
        pack.hints.last_played = Some(now - 86_400);
        let prism = instance(ExternalLauncher::Prism, "p", "1.20.1", false);
        let dawn = instance(ExternalLauncher::Dawn, "d", "26.2", true);

        let sources = vec![
            detection(
                ExternalLauncher::Lunar,
                vec![
                    old_189.clone(),
                    new_189.clone(),
                    lunar_26.clone(),
                    pack.clone(),
                ],
            ),
            detection(ExternalLauncher::Dawn, vec![dawn.clone()]),
            detection(ExternalLauncher::Prism, vec![prism.clone()]),
        ];
        let picks = default_picks(&sources, Some(ExternalLauncher::Lunar), true, &items, now);

        assert_eq!(picks.get(&import_key(&new_189)), Some(&ImportMode::Merge));
        assert_eq!(picks.get(&import_key(&lunar_26)), Some(&ImportMode::Merge));
        assert!(!picks.contains_key(&import_key(&old_189)));
        assert!(
            !picks.contains_key(&import_key(&dawn)),
            "another client's profiles wait to be asked for"
        );
        assert_eq!(picks.get(&import_key(&pack)), Some(&ImportMode::Instance));
        assert_eq!(
            picks.get(&import_key(&prism)),
            Some(&ImportMode::Instance),
            "Prism instances come along by default"
        );

        let manual = default_picks(&sources, Some(ExternalLauncher::Lunar), false, &items, now);
        assert!(manual.values().all(|mode| *mode == ImportMode::Instance));

        let planned = planned_imports(&sources, &picks, &items, &MergeTargets::new());
        assert!(
            planned.last().is_some_and(|(_, target)| target.is_some()),
            "merges run last"
        );
    }

    #[test]
    fn every_launcher_has_its_logo() {
        for launcher in ExternalLauncher::ALL {
            assert!(
                AppAssets::get_bytes(&logo_asset(*launcher)).is_some(),
                "{} has no logo",
                launcher.display_name()
            );
        }
    }

    #[test]
    fn launchers_are_offered_in_a_fixed_order() {
        let order: Vec<ExternalLauncher> = import_sources(vec![
            detection(
                ExternalLauncher::MinecraftLauncher,
                vec![instance(
                    ExternalLauncher::MinecraftLauncher,
                    "m",
                    "1.21.11",
                    true,
                )],
            ),
            detection(
                ExternalLauncher::Prism,
                vec![instance(ExternalLauncher::Prism, "p", "1.21.11", false)],
            ),
            detection(ExternalLauncher::Dawn, Vec::new()),
            detection(
                ExternalLauncher::Lunar,
                vec![instance(ExternalLauncher::Lunar, "l", "1.8.9", true)],
            ),
            detection(
                ExternalLauncher::ModrinthApp,
                vec![instance(
                    ExternalLauncher::ModrinthApp,
                    "r",
                    "1.21.11",
                    false,
                )],
            ),
        ])
        .into_iter()
        .map(|d| d.launcher)
        .collect();
        assert_eq!(
            order,
            [
                ExternalLauncher::Lunar,
                ExternalLauncher::ModrinthApp,
                ExternalLauncher::Prism,
                ExternalLauncher::MinecraftLauncher
            ]
        );
    }
}
