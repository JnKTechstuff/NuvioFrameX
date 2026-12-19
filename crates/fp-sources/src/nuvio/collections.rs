//! Read-only profile collections. Their folders reference installed addon
//! catalogs, so browsing reuses the same catalog paging path.

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;

use super::NuvioSource;
use crate::error::{Error, Result};

#[derive(Deserialize)]
pub(super) struct Collection {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub folders: Vec<Folder>,
}

#[derive(Deserialize)]
pub(super) struct Folder {
    pub id: String,
    pub title: String,
    #[serde(rename = "coverImageUrl", default)]
    pub cover_image_url: Option<String>,
    #[serde(rename = "catalogSources", default)]
    pub catalog_sources: Vec<CatalogSource>,
}

#[derive(Deserialize)]
pub(super) struct CatalogSource {
    #[serde(rename = "addonId")]
    pub addon_id: String,
    #[serde(rename = "type")]
    pub content_type: String,
    #[serde(rename = "catalogId")]
    pub catalog_id: String,
}

impl NuvioSource {
    pub(super) fn collections(&self) -> Result<Vec<Collection>> {
        let profile_id = self.state.lock().unwrap().config.profile_index;
        let rows = self.rpc(
            "sync_pull_collections",
            json!({ "p_profile_id": profile_id }),
        )?;
        let rows = rows
            .as_array()
            .ok_or_else(|| Error::parse("Nuvio collections", "expected array"))?;
        let Some(blob) = rows.first().and_then(|row| row.get("collections_json")) else {
            return Ok(Vec::new());
        };
        if blob.is_null() {
            return Ok(Vec::new());
        }
        serde_json::from_value::<Vec<Collection>>(blob.clone()).map_err(Into::into)
    }

    pub(super) fn hidden_home_catalogs(&self) -> Result<HashSet<String>> {
        let profile_id = self.state.lock().unwrap().config.profile_index;
        let rows = self.rpc(
            "sync_pull_home_catalog_settings",
            json!({
                "p_profile_id": profile_id, "p_platform": "vr"
            }),
        )?;
        let Some(settings) = rows
            .as_array()
            .and_then(|rows| rows.first())
            .and_then(|row| row.get("settings_json"))
        else {
            return Ok(HashSet::new());
        };
        Ok(settings
            .get("hidden_catalogs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect())
    }
}
