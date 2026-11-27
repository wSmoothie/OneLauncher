//! TEMPORARY stand-in for the "OneClient features" switch, with the API the
//! features work agreed on. Only what the onboarding import needs works
//! here; the real module replaces this file when the two branches meet

use oneclient_common::domain::GameLoader;
use oneclient_db::models::ClusterId;

use crate::{LauncherResult, LauncherState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeatureSupport {
    /// OneClient's own versions: always on, can't be turned off
    BuiltIn,
    Supported,
    /// Vanilla with no mods: turning on switches to this loader, off
    /// switches back
    SupportedWithLoaderSwitch(GameLoader),
    Unsupported(UnsupportedReason),
    /// Bundle catalog not synced yet
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnsupportedReason {
    WrongLoader { supported: GameLoader },
    NoBundlesForVersion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleSelection {
    Defaults,
    Picked(Vec<String>),
}

/// For an instance that doesn't exist yet (onboarding cards)
pub async fn support_for(
    _state: &LauncherState,
    _mc_version: &str,
    loader: GameLoader,
    _has_mods: bool,
) -> FeatureSupport {
    if loader == GameLoader::Fabric {
        FeatureSupport::Supported
    } else {
        FeatureSupport::Unsupported(UnsupportedReason::NoBundlesForVersion)
    }
}

pub async fn cluster_support(
    state: &LauncherState,
    cluster_id: ClusterId,
) -> LauncherResult<FeatureSupport> {
    let cluster = state.clusters.get(cluster_id).await?;
    if cluster.kind == oneclient_cluster::ClusterKind::OneClient {
        return Ok(FeatureSupport::BuiltIn);
    }
    Ok(support_for(state, &cluster.mc_version, cluster.mc_loader, true).await)
}

pub async fn enable(
    state: &LauncherState,
    cluster_id: ClusterId,
    _selection: BundleSelection,
) -> LauncherResult<()> {
    state.clusters.set_takes_bundles(cluster_id).await?;
    oneclient_content::bundles::install_cluster_bundles(
        cluster_id,
        state.bundles.as_ref(),
        None,
        &state.services.content(),
        None,
    )
    .await?;
    Ok(())
}

pub async fn disable(_state: &LauncherState, _cluster_id: ClusterId) -> LauncherResult<()> {
    Ok(())
}
