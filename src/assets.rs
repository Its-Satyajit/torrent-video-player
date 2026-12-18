//! Embedded UI assets for the GPUI asset source.

use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "icons/house.svg" => Some(include_bytes!("../assets/icons/house.svg")),
            "icons/library.svg" => Some(include_bytes!("../assets/icons/library.svg")),
            "icons/download.svg" => Some(include_bytes!("../assets/icons/download.svg")),
            "icons/history.svg" => Some(include_bytes!("../assets/icons/history.svg")),
            "icons/settings.svg" => Some(include_bytes!("../assets/icons/settings.svg")),
            "icons/play.svg" => Some(include_bytes!("../assets/icons/play.svg")),
            "icons/search.svg" => Some(include_bytes!("../assets/icons/search.svg")),
            "icons/user.svg" => Some(include_bytes!("../assets/icons/user.svg")),
            "icons/menu.svg" => Some(include_bytes!("../assets/icons/menu.svg")),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec![
            "icons/house.svg".into(),
            "icons/library.svg".into(),
            "icons/download.svg".into(),
            "icons/history.svg".into(),
            "icons/settings.svg".into(),
            "icons/play.svg".into(),
            "icons/search.svg".into(),
            "icons/user.svg".into(),
            "icons/menu.svg".into(),
        ])
    }
}
