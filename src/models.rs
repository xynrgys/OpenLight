use serde::{Serialize, Deserialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct UserData {
    pub name: String,
    pub color_hex: String,
    pub star_count: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ChoreData {
    pub id: i32,
    pub title: String,
    pub assignee_name: String,
    pub completed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CalendarEvent {
    pub title: String,
    pub start: i64, // Timestamp
    pub end: i64,
    pub user_name: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppState {
    pub users: Vec<UserData>,
    pub chores: Vec<ChoreData>,
    pub events: Vec<CalendarEvent>,
    pub google_refresh_token: Option<String>,
    pub ics_urls: Vec<String>,
}
