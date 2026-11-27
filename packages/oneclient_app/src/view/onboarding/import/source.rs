//! "Where are you coming from?" and "Find your launcher": picking the
//! first source, and the cards and choices other screens reuse

use freya::prelude::*;
use oneclient_core::{
    ExternalDetection, ExternalLauncher, detect_external_folder, same_external_folder,
};

use super::plan::{ImportPlan, Screen, Stage};
use super::sources::{
    instances_text, is_featured, launcher_logo, launcher_rank, newest_of, played_ago, source_id,
};
use crate::components::{Icon, IconType};
use crate::hooks::{Actions, ClusterBundles};
use crate::i18n::{t, tf};
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::onboarding::{onboarding_compact, onboarding_dense};

pub(crate) const GRID_GAP: f32 = 12.;
const SUPPORTED_TILE_H: f32 = 36.;
const SUPPORTED_GAP: f32 = 6.;
const SUPPORTED_PAD: f32 = 10.;
const SUPPORTED_HEADER_H: f32 = 34.;
const SUPPORTED_TOP: f32 = 8.;
/// What a picker page spends outside its body: the onboarding bar, the
/// frame's padding, the heading and the Back/Next bar
const PAGE_CHROME_H: f32 = 310.;

/// Everything a source card needs to start that source's screens
#[derive(Clone)]
pub(crate) struct Starter {
    pub(crate) plan: State<ImportPlan>,
    pub(crate) direction: State<Option<f32>>,
    pub(crate) items: Vec<ClusterBundles>,
    /// OneClient's versions are known, so defaults can be worked out
    pub(crate) ready: bool,
}

impl Starter {
    /// Picks `detection` from `on` (and goes on to its instances when the
    /// step is ready)
    pub(crate) fn start(&self, detection: &ExternalDetection, on: Stage) {
        let mut plan = self.plan;
        let mut direction = self.direction;
        let id = source_id(detection);
        let mut plan = plan.write();
        if on != Stage::Another {
            plan.choose_first(Some(id.clone()));
        }
        if !self.ready {
            return;
        }
        plan.open_source(detection, &self.items, on, now_secs());
        direction.set(Some(1.));
        plan.go(Screen::new(Stage::Instances, Some(id)));
    }
}

pub(crate) fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Three across, two on narrow windows so launcher names fit
pub(crate) fn columns() -> usize {
    let width = Platform::get().current_window().root_size.read().width;
    if width < 1000. { 2 } else { 3 }
}

fn card_height() -> f32 {
    if onboarding_dense() { 76. } else { 152. }
}

/// Cards in rows; a shorter last row sits in the middle unless `left`
pub(crate) fn card_rows(cards: Vec<Element>, left: bool) -> Vec<Element> {
    let height = card_height();
    let per_row = columns();
    let mut rows: Vec<Element> = Vec::new();
    let mut cards = cards.into_iter().peekable();
    while cards.peek().is_some() {
        let row: Vec<Element> = cards.by_ref().take(per_row).collect();
        let short = (per_row - row.len()) as f32;
        let (gap, tail) = if left {
            (0., short)
        } else {
            (short / 2., short / 2.)
        };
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
        if tail > 0. {
            line = line.child(rect().width(Size::flex(tail)));
        }
        rows.push(line.into_element());
    }
    rows
}

/// A launcher found on this PC, as a card to pick
pub(crate) fn launcher_card(
    detection: &ExternalDetection,
    active: bool,
    latest: bool,
    on_press: impl FnMut(()) + 'static,
) -> Element {
    let launcher = detection.launcher;
    let unreadable = detection.problem.is_some();
    let mut meta = if unreadable {
        t("oneclient.onboarding.import.source.unreadable").to_string()
    } else {
        instances_text(detection.instances.len())
    };
    if !unreadable && let Some(played) = played_ago(newest_of(detection)) {
        meta = format!("{meta}  ·  {played}");
    }
    PickCard {
        logo: PickLogo::Launcher(launcher),
        title: launcher.display_name().to_string(),
        meta,
        trailing: Trailing::Radio(active),
        badge: latest.then(|| t("oneclient.onboarding.import.source.recent").to_string()),
        ghost: false,
        disabled: unreadable,
        on_press: on_press.into(),
    }
    .into_element()
}

pub(crate) fn source_grid(
    sources: &[ExternalDetection],
    plan: State<ImportPlan>,
    starter: Starter,
) -> Element {
    let featured: Vec<&ExternalDetection> =
        sources.iter().filter(|d| is_featured(d.launcher)).collect();
    let latest = sources
        .iter()
        .filter_map(|d| newest_of(d).map(|at| (at, d.launcher)))
        .max_by_key(|(at, _)| *at)
        .map(|(_, launcher)| launcher);
    let others = sources.len() - featured.len();
    let first = plan.read().first.clone();

    let mut cards: Vec<Element> = featured
        .iter()
        .map(|d| {
            let starter = starter.clone();
            let detection = (*d).clone();
            launcher_card(
                d,
                first.as_deref() == Some(source_id(d).as_str()),
                latest == Some(d.launcher),
                move |()| starter.start(&detection, Stage::Source),
            )
        })
        .collect();
    let mut more_plan = plan;
    let mut direction = starter.direction;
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
            disabled: false,
            on_press: (move |()| {
                direction.set(Some(1.));
                more_plan.write().go(Screen::new(Stage::More, None));
            })
            .into(),
        }
        .into_element(),
    );

    let mut fresh_plan = plan;
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(GRID_GAP)
        .children(card_rows(cards, false))
        .child(FreshChoice {
            active: first.is_none(),
            on_press: (move |()| fresh_plan.write().choose_first(None)).into(),
        })
        .into_element()
}

pub(crate) fn more_page(
    sources: &[ExternalDetection],
    plan: State<ImportPlan>,
    extra: State<Vec<ExternalDetection>>,
    starter: Starter,
    dispatch: Actions,
) -> Element {
    let first = plan.read().first.clone();
    let mut cards: Vec<Element> = sources
        .iter()
        .filter(|d| !is_featured(d.launcher))
        .map(|d| {
            let starter = starter.clone();
            let detection = d.clone();
            launcher_card(
                d,
                first.as_deref() == Some(source_id(d).as_str()),
                false,
                move |()| starter.start(&detection, Stage::More),
            )
        })
        .collect();
    let pick_folder: EventHandler<()> = {
        let listed = sources.to_vec();
        (move |()| {
            pick_launcher_folder(
                dispatch.clone(),
                extra,
                listed.clone(),
                starter.clone(),
                Stage::More,
            );
        })
        .into()
    };
    cards.push(folder_card(pick_folder.clone()));

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(GRID_GAP)
        .children(card_rows(cards, false))
        .maybe_child(supported_section(sources, pick_folder).map(|section| {
            rect()
                .width(Size::fill())
                .padding(Gaps::new(SUPPORTED_TOP, 0., 0., 0.))
                .child(section)
                .into_element()
        }))
        .into_element()
}

pub(crate) fn folder_card(on_press: EventHandler<()>) -> Element {
    PickCard {
        logo: PickLogo::Icon(IconType::Folder),
        title: t("oneclient.onboarding.import.more.folder.title").to_string(),
        meta: t("oneclient.onboarding.import.more.folder.description").to_string(),
        trailing: Trailing::Chevron,
        badge: None,
        ghost: true,
        disabled: false,
        on_press,
    }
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
pub(crate) fn more_page_fits(sources: &[ExternalDetection]) -> bool {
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
pub(crate) enum PickLogo {
    Launcher(ExternalLauncher),
    Icon(IconType),
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Trailing {
    Chevron,
    Radio(bool),
}

/// One choice on the "where are you coming from" pages
#[derive(PartialEq)]
pub(crate) struct PickCard {
    pub(crate) logo: PickLogo,
    pub(crate) title: String,
    pub(crate) meta: String,
    pub(crate) trailing: Trailing,
    pub(crate) badge: Option<String>,
    /// A way onward rather than a launcher: drawn quieter
    pub(crate) ghost: bool,
    /// Found but unreadable: shown, not pickable
    pub(crate) disabled: bool,
    pub(crate) on_press: EventHandler<()>,
}

impl Component for PickCard {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let on_press = self.on_press.clone();
        let hovered = *hovering.read() && !self.disabled;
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

        let mut card = rect()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .corner_radius(rounded(if compact { 14. } else { 16. }))
            .background(bg)
            .border(border_all_color(1.5, border).alignment(BorderAlignment::Inner))
            .a11y_role(match self.trailing {
                Trailing::Radio(_) => AccessibilityRole::RadioButton,
                Trailing::Chevron => AccessibilityRole::Button,
            });
        if self.disabled {
            card = card.opacity(0.55).cursor(CursorIcon::NotAllowed);
        } else {
            card = card
                .cursor(CursorIcon::Pointer)
                .on_pointer_enter(move |_| hovering.set(true))
                .on_pointer_leave(move |_| hovering.set(false))
                .on_press(move |_| on_press.call(()));
        }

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
pub(crate) struct FreshChoice {
    pub(crate) active: bool,
    pub(crate) on_press: EventHandler<()>,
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

/// Reads a launcher install the player picked; a recognised one joins the
/// list and starts its screens
pub(crate) fn pick_launcher_folder(
    dispatch: Actions,
    mut extra: State<Vec<ExternalDetection>>,
    listed: Vec<ExternalDetection>,
    starter: Starter,
    on: Stage,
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
                // The same install picked by hand is the one already listed
                let known = listed
                    .iter()
                    .find(|d| same_external_folder(&d.root, &detection.root))
                    .cloned();
                let detection = match known {
                    Some(known) => known,
                    None => {
                        extra.write().push(detection.clone());
                        detection
                    }
                };
                starter.start(&detection, on);
            }
            Ok(_) => dispatch
                .notify(t("oneclient.onboarding.import.more.folder.unknown"))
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

pub(crate) fn logo_tile(logo: Element, size: f32) -> Element {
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

pub(crate) fn radio_dot(active: bool) -> Element {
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
