mod models;
mod auth;
mod calendar;
mod images;

use slint::{VecModel, Color, Image};
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::Mutex;
use crate::models::{AppState, UserData, ChoreData};
use std::fs;
use chrono::{DateTime, Utc, TimeZone};
use google_calendar3::CalendarHub;

slint::include_modules!();

const DATA_PATH: &str = "/home/pi/kiosk_data.json";
const PHOTO_DIR: &str = "/home/pi/photos";
const CALENDAR_DIR: &str = "/home/pi/calendars";

type GoogleAuth = yup_oauth2::authenticator::Authenticator<hyper_rustls::HttpsConnector<hyper::client::HttpConnector>>;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let main_window = MainWindow::new()?;
    let state = Arc::new(Mutex::new(load_state()));
    let last_activity = Arc::new(Mutex::new(Utc::now()));
    let google_auth: Arc<Mutex<Option<GoogleAuth>>> = Arc::new(Mutex::new(None));

    // Channels for OAuth communication
    let (auth_tx, mut auth_rx) = tokio::sync::watch::channel(("".to_string(), "".to_string()));

    // Initial UI setup from state
    {
        let s = state.lock().await;
        update_ui_from_state(main_window.as_weak(), &s);
    }

    let main_window_weak = main_window.as_weak();
    let state_for_stars = state.clone();
    let last_act_stars = last_activity.clone();

    // Reset activity timer helper
    let reset_activity = move || {
        let last_act = last_act_stars.clone();
        tokio::spawn(async move {
            let mut la = last_act.lock().await;
            *la = Utc::now();
        });
    };

    // Handle add_star callback
    let reset_act_c = reset_activity.clone();
    main_window.global::<FamilyStore>().on_add_star(move |name| {
        reset_act_c();
        let name_str = name.to_string();
        let state_c = state_for_stars.clone();
        let mw_weak = main_window_weak.clone();
        tokio::spawn(async move {
            let mut s = state_c.lock().await;
            if let Some(user) = s.users.iter_mut().find(|u| u.name == name_str) {
                user.star_count += 1;
                save_state(&s);
                update_ui_from_state(mw_weak, &s);
            }
        });
    });

    let mw_weak_chore = main_window.as_weak();
    let state_for_chores = state.clone();
    let reset_act_chore = reset_activity.clone();
    main_window.global::<ChoreStore>().on_toggle_chore(move |id, completed| {
        reset_act_chore();
        let state_c = state_for_chores.clone();
        let mw_weak = mw_weak_chore.clone();
        tokio::spawn(async move {
            let mut s = state_c.lock().await;
            let mut assignee_to_award = None;
            if let Some(chore) = s.chores.iter_mut().find(|c| c.id == id) {
                if completed && !chore.completed {
                    assignee_to_award = Some(chore.assignee_name.clone());
                }
                chore.completed = completed;
            }

            if let Some(assignee) = assignee_to_award {
                if let Some(user) = s.users.iter_mut().find(|u| u.name == assignee) {
                    user.star_count += 1;
                }
            }

            save_state(&s);
            update_ui_from_state(mw_weak, &s);
        });
    });

    // Sidebar/View change reset
    let reset_act_window = reset_activity.clone();
    let mw_weak_act = main_window.as_weak();
    main_window.on_toggle_sidebar(move || {
        reset_act_window();
        if let Some(mw) = mw_weak_act.upgrade() {
            mw.set_sidebar_visible(!mw.get_sidebar_visible());
        }
    });

    let reset_act_interaction = reset_activity.clone();
    main_window.on_interaction(move || {
        reset_act_interaction();
    });

    // Start background sync
    let state_for_sync = state.clone();
    let mw_weak_sync = main_window.as_weak();
    let google_auth_sync = google_auth.clone();
    tokio::spawn(async move {
        loop {
            let urls = {
                let s = state_for_sync.lock().await;
                s.ics_urls.clone()
            };

            let mut all_events = Vec::new();

            // 1. Fetch from remote ICS
            for url in urls {
                if let Ok(events) = calendar::fetch_ics(&url).await {
                    all_events.extend(events);
                }
            }

            // 2. Fetch from local ICS
            if let Ok(entries) = fs::read_dir(CALENDAR_DIR) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().map_or(false, |e| e == "ics") {
                        if let Ok(events) = calendar::fetch_ics(&path.to_string_lossy()).await {
                            all_events.extend(events);
                        }
                    }
                }
            }

            // 3. Fetch from Google Calendar
            let auth_opt = { google_auth_sync.lock().await.as_ref().cloned() };
            if let Some(auth) = auth_opt {
                let https = hyper_rustls::HttpsConnectorBuilder::new()
                    .with_native_roots()
                    .unwrap()
                    .https_only()
                    .enable_http1()
                    .build();
                let client = hyper::Client::builder().build(https);
                let hub = CalendarHub::new(client, auth);
                if let Ok(events) = calendar::fetch_google_calendar(&hub).await {
                    all_events.extend(events);
                }
            }

            {
                let mut s = state_for_sync.lock().await;
                s.events = all_events;
                save_state(&s);
                update_ui_from_state(mw_weak_sync.clone(), &s);
            }

            tokio::time::sleep(tokio::time::Duration::from_secs(15 * 60)).await;
        }
    });

    // Inactivity / Screensaver Loop
    let last_act_ss = last_activity.clone();
    let mw_weak_ss = main_window.as_weak();
    tokio::spawn(async move {
        let mut in_screensaver = false;
        let mut last_photo_change = Utc::now();
        loop {
            let now = Utc::now();
            let last = { *last_act_ss.lock().await };
            let diff = now - last;

            if diff.num_minutes() >= 5 {
                let mw_weak = mw_weak_ss.clone();
                if !in_screensaver || (now - last_photo_change).num_seconds() >= 60 {
                    in_screensaver = true;
                    last_photo_change = now;

                    let mw_for_size = mw_weak.clone();
                    tokio::spawn(async move {
                        let (tx, rx) = tokio::sync::oneshot::channel::<(u32, u32)>();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(mw) = mw_for_size.upgrade() {
                                let size = mw.window().size();
                                let _ = tx.send((size.width, size.height));
                            } else {
                                let _ = tx.send((800, 480));
                            }
                        });
                        let (w, h) = rx.await.unwrap_or((800, 480));

                        // Pick a random image from PHOTO_DIR
                        let photo = pick_next_photo(PHOTO_DIR, w, h);

                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(mw) = mw_weak.upgrade() {
                                if let Some(p) = photo {
                                    mw.set_screensaver_image(Image::from_rgb8(p));
                                }
                                mw.set_is_screensaver(true);
                            }
                        });
                    });
                }
            } else {
                if in_screensaver {
                    in_screensaver = false;
                    let mw_weak = mw_weak_ss.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(mw) = mw_weak.upgrade() {
                            mw.set_is_screensaver(false);
                        }
                    });
                }
            }
            tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;
        }
    });

    // Handle OAuth UI updates
    let mw_weak_auth = main_window.as_weak();
    tokio::spawn(async move {
        while auth_rx.changed().await.is_ok() {
            let (url, code) = auth_rx.borrow().clone();
            let mw_weak = mw_weak_auth.clone();
            if url.is_empty() { continue; }
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(mw) = mw_weak.upgrade() {
                    mw.set_auth_url(url.into());
                    mw.set_auth_code(code.into());
                    mw.set_is_onboarding(true);
                }
            });
        }
    });

    // Authentication setup
    let state_for_auth = state.clone();
    let auth_tx_c = auth_tx.clone();
    let mw_weak_auth_finish = main_window.as_weak();
    let google_auth_main = google_auth.clone();
    tokio::spawn(async move {
        // Placeholder secret
        let secret = yup_oauth2::ApplicationSecret {
            client_id: "PLACEHOLDER_ID".to_string(),
            client_secret: "PLACEHOLDER_SECRET".to_string(),
            token_uri: "https://oauth2.googleapis.com/token".to_string(),
            auth_uri: "https://accounts.google.com/o/oauth2/auth".to_string(),
            redirect_uris: vec!["http://localhost".to_string()],
            ..Default::default()
        };

        if let Ok(auth) = auth::get_google_auth(secret, auth_tx_c).await {
            {
                let mut ga = google_auth_main.lock().await;
                *ga = Some(auth.clone());
            }
            let scopes = &["https://www.googleapis.com/auth/calendar.readonly"];
            // Try to get a token to trigger the device flow if needed
            if let Ok(_token) = auth.token(scopes).await {
                let mw_weak = mw_weak_auth_finish.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(mw) = mw_weak.upgrade() {
                        mw.set_is_onboarding(false);
                    }
                });
            }
        }
    });

    main_window.run()?;
    Ok(())
}

fn pick_next_photo(dir: &str, w: u32, h: u32) -> Option<slint::SharedPixelBuffer<slint::Rgb8Pixel>> {
    use rand::seq::IteratorRandom;
    let paths = fs::read_dir(dir).ok()?;
    let entry = paths
        .flatten()
        .filter(|e| {
            let path = e.path();
            if !path.is_file() { return false; }
            if let Some(ext) = path.extension() {
                let ext = ext.to_string_lossy().to_lowercase();
                ext == "jpg" || ext == "jpeg" || ext == "png"
            } else {
                false
            }
        })
        .choose(&mut rand::thread_rng())?;

    images::load_and_resize_image(&entry.path(), w, h)
}

fn load_state() -> AppState {
    if let Ok(data) = fs::read_to_string(DATA_PATH) {
        if let Ok(state) = serde_json::from_str(&data) {
            return state;
        }
    }
    AppState {
        users: vec![
            UserData { name: "Mom".to_string(), color_hex: "#ff0000".to_string(), star_count: 0 },
            UserData { name: "Dad".to_string(), color_hex: "#00ff00".to_string(), star_count: 0 },
            UserData { name: "Alice".to_string(), color_hex: "#0000ff".to_string(), star_count: 0 },
            UserData { name: "Bob".to_string(), color_hex: "#ffff00".to_string(), star_count: 0 },
        ],
        chores: vec![
            ChoreData { id: 1, title: "Wash Dishes".to_string(), assignee_name: "Alice".to_string(), completed: false },
            ChoreData { id: 2, title: "Vacuum Floor".to_string(), assignee_name: "Bob".to_string(), completed: false },
        ],
        events: vec![],
        google_refresh_token: None,
        ics_urls: vec![],
    }
}

fn save_state(state: &AppState) {
    if let Ok(data) = serde_json::to_string_pretty(state) {
        let _ = fs::write(DATA_PATH, data);
    }
}

fn update_ui_from_state(window_weak: slint::Weak<MainWindow>, state: &AppState) {
    let users = state.users.clone();
    let chores = state.chores.clone();
    let events = state.events.clone();

    let _ = slint::invoke_from_event_loop(move || {
        if let Some(window) = window_weak.upgrade() {
            let family_members: Vec<FamilyMember> = users.iter().map(|u| {
                FamilyMember {
                    name: u.name.clone().into(),
                    color: parse_color(&u.color_hex),
                    star_count: u.star_count,
                }
            }).collect();
            window.global::<FamilyStore>().set_members(Rc::new(VecModel::from(family_members)).into());

            let chore_models: Vec<Chore> = chores.iter().map(|c| {
                let color = users.iter().find(|u| u.name == c.assignee_name).map(|u| parse_color(&u.color_hex)).unwrap_or(Color::from_rgb_u8(0,0,0));
                Chore {
                    id: c.id,
                    title: c.title.clone().into(),
                    assignee_name: c.assignee_name.clone().into(),
                    completed: c.completed,
                    assignee_color: color,
                }
            }).collect();
            window.global::<ChoreStore>().set_chores(Rc::new(VecModel::from(chore_models)).into());

            let event_models: Vec<CalendarEventUI> = events.iter().map(|e| {
                let start_dt: DateTime<Utc> = Utc.timestamp_opt(e.start, 0).unwrap();
                let color = if let Some(ref name) = e.user_name {
                    users.iter().find(|u| &u.name == name).map(|u| parse_color(&u.color_hex)).unwrap_or(Color::from_rgb_u8(128, 128, 128))
                } else {
                    Color::from_rgb_u8(128, 128, 128)
                };

                CalendarEventUI {
                    title: e.title.clone().into(),
                    start_time: start_dt.with_timezone(&chrono::Local).format("%H:%M").to_string().into(),
                    user_color: color,
                }
            }).collect();
            window.global::<CalendarStore>().set_events(Rc::new(VecModel::from(event_models)).into());
        }
    });
}

fn parse_color(hex: &str) -> Color {
    let r = u8::from_str_radix(&hex[1..3], 16).unwrap_or(0);
    let g = u8::from_str_radix(&hex[3..5], 16).unwrap_or(0);
    let b = u8::from_str_radix(&hex[5..7], 16).unwrap_or(0);
    Color::from_rgb_u8(r, g, b)
}
