//! "What should come along?": what the picked instances hold, part by
//! part, with one switch for all of it

use freya::prelude::*;
use oneclient_core::{ExternalLauncher, ImportSurvey, Part, PartFinding};

use super::ImportCtx;
use super::card::{check_box, tri_check};
use super::plan::{LARGE_TERRAIN_BYTES, SourcePlan};
use super::source::GRID_GAP;
use super::sources::{count_text, size_text};
use crate::components::{Icon, IconType, ScrollArea, TooltipPlacement, use_tooltip_anchor};
use crate::i18n::{t, tf};
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::onboarding::{onboarding_compact, onboarding_dense};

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

fn part_icon(part: Part) -> IconType {
    match part {
        Part::Worlds => IconType::Globe01,
        Part::MapData => IconType::LayersThree01,
        Part::FarTerrain => IconType::Maximize01,
        Part::Servers => IconType::Users01,
        Part::Settings => IconType::Settings01,
        Part::ResourcePacks => IconType::PaintPour,
        Part::Shaders => IconType::Colors,
        Part::Screenshots => IconType::Eye,
        Part::Replays => IconType::Play,
        Part::Schematics => IconType::Pencil01,
        Part::Mods => IconType::Cube01,
        Part::ModSettings => IconType::Sliders04,
        Part::ClientSettings => IconType::LayoutTop,
        Part::Other => IconType::File02,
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

/// The parts found that apply, in screen order
pub(crate) fn shown_parts(survey: &ImportSurvey, source: &SourcePlan) -> Vec<Part> {
    survey
        .parts()
        .filter(|part| applicable(*part, source))
        .collect()
}

fn count_line(
    finding: &PartFinding,
    source: &SourcePlan,
    settings_layouts: Option<usize>,
) -> String {
    let n = finding.count;
    let mains = source.selected().filter(|(_, p)| p.main.is_some()).count();
    let own = source.selected_count() - mains;
    match finding.part {
        Part::Worlds => count_text(
            n,
            "oneclient.onboarding.import.bring.worlds.one",
            "oneclient.onboarding.import.bring.worlds.other",
        ),
        Part::MapData => count_text(
            n,
            "oneclient.onboarding.import.bring.places.one",
            "oneclient.onboarding.import.bring.places.other",
        ),
        Part::FarTerrain => count_text(
            n,
            "oneclient.onboarding.import.bring.places.one",
            "oneclient.onboarding.import.bring.places.other",
        ),
        Part::Servers if !finding.counted => {
            t("oneclient.onboarding.import.bring.server_list").to_string()
        }
        Part::Servers => count_text(
            n,
            "oneclient.onboarding.import.bring.servers.one",
            "oneclient.onboarding.import.bring.servers.other",
        ),
        Part::Settings => t("oneclient.onboarding.import.bring.settings").to_string(),
        Part::ResourcePacks => count_text(
            n,
            "oneclient.onboarding.import.bring.packs.one",
            "oneclient.onboarding.import.bring.packs.other",
        ),
        Part::Shaders => count_text(
            n,
            "oneclient.onboarding.import.bring.shaders.one",
            "oneclient.onboarding.import.bring.shaders.other",
        ),
        Part::Screenshots => count_text(
            n,
            "oneclient.onboarding.import.bring.screenshots.one",
            "oneclient.onboarding.import.bring.screenshots.other",
        ),
        Part::Replays => count_text(
            n,
            "oneclient.onboarding.import.bring.replays.one",
            "oneclient.onboarding.import.bring.replays.other",
        ),
        Part::Schematics => count_text(
            n,
            "oneclient.onboarding.import.bring.files.one",
            "oneclient.onboarding.import.bring.files.other",
        ),
        Part::Mods if mains > 0 => count_text(
            own,
            "oneclient.onboarding.import.bring.for_new.one",
            "oneclient.onboarding.import.bring.for_new.other",
        ),
        Part::Mods => count_text(
            n,
            "oneclient.onboarding.import.bring.mods.one",
            "oneclient.onboarding.import.bring.mods.other",
        ),
        Part::ModSettings if mains > 0 => count_text(
            own,
            "oneclient.onboarding.import.bring.for_new.one",
            "oneclient.onboarding.import.bring.for_new.other",
        ),
        Part::ModSettings => count_text(
            finding.instances,
            "oneclient.onboarding.import.bring.for_instances.one",
            "oneclient.onboarding.import.bring.for_instances.other",
        ),
        Part::ClientSettings => count_text(
            settings_layouts.unwrap_or(1),
            "oneclient.onboarding.import.bring.layouts.one",
            "oneclient.onboarding.import.bring.layouts.other",
        ),
        Part::Other => count_text(
            n,
            "oneclient.onboarding.import.bring.items.one",
            "oneclient.onboarding.import.bring.items.other",
        ),
    }
}

pub(crate) fn bring_body(
    ctx: &ImportCtx,
    source: &SourcePlan,
    settings_layouts: Option<usize>,
) -> Element {
    let Some(survey) = ctx.counts.clone() else {
        return placeholder(t("oneclient.onboarding.import.bring.looking").to_string());
    };
    let shown = shown_parts(&survey, source);
    if shown.is_empty() {
        return placeholder(t("oneclient.onboarding.import.bring.nothing_found").to_string());
    }
    let sizes = ctx.sizes.as_ref();
    let on: Vec<Part> = shown
        .iter()
        .copied()
        .filter(|p| source.parts.contains(*p))
        .collect();
    let all = on.len() == shown.len();
    let some = !on.is_empty();

    let mut plan = ctx.plan;
    let id = source.id.clone();
    let everything_parts = shown.clone();
    let total = ctx.bytes_to_copy(source);
    let everything = rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(if onboarding_dense() { 46. } else { 54. }))
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(12.)
        .padding(Gaps::new_symmetric(0., 16.))
        .corner_radius(rounded(12.))
        .background(if all {
            colors::brand().with_a(36)
        } else {
            colors::component_bg()
        })
        .border(
            border_all_color(
                1.5,
                if all {
                    colors::brand()
                } else {
                    colors::component_border()
                },
            )
            .alignment(BorderAlignment::Inner),
        )
        .a11y_role(AccessibilityRole::CheckBox)
        .cursor(CursorIcon::Pointer)
        .on_press(move |_| {
            let mut plan = plan.write();
            if let Some(source) = plan.source_mut(&id) {
                for part in &everything_parts {
                    source.parts.set(*part, !all);
                }
                source.parts_touched = true;
            }
        })
        .child(tri_check(all, some))
        .child(
            label()
                .text(t("oneclient.onboarding.import.bring.everything"))
                .font_size(text_size(14.5))
                .font_weight(FontWeight::SEMI_BOLD)
                .width(Size::flex(1.))
                .color(colors::fg_primary()),
        )
        .child(
            label()
                .text(match (some, total) {
                    (false, _) => t("oneclient.onboarding.import.bring.only_instances").to_string(),
                    (true, Some(bytes)) => tf(
                        "oneclient.onboarding.import.bring.about",
                        &[&size_text(bytes)],
                    ),
                    (true, None) => t("oneclient.onboarding.import.bring.measuring").to_string(),
                })
                .font_size(text_size(12.5))
                .max_lines(1)
                .color(colors::fg_secondary()),
        );

    let per_row = if onboarding_compact() { 2 } else { 3 };
    let rows: Vec<Element> = shown
        .chunks(per_row)
        .map(|chunk| {
            let mut line = rect()
                .horizontal()
                .width(Size::fill())
                .height(Size::px(if onboarding_dense() { 64. } else { 78. }))
                .content(Content::Flex)
                .spacing(GRID_GAP);
            for part in chunk {
                let finding = survey.get(*part).cloned();
                // The HUD handoff is a few small files; its size says nothing
                let bytes = sizes
                    .and_then(|s| s.get(*part))
                    .and_then(|f| f.bytes)
                    .filter(|_| *part != Part::ClientSettings);
                let large =
                    *part == Part::FarTerrain && bytes.is_some_and(|b| b > LARGE_TERRAIN_BYTES);
                let meta = finding
                    .as_ref()
                    .map(|f| count_line(f, source, settings_layouts))
                    .unwrap_or_default();
                let names = finding.map(|f| f.names).unwrap_or_default();
                line = line.child(rect().width(Size::flex(1.)).height(Size::fill()).child(
                    PartTile {
                        part: *part,
                        title: part_label(*part, source.launcher),
                        meta: if large {
                            t("oneclient.onboarding.import.bring.large").to_string()
                        } else {
                            meta
                        },
                        size: bytes.map(size_text),
                        measuring: sizes.is_none() && *part != Part::ClientSettings,
                        on: source.parts.contains(*part),
                        names,
                        source: source.id.clone(),
                        plan: ctx.plan,
                    },
                ));
            }
            for _ in chunk.len()..per_row {
                line = line.child(rect().width(Size::flex(1.)));
            }
            line.into_element()
        })
        .collect();

    ScrollArea::new()
        .width(Size::fill())
        .height(Size::fill())
        .child(
            rect()
                .vertical()
                .width(Size::fill())
                .spacing(GRID_GAP)
                .padding(Gaps::new(2., 16., 8., 0.))
                .child(everything)
                .children(rows)
                .maybe_child(no_hud_slot(source)),
        )
        .into_element()
}

/// Badlion's HUD has no converter yet: said where its tile would be,
/// never left out silently
fn no_hud_slot(source: &SourcePlan) -> Option<Element> {
    let mains = source.selected().any(|(_, p)| p.main.is_some());
    (source.launcher == ExternalLauncher::Badlion && mains).then(|| {
        rect()
            .horizontal()
            .width(Size::fill())
            .height(Size::px(if onboarding_dense() { 44. } else { 52. }))
            .content(Content::Flex)
            .cross_align(Alignment::Center)
            .spacing(12.)
            .padding(Gaps::new_symmetric(0., 16.))
            .corner_radius(rounded(12.))
            .border(
                border_all_color(1., colors::component_border()).alignment(BorderAlignment::Inner),
            )
            .child(
                Icon::new(IconType::LayoutTop)
                    .size(16.)
                    .color(colors::fg_secondary()),
            )
            .child(
                label()
                    .text(t("oneclient.onboarding.import.bring.badlion_hud"))
                    .font_size(text_size(12.5))
                    .width(Size::flex(1.))
                    .color(colors::fg_secondary()),
            )
            .into_element()
    })
}

fn placeholder(text: String) -> Element {
    rect()
        .horizontal()
        .width(Size::fill())
        .padding(Gaps::new_symmetric(40., 0.))
        .main_align(Alignment::Center)
        .child(
            label()
                .text(text)
                .font_size(text_size(14.))
                .color(colors::fg_secondary()),
        )
        .into_element()
}

#[derive(PartialEq)]
struct PartTile {
    part: Part,
    title: String,
    meta: String,
    size: Option<String>,
    measuring: bool,
    on: bool,
    /// What "Other files" holds, for its tooltip
    names: Vec<String>,
    source: String,
    plan: State<ImportPlan>,
}

use super::plan::ImportPlan;

impl Component for PartTile {
    fn render(&self) -> impl IntoElement {
        let mut hovering = use_state(|| false);
        let tip = (!self.names.is_empty()).then(|| self.names.join(", ").into_boxed_str());
        let tooltip = use_tooltip_anchor(tip, TooltipPlacement::Top);
        let hovered = *hovering.read();
        let (bg, border) = if self.on {
            (colors::brand().with_a(36), colors::brand())
        } else if hovered {
            (
                colors::component_bg_hover(),
                colors::component_border_hover(),
            )
        } else {
            (colors::component_bg(), colors::component_border())
        };
        let mut plan = self.plan;
        let source = self.source.clone();
        let part = self.part;
        let on = self.on;
        let dense = onboarding_dense();

        tooltip
            .attach(rect())
            .horizontal()
            .width(Size::fill())
            .height(Size::fill())
            .content(Content::Flex)
            .cross_align(Alignment::Center)
            .spacing(12.)
            .padding(Gaps::new_symmetric(0., 14.))
            .corner_radius(rounded(12.))
            .background(bg)
            .border(border_all_color(1.5, border).alignment(BorderAlignment::Inner))
            .a11y_role(AccessibilityRole::CheckBox)
            .cursor(CursorIcon::Pointer)
            .on_pointer_enter(move |_| hovering.set(true))
            .on_pointer_leave(move |_| hovering.set(false))
            .on_press(move |_| {
                let mut plan = plan.write();
                if let Some(source) = plan.source_mut(&source) {
                    source.parts.set(part, !on);
                    source.parts_touched = true;
                }
            })
            .child(check_box(self.on))
            .maybe_child((!dense).then(|| {
                rect()
                    .center()
                    .width(Size::px(34.))
                    .height(Size::px(34.))
                    .corner_radius(rounded(9.))
                    .background(colors::page_elevated())
                    .child(
                        Icon::new(part_icon(self.part))
                            .size(17.)
                            .color(colors::fg_primary()),
                    )
                    .into_element()
            }))
            .child(
                rect()
                    .vertical()
                    .width(Size::flex(1.))
                    .spacing(2.)
                    .child(
                        label()
                            .text(self.title.clone())
                            .font_size(text_size(if dense { 13. } else { 14. }))
                            .font_weight(FontWeight::SEMI_BOLD)
                            .max_lines(1)
                            .text_overflow(TextOverflow::Ellipsis)
                            .width(Size::fill())
                            .color(colors::fg_primary()),
                    )
                    .child(
                        rect()
                            .horizontal()
                            .width(Size::fill())
                            .content(Content::Flex)
                            .spacing(6.)
                            .child(
                                label()
                                    .text(self.meta.clone())
                                    .font_size(text_size(12.))
                                    .max_lines(1)
                                    .text_overflow(TextOverflow::Ellipsis)
                                    .width(Size::flex(1.))
                                    .color(colors::fg_secondary()),
                            )
                            .child(
                                label()
                                    .text(match (&self.size, self.measuring) {
                                        (Some(size), _) => size.clone(),
                                        (None, true) => {
                                            t("oneclient.onboarding.import.bring.measuring_short")
                                                .to_string()
                                        }
                                        (None, false) => String::new(),
                                    })
                                    .font_size(text_size(12.))
                                    .max_lines(1)
                                    .color(colors::fg_secondary().with_a(200)),
                            ),
                    ),
            )
    }
}

/// The reassurance under the parts, and what a client's main versions
/// leave behind
pub(crate) fn bring_note(source: &SourcePlan) -> String {
    let name = source.launcher.display_name();
    let mut note = tf("oneclient.onboarding.import.bring.note", &[&name]);
    let mains = source.selected().filter(|(_, p)| p.main.is_some()).count();
    if mains > 0 && mains == source.selected_count() {
        note.push(' ');
        note.push_str(&tf("oneclient.onboarding.import.bring.mods_stay", &[&name]));
    }
    note
}
