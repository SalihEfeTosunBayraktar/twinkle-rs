use serde::Deserialize;

// Uygulama seçici penceresi metinleri / App picker window strings
#[derive(Debug, Clone, Deserialize)]
pub struct AppPickerStrings {
    pub title: String,
    pub subtitle: String,
    pub search_placeholder: String,
    pub loading: String,
    pub no_match: String,
    pub empty: String,
    pub browse: String,
    pub add_selected: String,
    // {n} = işaretli uygulama sayısı / {n} = number of checked apps
    pub add_selected_count: String,
    pub cancel: String,
    pub browse_title: String,
    pub browse_filter: String,
}
