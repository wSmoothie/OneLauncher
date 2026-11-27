//! "Which instances would you like to bring over?": the card grid for one
//! source, grouped the way someone coming from it thinks of it

use freya::prelude::*;
use oneclient_core::{ExternalDetection, ExternalInstance, SourceKind};

use super::ImportCtx;
use super::card::{InstanceCard, row_height};
use super::plan::{ImportKey, SourcePlan, importable, main_target};
use super::source::GRID_GAP;
use super::sources::{import_key, size_text};
use crate::components::{Icon, IconType, ScrollArea, TextInput};
use crate::i18n::{t, tf};
use crate::theme::{colors, rounded, text_size};
use crate::view::onboarding::onboarding_dense;

/// Past this many, a search box helps find one
const SEARCH_FROM: usize = 12;

/// Three across in the step's column, two on narrow windows, so a card's
/// footer keeps room for both its controls
fn per_row() -> usize {
    let width = Platform::get().current_window().root_size.read().width;
    if width >= 1000. { 3 } else { 2 }
}

/// A launcher's own groups only help once there are enough instances to
/// sort; a handful reads better as one grid
const GROUP_FROM: usize = 9;

/// The groups the grid is split into: a client's own versions apart from
/// its modpacks; a launcher's own groups when it has several
fn groups<'a>(
    detection: &'a ExternalDetection,
    shown: &[&'a ExternalInstance],
) -> Vec<(Option<String>, Vec<&'a ExternalInstance>)> {
    let launcher = detection.launcher;
    if launcher.kind() == SourceKind::Client {
        let (own, rest): (Vec<&ExternalInstance>, Vec<&ExternalInstance>) =
            shown.iter().partition(|i| i.hints.client_profile);
        let mut out = Vec::new();
        if !own.is_empty() {
            out.push((
                Some(tf(
                    "oneclient.onboarding.import.instances.group.client",
                    &[&launcher.display_name()],
                )),
                own,
            ));
        }
        if !rest.is_empty() {
            out.push((
                Some(t("oneclient.onboarding.import.instances.group.modded").to_string()),
                rest,
            ));
        }
        if out.len() == 1 {
            out[0].0 = None;
        }
        return out;
    }

    let mut names: Vec<String> = Vec::new();
    for instance in shown {
        if let Some(group) = instance.groups.first()
            && !names.contains(group)
        {
            names.push(group.clone());
        }
    }
    if names.len() < 2 || shown.len() < GROUP_FROM {
        return vec![(None, shown.to_vec())];
    }
    let mut out: Vec<(Option<String>, Vec<&ExternalInstance>)> = names
        .into_iter()
        .map(|name| {
            let members = shown
                .iter()
                .filter(|i| i.groups.first() == Some(&name))
                .copied()
                .collect();
            (Some(name), members)
        })
        .collect();
    let loose: Vec<&ExternalInstance> = shown
        .iter()
        .filter(|i| i.groups.is_empty())
        .copied()
        .collect();
    if !loose.is_empty() {
        out.push((
            Some(t("oneclient.onboarding.import.instances.group.ungrouped").to_string()),
            loose,
        ));
    }
    out
}

pub(crate) fn instances_body(
    ctx: &ImportCtx,
    detection: &ExternalDetection,
    source: &SourcePlan,
) -> Element {
    let query = ctx.search.read().trim().to_lowercase();
    let supported: Vec<&ExternalInstance> = detection
        .instances
        .iter()
        .filter(|i| importable(i))
        .collect();
    let unsupported: Vec<&ExternalInstance> = detection
        .instances
        .iter()
        .filter(|i| !importable(i))
        .collect();
    let searchable = supported.len() > SEARCH_FROM;
    let shown: Vec<&ExternalInstance> = supported
        .iter()
        .filter(|i| !searchable || query.is_empty() || i.name.to_lowercase().contains(&query))
        .copied()
        .collect();

    let mut body: Vec<Element> = Vec::new();
    let grouped = groups(detection, &shown);
    let mut index = 0usize;
    for (name, members) in &grouped {
        if let Some(name) = name {
            body.push(group_header(ctx, source, name, members));
        }
        body.push(grid(ctx, source, members, &mut index));
    }
    if shown.is_empty() && !query.is_empty() {
        body.push(
            rect()
                .width(Size::fill())
                .padding(Gaps::new_symmetric(36., 0.))
                .main_align(Alignment::Center)
                .horizontal()
                .child(
                    label()
                        .text(tf(
                            "oneclient.onboarding.import.instances.no_match",
                            &[&ctx.search.read().trim()],
                        ))
                        .font_size(text_size(14.))
                        .color(colors::fg_secondary()),
                )
                .into_element(),
        );
    }
    if !unsupported.is_empty() {
        let open = *ctx.show_unsupported.read();
        let mut toggle = ctx.show_unsupported;
        body.push(
            rect()
                .horizontal()
                .cross_align(Alignment::Center)
                .spacing(6.)
                .padding(Gaps::new(6., 0., 2., 0.))
                .a11y_role(AccessibilityRole::Button)
                .cursor(CursorIcon::Pointer)
                .on_press(move |_| toggle.toggle())
                .child(
                    Icon::new(if open {
                        IconType::ChevronDown
                    } else {
                        IconType::ChevronRight
                    })
                    .size(16.)
                    .color(colors::fg_secondary()),
                )
                .child(
                    label()
                        .text(tf(
                            "oneclient.onboarding.import.instances.unsupported",
                            &[&unsupported.len()],
                        ))
                        .font_size(text_size(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .color(colors::fg_secondary()),
                )
                .into_element(),
        );
        if open {
            body.push(grid(ctx, source, &unsupported, &mut index));
        }
    }

    let toolbar = toolbar(
        ctx,
        source,
        &supported,
        searchable,
        grouped.iter().all(|g| g.0.is_none()),
    );

    rect()
        .vertical()
        .width(Size::fill())
        .height(Size::fill())
        .content(Content::Flex)
        .spacing(12.)
        .child(
            rect()
                .width(Size::fill())
                .padding(Gaps::new(0., 16., 0., 0.))
                .child(toolbar),
        )
        .child(
            ScrollArea::new()
                .width(Size::fill())
                .height(Size::flex(1.))
                .child(
                    rect()
                        .vertical()
                        .width(Size::fill())
                        .spacing(GRID_GAP)
                        .padding(Gaps::new(2., 16., 12., 0.))
                        .children(body),
                ),
        )
        .into_element()
}

/// "5 of 6 selected", the search box and Select all / Clear
fn toolbar(
    ctx: &ImportCtx,
    source: &SourcePlan,
    supported: &[&ExternalInstance],
    searchable: bool,
    flat: bool,
) -> Element {
    let keys: Vec<ImportKey> = supported.iter().map(|i| import_key(i)).collect();
    let chosen = keys
        .iter()
        .filter(|k| source.picks.get(*k).is_some_and(|p| p.selected))
        .count();
    rect()
        .horizontal()
        .width(Size::fill())
        .height(Size::px(36.))
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(12.)
        .child(
            label()
                .text(tf(
                    "oneclient.onboarding.import.instances.counter",
                    &[&chosen, &keys.len()],
                ))
                .font_size(text_size(13.))
                .font_weight(FontWeight::MEDIUM)
                .max_lines(1)
                .color(colors::fg_secondary()),
        )
        .child(rect().width(Size::flex(1.)))
        .maybe_child(searchable.then(|| {
            rect()
                .width(Size::px(if onboarding_dense() { 180. } else { 240. }))
                .child(
                    TextInput::new(ctx.search)
                        .compact()
                        .placeholder(t("oneclient.onboarding.import.instances.search")),
                )
                .into_element()
        }))
        .maybe_child(flat.then(|| select_all(ctx, source, keys, chosen)))
        .into_element()
}

fn select_all(
    ctx: &ImportCtx,
    source: &SourcePlan,
    keys: Vec<ImportKey>,
    chosen: usize,
) -> Element {
    let all = chosen == keys.len() && chosen > 0;
    let mut plan = ctx.plan;
    let id = source.id.clone();
    label()
        .text(if all {
            t("oneclient.onboarding.import.instances.clear")
        } else {
            t("oneclient.onboarding.import.instances.select_all")
        })
        .font_size(text_size(13.))
        .font_weight(FontWeight::SEMI_BOLD)
        .max_lines(1)
        .color(colors::brand())
        .a11y_role(AccessibilityRole::Button)
        .cursor(CursorIcon::Pointer)
        .on_press(move |_| plan.write().set_all(&id, &keys, !all))
        .into_element()
}

fn group_header(
    ctx: &ImportCtx,
    source: &SourcePlan,
    name: &str,
    members: &[&ExternalInstance],
) -> Element {
    let keys: Vec<ImportKey> = members.iter().map(|i| import_key(i)).collect();
    let chosen = keys
        .iter()
        .filter(|k| source.picks.get(*k).is_some_and(|p| p.selected))
        .count();
    rect()
        .horizontal()
        .width(Size::fill())
        .content(Content::Flex)
        .cross_align(Alignment::Center)
        .spacing(12.)
        .padding(Gaps::new(6., 0., 0., 0.))
        .child(
            label()
                .text(name.to_string())
                .font_size(text_size(14.))
                .font_weight(FontWeight::SEMI_BOLD)
                .max_lines(1)
                .color(colors::fg_primary()),
        )
        .child(
            rect()
                .width(Size::flex(1.))
                .height(Size::px(1.))
                .background(colors::component_border()),
        )
        .child(select_all(ctx, source, keys, chosen))
        .into_element()
}

fn grid(
    ctx: &ImportCtx,
    source: &SourcePlan,
    members: &[&ExternalInstance],
    index: &mut usize,
) -> Element {
    let per_row = per_row();
    let plan = ctx.plan.read();
    let rows: Vec<Element> = members
        .chunks(per_row)
        .map(|chunk| {
            let any_selected = chunk.iter().any(|i| {
                importable(i) && source.picks.get(&import_key(i)).is_some_and(|p| p.selected)
            });
            let height = row_height(any_selected);
            let mut line = rect()
                .horizontal()
                .width(Size::fill())
                .height(Size::px(height))
                .content(Content::Flex)
                .spacing(GRID_GAP);
            for instance in chunk {
                let key = import_key(instance);
                let pick = source
                    .picks
                    .get(&key)
                    .copied()
                    .unwrap_or(super::plan::InstancePick {
                        selected: false,
                        main: None,
                        features: false,
                    });
                let target = main_target(instance, &ctx.items)
                    .map(|cb| (cb.cluster.id, cb.cluster.mc_version.clone()));
                let claimed_by = target.as_ref().and_then(|(id, _)| {
                    plan.claims(Some(&key))
                        .get(id)
                        .and_then(|other| ctx.name_of(other))
                });
                line = line.child(rect().width(Size::flex(1.)).height(Size::fill()).child(
                    InstanceCard {
                        instance: (*instance).clone(),
                        source: source.id.clone(),
                        key: key.clone(),
                        pick,
                        target,
                        claimed_by,
                        support: ctx.support.get(&key).cloned(),
                        plan: ctx.plan,
                        menu: ctx.menu,
                        toast: ctx.toast,
                        names: ctx.names.clone(),
                        height,
                        index: *index,
                    },
                ));
                *index += 1;
            }
            // A short last row keeps the columns of the rows above
            for _ in chunk.len()..per_row {
                line = line.child(rect().width(Size::flex(1.)));
            }
            line.into_element()
        })
        .collect();
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(GRID_GAP)
        .children(rows)
        .into_element()
}

/// "5 instances · about 6.8 GB to copy"
pub(crate) fn tally(ctx: &ImportCtx, source: &SourcePlan) -> String {
    let n = source.selected_count();
    if n == 0 {
        return t("oneclient.onboarding.import.tally.nothing").to_string();
    }
    match ctx.bytes_to_copy(source) {
        Some(bytes) if n == 1 => tf(
            "oneclient.onboarding.import.tally.one",
            &[&size_text(bytes)],
        ),
        Some(bytes) => tf(
            "oneclient.onboarding.import.tally.other",
            &[&n, &size_text(bytes)],
        ),
        None => tf("oneclient.onboarding.import.tally.measuring", &[&n]),
    }
}

/// The note under the grid: a just-moved version, or the tally
pub(crate) fn instances_note(ctx: &ImportCtx, source: &SourcePlan) -> Element {
    if let Some(toast) = ctx.toast.read().clone() {
        return rect()
            .horizontal()
            .width(Size::fill())
            .cross_align(Alignment::Center)
            .spacing(8.)
            .padding(Gaps::new_symmetric(6., 10.))
            .corner_radius(rounded(8.))
            .background(colors::brand().with_a(30))
            .child(
                Icon::new(IconType::InfoCircle)
                    .size(14.)
                    .color(colors::brand()),
            )
            .child(
                label()
                    .text(toast)
                    .font_size(text_size(12.5))
                    .color(colors::fg_primary()),
            )
            .into_element();
    }
    super::frame::note_line(IconType::InfoCircle, tally(ctx, source), None)
}
