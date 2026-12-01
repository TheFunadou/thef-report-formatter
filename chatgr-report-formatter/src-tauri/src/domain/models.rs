use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DimensionCategory {
    pub id: String,
    pub dimension: String,
    pub match_value: String,
    pub display_name: String,
    pub color_hex: String,
    #[serde(default)]
    pub is_conversion: bool,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub is_system_default: bool,
}

/// Visual theme selected by the user. Defaults to light for older databases.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    pub fn from_setting(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "dark" => Theme::Dark,
            _ => Theme::Light,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub default_export_path: String,
    pub onboarding_completed: bool,
    #[serde(default)]
    pub theme: Theme,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CsvFileMetadata {
    pub path: String,
    pub file_name: String,
    pub file_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CsvPreviewData {
    pub path: String,
    pub file_name: String,
    pub delimiter: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_rows: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceFileItem {
    pub id: String,
    pub source_route: String,
    pub original_file_name: String,
    pub alias: Option<String>,
    pub added_at: String,
    pub last_seen_at: Option<String>,
    pub file_size: Option<u64>,
    pub modified_at: Option<String>,
    pub is_available: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimension_category_deserializes_without_optional_fields() {
        let json = r##"{
            "id": "prio-baja",
            "dimension": "priority",
            "matchValue": "baja",
            "displayName": "Baja",
            "colorHex": "#9CA3AF",
            "sortOrder": 1
        }"##;

        let parsed: DimensionCategory =
            serde_json::from_str(json).expect("should deserialize partial DimensionCategory");
        assert!(!parsed.is_conversion);
        assert!(!parsed.is_system_default);
        assert_eq!(parsed.sort_order, 1);
    }
}
