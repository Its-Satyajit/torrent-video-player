//! Embedded UI assets for the GPUI asset source.
//!
//! Icons come from the embedded `gpui-icons` Lucide set so every icon is the
//! upstream SVG with no separate asset files to maintain.

use gpui::{AssetSource, SharedString};
use gpui_icons::{LUCIDE_ASSET_NAMESPACE, LucideIcon};
use std::borrow::Cow;

const APP_ICON_LIGHT: &[u8] = include_bytes!("../assets/icons/app-icon.svg");
const APP_ICON_DARK: &[u8] = include_bytes!("../assets/icons/app-icon-dark.svg");
const APP_MARK: &[u8] = include_bytes!("../assets/icons/app-mark.svg");

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if let Some(rest) = path.strip_prefix(LUCIDE_ASSET_NAMESPACE) {
            let bytes = rest
                .strip_suffix(".svg")
                .and_then(LucideIcon::from_name)
                .map(|icon| Cow::Borrowed(icon.svg_bytes()));
            return Ok(bytes);
        }
        match path {
            "icons/app-icon.svg" => Ok(Some(Cow::Borrowed(APP_ICON_LIGHT))),
            "icons/app-icon-dark.svg" => Ok(Some(Cow::Borrowed(APP_ICON_DARK))),
            "icons/app-mark.svg" => Ok(Some(Cow::Borrowed(APP_MARK))),
            _ => Ok(None),
        }
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        if path.is_empty() || path == "icons" {
            let mut assets: Vec<SharedString> = LucideIcon::ALL
                .iter()
                .map(|icon| SharedString::from(icon.asset_path()))
                .collect();
            assets.push(SharedString::from("icons/app-icon.svg"));
            assets.push(SharedString::from("icons/app-icon-dark.svg"));
            assets.push(SharedString::from("icons/app-mark.svg"));
            return Ok(assets);
        }
        if path == "icons/lucide" || path == LUCIDE_ASSET_NAMESPACE {
            return Ok(LucideIcon::ALL
                .iter()
                .map(|icon| SharedString::from(icon.asset_path()))
                .collect());
        }
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_lucide_icons_through_the_asset_source() {
        let assets = Assets;
        let bytes = assets
            .load(LucideIcon::Search.asset_path())
            .unwrap()
            .expect("search icon bytes");
        assert!(bytes.starts_with(b"<svg"));
        assert!(
            assets
                .load("icons/lucide/not-a-real-icon.svg")
                .unwrap()
                .is_none()
        );
        assert!(
            assets
                .load("icons/app-icon.svg")
                .unwrap()
                .expect("light app icon")
                .starts_with(b"<?xml")
        );
        assert!(
            assets
                .load("icons/app-icon-dark.svg")
                .unwrap()
                .expect("dark app icon")
                .starts_with(b"<?xml")
        );
        assert!(assets.load("icons/old.svg").unwrap().is_none());
        assert!(!assets.list("").unwrap().is_empty());
        assert!(!assets.list("icons/lucide").unwrap().is_empty());
    }
}
