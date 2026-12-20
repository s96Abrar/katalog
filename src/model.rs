#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<i64>, // unix seconds
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<String>, // SHORTCUTURL / Firefox keyword
    #[serde(default)]
    pub folder: Vec<String>, // canonical path, e.g. ["Toolbar", "Dev"]
    #[serde(default)]
    pub sources: Vec<String>, // "chrome" | "firefox" | "safari" | "html"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subcategory: Option<String>, // set only inside a user-rule category
}
