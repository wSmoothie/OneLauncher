use freya::prelude::*;
use oneclient_common::domain::GameLoader;
use oneclient_core::clusters::features::{FeatureSupport, UnsupportedReason};
use oneclient_db::models::ClusterKind;

use crate::components::{
    Button, IconType, OverlayPopup, TooltipPlacement, toggle_controlled, use_tooltip_anchor,
};
use crate::hooks::{
    ClusterAction, mutation_error, mutation_is_running, settled_or_loading, use_cluster_mutation,
    use_feature_support, use_game_snapshot, use_installs_snapshot, use_launcher,
};
use crate::i18n::{t, tf};
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;
use crate::view::app::settings::settings_row;

#[derive(PartialEq)]
pub(super) struct FeaturesRow {
    pub id: i64,
    pub name: String,
    pub version: String,
    pub loader: GameLoader,
    pub kind: ClusterKind,
    pub on: bool,
}

impl Component for FeaturesRow {
    fn render(&self) -> impl IntoElement {
        let id = self.id;
        let launcher = use_launcher();
        let revision = crate::launcher::state().map_or(0, |state| state.bundles.catalog_revision());
        let query = use_feature_support(id, revision);
        let support = if self.kind == ClusterKind::OneClient {
            FeatureSupport::BuiltIn
        } else {
            settled_or_loading(&query).unwrap_or(FeatureSupport::Unknown)
        };
        let on = self.on;
        let mutation = use_cluster_mutation();
        let pending = mutation_is_running(&mutation);
        let failed = mutation_error(&mutation).is_some();
        let game = use_game_snapshot();
        let installs = use_installs_snapshot();
        let busy = if game.is_active(id) || game.is_launch_pending(id) {
            Some(Busy::Game)
        } else if game.any_update_check()
            || installs.cluster_installing(id)
            || installs.is_modpack_job(id)
            || launcher.syncing_bundles
        {
            Some(Busy::Content)
        } else {
            None
        };
        let mut confirming = use_state(|| false);
        let disable_mutation = mutation.clone();
        let press = move |()| {
            if on {
                confirming.set(true);
            } else {
                mutation.mutate(ClusterAction::SetFeatures {
                    cluster_id: id,
                    on: true,
                });
            }
        };
        let confirm = move |()| {
            confirming.set(false);
            if busy.is_none() && !pending {
                disable_mutation.mutate(ClusterAction::SetFeatures {
                    cluster_id: id,
                    on: false,
                });
            }
        };

        FeaturesView {
            name: self.name.clone(),
            version: self.version.clone(),
            loader: self.loader.to_string(),
            support,
            on,
            pending,
            busy,
            failed,
            confirming: *confirming.read(),
            on_press: press.into(),
            on_cancel: (move |()| confirming.set(false)).into(),
            on_confirm: confirm.into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Busy {
    Game,
    Content,
}

#[derive(PartialEq)]
struct FeaturesView {
    name: String,
    version: String,
    loader: String,
    support: FeatureSupport,
    on: bool,
    pending: bool,
    busy: Option<Busy>,
    failed: bool,
    confirming: bool,
    on_press: EventHandler<()>,
    on_cancel: EventHandler<()>,
    on_confirm: EventHandler<()>,
}

impl Component for FeaturesView {
    fn render(&self) -> impl IntoElement {
        let built_in = self.support == FeatureSupport::BuiltIn;
        let available = self.on
            || matches!(
                self.support,
                FeatureSupport::Supported | FeatureSupport::SupportedWithLoaderSwitch(_)
            );
        let disabled = built_in || !available || self.busy.is_some() || self.pending;
        let description = if built_in {
            t("oneclient.cluster.settings.features.builtin").to_owned()
        } else if self.pending {
            if self.on {
                t("oneclient.cluster.settings.features.disabling").to_owned()
            } else {
                tf("oneclient.mutations.setting_up", &[&self.name])
            }
        } else if self.failed {
            t("oneclient.cluster.settings.features.retry").to_owned()
        } else if self.on {
            t("oneclient.cluster.settings.features.description").to_owned()
        } else {
            match &self.support {
                FeatureSupport::Unknown => {
                    t("oneclient.cluster.settings.features.checking").to_owned()
                }
                FeatureSupport::Unsupported(UnsupportedReason::NoBundlesForVersion) => tf(
                    "oneclient.cluster.settings.features.no_bundles",
                    &[&self.version],
                ),
                FeatureSupport::Unsupported(UnsupportedReason::WrongLoader { supported }) => tf(
                    "oneclient.cluster.settings.features.wrong_loader",
                    &[&self.loader, &self.version, supported],
                ),
                _ => t("oneclient.cluster.settings.features.description").to_owned(),
            }
        };
        let tooltip = if built_in || self.pending {
            None
        } else {
            self.busy.map(|busy| match busy {
                Busy::Game => t("oneclient.cluster.settings.features.close_game").into(),
                Busy::Content => t("oneclient.cluster.settings.features.wait_content").into(),
            })
        };
        let anchor = use_tooltip_anchor(tooltip, TooltipPlacement::Bottom);
        let switch = anchor.attach(
            rect().child(toggle_controlled(self.on, self.on_press.clone()).disabled(disabled)),
        );

        rect()
            .vertical()
            .width(Size::fill())
            .child(settings_row(
                IconType::Sliders04,
                t("oneclient.cluster.settings.features.title"),
                description,
                switch,
            ))
            .maybe_child(self.confirming.then(|| self.confirm_dialog()))
    }
}

impl FeaturesView {
    fn confirm_dialog(&self) -> Element {
        let close = self.on_cancel.clone();
        let cancel = self.on_cancel.clone();
        let confirm = self.on_confirm.clone();
        OverlayPopup::new()
            .on_close(move |()| close.call(()))
            .child(
                rect()
                    .width(Size::window_percent(100.))
                    .height(Size::window_percent(100.))
                    .center()
                    .child(
                        rect()
                            .vertical()
                            .width(Size::px(420.))
                            .max_width(Size::window_percent(92.))
                            .spacing(16.)
                            .padding(Gaps::new_all(20.))
                            .corner_radius(rounded(16.))
                            .background(colors::page_elevated())
                            .border(border_all_color(1., colors::component_border()))
                            .child(label()
                                .text(t("oneclient.cluster.settings.features.confirm.title"))
                                .font_size(text_size(18.))
                                .font_weight(FontWeight::SEMI_BOLD)
                                .color(colors::fg_primary()))
                            .child(label()
                                .text(tf("oneclient.cluster.settings.features.confirm.body", &[&self.name]))
                                .font_size(text_size(13.))
                                .color(colors::fg_secondary()))
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .main_align(Alignment::End)
                                    .spacing(8.)
                                    .child(Button::new().ghost().on_press(move |_| cancel.call(())).text(t("oneclient.common.cancel")))
                                    .child(Button::new().danger().enabled(self.busy.is_none()).on_press(move |_| confirm.call(())).text(t("oneclient.cluster.settings.features.confirm.button"))),
                            ),
                    ),
            )
            .into_element()
    }
}
