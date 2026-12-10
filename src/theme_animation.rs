//! Optional paid animation layers for otherwise free static themes.

use crate::account::{data_dir, now_unix};
use crate::panel_theme::sanitize_theme_extra_css;
use crate::theme_entitlements::{ThemeLicenseEntry, load_theme_licenses};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThemeAnimation {
    pub css: String,
    pub grant_plugin: String,
    pub label: String,
    pub purchase_url: String,
    pub delivery: String,
}

impl ThemeAnimation {
    pub fn validate(mut self) -> Result<Self, String> {
        self.css = self.css.trim().to_ascii_lowercase();
        if self.css.is_empty()
            || self.css.len() > 80
            || !self.css.ends_with(".css")
            || !self
                .css
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.')
        {
            return Err("animation.css must be a package-root CSS filename".into());
        }
        self.grant_plugin = self.grant_plugin.trim().to_ascii_lowercase();
        if self.grant_plugin.is_empty()
            || self.grant_plugin.len() > 120
            || !self
                .grant_plugin
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            return Err("animation.grant_plugin is invalid".into());
        }
        self.label = self.label.trim().to_string();
        if self.label.is_empty() || self.label.len() > 120 {
            return Err("animation.label must be 1-120 characters".into());
        }
        self.purchase_url = self.purchase_url.trim().to_string();
        if !self
            .purchase_url
            .starts_with("https://shop.newstargeted.com/")
            || self.purchase_url.len() > 500
        {
            return Err("animation.purchase_url must use the approved HTTPS shop".into());
        }
        self.delivery = self.delivery.trim().to_ascii_lowercase();
        if self.delivery != "protected-api" {
            return Err("animation.delivery must be protected-api".into());
        }
        Ok(self)
    }
}

fn normalized_theme_id(raw: &str) -> Result<String, String> {
    let id = raw.trim().to_ascii_lowercase();
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err("Theme id is invalid".into());
    }
    Ok(id)
}

pub fn load_installed_animation_css(
    theme_id: &str,
    animation: &ThemeAnimation,
) -> Result<String, String> {
    let id = normalized_theme_id(theme_id)?;
    let validated = animation.clone().validate()?;
    let path = data_dir()
        .join("installed-themes")
        .join(id)
        .join(validated.css);
    let raw = fs::read_to_string(&path)
        .map_err(|_| "Animated theme layer is not installed".to_string())?;
    let cleaned = sanitize_theme_extra_css(&raw);
    if cleaned.trim().is_empty() {
        return Err("Animated theme layer was empty after security filtering".into());
    }
    Ok(cleaned)
}

pub fn animation_locally_entitled(grant_plugin: &str) -> bool {
    let grant = grant_plugin.trim();
    let now = now_unix();
    load_theme_licenses().entries.iter().any(|entry| {
        entry.entitled
            && entry.expires_at_unix > now
            && entry.grant_plugin.eq_ignore_ascii_case(grant)
    })
}

/// Verify online every time animation is enabled. Any error safely leaves static mode active.
pub fn verify_animation_entitlement(
    theme_id: &str,
    animation: &ThemeAnimation,
) -> Result<ThemeLicenseEntry, String> {
    let id = normalized_theme_id(theme_id)?;
    let animation = animation.clone().validate()?;
    let archive = crate::theme_entitlements::download_protected_theme_component(
        &id,
        &animation.grant_plugin,
        "animation",
    )?;
    crate::theme_paid_install::install_paid_animation_layer(&id, &animation.css, &archive)?;
    load_theme_licenses()
        .entries
        .into_iter()
        .find(|entry| {
            entry.theme_id.eq_ignore_ascii_case(&id)
                && entry
                    .grant_plugin
                    .eq_ignore_ascii_case(&animation.grant_plugin)
                && entry.entitled
                && entry.expires_at_unix > now_unix()
        })
        .ok_or_else(|| "Animated background entitlement did not persist".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn animation() -> ThemeAnimation {
        ThemeAnimation {
            css: "animation.css".into(),
            grant_plugin: "cpn-themes-premium-pack".into(),
            label: "Animated snowfall".into(),
            purchase_url: "https://shop.newstargeted.com/shop/product/cpn-themes-premium-pack"
                .into(),
            delivery: "protected-api".into(),
        }
    }

    #[test]
    fn animation_metadata_is_restricted() {
        assert!(animation().validate().is_ok());
        let mut bad = animation();
        bad.css = "../outside.css".into();
        assert!(bad.validate().is_err());
        let mut remote = animation();
        remote.purchase_url = "https://example.com/product".into();
        assert!(remote.validate().is_err());
    }
}
