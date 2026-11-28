//! Lunar's own version posters, so its versions look here the way they do
//! in Lunar: "Lunar 1.21" with the Tricky Trials poster

use freya::prelude::*;
use oneclient_core::{ExternalInstance, ExternalLauncher};

use crate::AppAssets;

/// The series Lunar has a poster for: `(1, 21)` is 1.21, `(26, 0)` is 26
const SERIES: [(u32, u32); 10] = [
    (1, 7),
    (1, 8),
    (1, 12),
    (1, 16),
    (1, 17),
    (1, 18),
    (1, 19),
    (1, 20),
    (1, 21),
    (26, 0),
];

/// One of Lunar's own versions (Lunar, and the Badlion and vanilla ones it
/// runs): these get Lunar's poster card
pub(crate) fn is_lunar_version(instance: &ExternalInstance) -> bool {
    instance.launcher == ExternalLauncher::Lunar && instance.hints.client_profile
}

/// The poster Lunar shows for this version, when there is one
pub(crate) fn poster_asset(instance: &ExternalInstance) -> Option<String> {
    is_lunar_version(instance)
        .then(|| poster_for(&instance.mc_version))
        .flatten()
}

/// Lunar's poster for the series a version belongs to, for any profile
/// Lunar runs: what a modpack or custom profile without art of its own gets
pub(crate) fn series_poster(instance: &ExternalInstance) -> Option<String> {
    (instance.launcher == ExternalLauncher::Lunar)
        .then(|| poster_for(&instance.mc_version))
        .flatten()
}

fn poster_for(version: &str) -> Option<String> {
    let mut parts = version.split('.').map(|part| {
        part.chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse::<u32>()
            .ok()
    });
    let first = parts.next()??;
    let series = if first == 1 {
        (1, parts.next()??)
    } else {
        (first, 0)
    };
    SERIES.contains(&series).then(|| match series {
        (1, minor) => format!("posters/lunar/1.{minor}.jpg"),
        (year, _) => format!("posters/lunar/{year}.jpg"),
    })
}

/// The poster, filling its box
pub(crate) fn poster_image(asset: &str) -> Option<Element> {
    let bytes = AppAssets::get_bytes(asset)?;
    Some(
        ImageViewer::new((asset.to_string(), bytes))
            .width(Size::fill())
            .height(Size::fill())
            .aspect_ratio(AspectRatio::Max)
            .image_cover(ImageCover::Center)
            .into_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_lunar_series_has_its_poster() {
        assert_eq!(
            poster_for("1.8.9").as_deref(),
            Some("posters/lunar/1.8.jpg")
        );
        assert_eq!(
            poster_for("1.21.11").as_deref(),
            Some("posters/lunar/1.21.jpg")
        );
        assert_eq!(poster_for("26.2").as_deref(), Some("posters/lunar/26.jpg"));
        assert_eq!(poster_for("1.9.4"), None);
        assert_eq!(poster_for("27.1"), None);
        assert_eq!(poster_for("snapshot"), None);
        for (major, minor) in SERIES {
            let version = if major == 1 {
                format!("1.{minor}")
            } else {
                format!("{major}.1")
            };
            let asset = poster_for(&version).unwrap();
            assert!(AppAssets::get(&asset).is_some(), "{asset} is not bundled");
        }
    }
}
