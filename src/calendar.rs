use icalendar::{Calendar, Component, EventLike, DatePerhapsTime};
use crate::models::CalendarEvent;
use reqwest;
use chrono::{TimeZone, Utc};
use google_calendar3::CalendarHub;
use hyper_rustls::HttpsConnector;
use hyper::client::HttpConnector;

pub async fn fetch_ics(url: &str) -> Result<Vec<CalendarEvent>, Box<dyn std::error::Error>> {
    let content = if url.starts_with("http") {
        reqwest::get(url).await?.text().await?
    } else {
        std::fs::read_to_string(url)?
    };
    let calendar = content.parse::<Calendar>()?;

    let mut events = Vec::new();
    for event in calendar.components.iter().filter_map(|c| c.as_event()) {
        let title = event.get_summary().unwrap_or("No Title").to_string();

        let start = event.get_start().map(|dt| match dt {
            DatePerhapsTime::Date(d) => Utc.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap()).unwrap().timestamp(),
            DatePerhapsTime::DateTime(dt) => match dt {
                icalendar::CalendarDateTime::Floating(dt) => Utc.from_local_datetime(&dt).unwrap().timestamp(),
                icalendar::CalendarDateTime::Utc(dt) => dt.timestamp(),
                icalendar::CalendarDateTime::WithTimezone { date_time, .. } => Utc.from_local_datetime(&date_time).unwrap().timestamp(),
            }
        }).unwrap_or(0);

        let end = event.get_end().map(|dt| match dt {
            DatePerhapsTime::Date(d) => Utc.from_local_datetime(&d.and_hms_opt(23, 59, 59).unwrap()).unwrap().timestamp(),
            DatePerhapsTime::DateTime(dt) => match dt {
                icalendar::CalendarDateTime::Floating(dt) => Utc.from_local_datetime(&dt).unwrap().timestamp(),
                icalendar::CalendarDateTime::Utc(dt) => dt.timestamp(),
                icalendar::CalendarDateTime::WithTimezone { date_time, .. } => Utc.from_local_datetime(&date_time).unwrap().timestamp(),
            }
        }).unwrap_or(start + 3600);

        events.push(CalendarEvent {
            title,
            start,
            end,
            user_name: None,
        });
    }

    Ok(events)
}

pub async fn fetch_google_calendar(hub: &CalendarHub<HttpsConnector<HttpConnector>>) -> Result<Vec<CalendarEvent>, Box<dyn std::error::Error>>
{
    let (_, calendar_list) = hub.calendar_list().list().doit().await?;
    let mut all_events = Vec::new();

    if let Some(items) = calendar_list.items {
        for calendar in items {
            if let Some(ref id) = calendar.id {
                let (_, events) = hub.events().list(id)
                    .time_min(Utc::now())
                    .doit().await?;

                if let Some(event_items) = events.items {
                    for event in event_items {
                        let title = event.summary.unwrap_or_else(|| "No Title".to_string());
                        let start = event.start.and_then(|s| s.date_time).map(|dt| dt.timestamp()).unwrap_or(0);
                        let end = event.end.and_then(|e| e.date_time).map(|dt| dt.timestamp()).unwrap_or(start + 3600);

                        all_events.push(CalendarEvent {
                            title,
                            start,
                            end,
                            user_name: None,
                        });
                    }
                }
            }
        }
    }

    Ok(all_events)
}
