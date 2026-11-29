#![allow(dead_code)]

use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;

#[derive(Clone, Debug)]
pub struct PlayEvent {
    pub event_id: String,
    pub played_at: u64,
    pub device_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: u64,
    pub listened_secs: u64,
}

#[derive(Clone, Debug)]
pub struct RankedArtist {
    pub artist: String,
    pub plays: usize,
    pub total_secs: u64,
}

#[derive(Clone, Debug)]
pub struct RankedTrack {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub plays: usize,
    pub total_secs: u64,
}

#[derive(Clone, Debug)]
pub struct WrappedStats {
    pub year: i32,
    pub total_plays: usize,
    pub total_secs: u64,
    pub unique_tracks: usize,
    pub unique_artists: usize,
    pub top_artists: Vec<RankedArtist>,
    pub top_tracks: Vec<RankedTrack>,
    pub hour_secs: [u64; 24],
    pub peak_hour: usize,
    pub persona_title: &'static str,
    pub persona_desc: &'static str,
    pub weekday_secs: [u64; 7],
    pub peak_weekday: usize,
    pub month_secs: [u64; 12],
    pub peak_month: usize,
    pub device_count: usize,
}

pub const WEEKDAY_NAMES: [&str; 7] = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
pub const MONTH_NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];

pub fn release_status_now() -> (i32, bool, i64) {
    let now = Local::now();
    let yr = now.year();
    let unlocked = now.month() == 12;
    let days_left = if unlocked {
        0
    } else {
        NaiveDate::from_ymd_opt(yr, 12, 1)
            .map(|d| (d - now.date_naive()).num_days().max(0))
            .unwrap_or(0)
    };
    (yr, unlocked, days_left)
}

pub fn load_all_events() -> Vec<PlayEvent> {
    let paths = [
        crate::cloud_sync::pending_events_path(),
        crate::cloud_sync::synced_events_path(),
        crate::cloud_sync::remote_events_path(),
    ];
    let mut seen = HashSet::new();
    let mut events = Vec::new();
    for path in paths {
        let Ok(raw) = fs::read_to_string(path) else { continue };
        for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            let eid = v.get("event_id").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let played_at = v.get("played_at").and_then(|x| x.as_u64()).unwrap_or(0);
            let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if eid.is_empty() || played_at == 0 || title.is_empty() || !seen.insert(eid.clone()) {
                continue;
            }
            let listened_secs = v.get("listened_secs").and_then(|x| x.as_u64()).unwrap_or(0);
            if listened_secs < 15 { continue; }
            events.push(PlayEvent {
                event_id: eid,
                played_at,
                device_id: v.get("device_id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                title,
                artist: v.get("artist").and_then(|x| x.as_str()).unwrap_or("Artis Tidak Diketahui").trim().to_string(),
                album: v.get("album").and_then(|x| x.as_str()).unwrap_or("Single").trim().to_string(),
                duration_secs: v.get("duration_secs").and_then(|x| x.as_u64()).unwrap_or(0),
                listened_secs,
            });
        }
    }
    events.sort_by_key(|e| e.played_at);
    events
}

pub fn previous_wrapped_years(events: &[PlayEvent], current_year: i32) -> Vec<i32> {
    let mut yrs: Vec<i32> = events
        .iter()
        .filter_map(|e| Local.timestamp_opt(e.played_at as i64, 0).single().map(|dt| dt.year()))
        .filter(|&y| y < current_year)
        .collect();
    yrs.sort_unstable();
    yrs.dedup();
    yrs.reverse();
    yrs
}

fn persona_for_hour(h: usize) -> (&'static str, &'static str) {
    match h {
        5..=10 => ("Early Bird", "Paling sering memulai hari ditemani musik di pagi hari."),
        11..=14 => ("Midday Listener", "Musik setia menemani fokus dan aktivitas siangmu."),
        15..=18 => ("Golden Hour", "Sore hari jadi momen favoritmu bersantai dengan lagu pilihan."),
        19..=22 => ("Evening Chill", "Malam yang santai paling pas diisi playlist andalanmu."),
        _ => ("Night Owl", "Suasana larut malam hingga dini hari adalah jam emasmu."),
    }
}

pub fn compute_for_year(events: &[PlayEvent], year: i32) -> WrappedStats {
    let mut total_plays = 0usize;
    let mut total_secs = 0u64;
    let mut hour_secs = [0u64; 24];
    let mut weekday_secs = [0u64; 7];
    let mut month_secs = [0u64; 12];
    let mut devices = HashSet::new();
    let mut artist_map: HashMap<String, RankedArtist> = HashMap::new();
    let mut track_map: HashMap<(String, String), RankedTrack> = HashMap::new();

    for ev in events {
        let Some(dt) = Local.timestamp_opt(ev.played_at as i64, 0).single() else { continue };
        if dt.year() != year { continue; }
        total_plays += 1;
        total_secs += ev.listened_secs;
        hour_secs[dt.hour() as usize % 24] += ev.listened_secs;
        weekday_secs[dt.weekday().num_days_from_monday() as usize % 7] += ev.listened_secs;
        month_secs[dt.month0() as usize % 12] += ev.listened_secs;
        if !ev.device_id.is_empty() { devices.insert(ev.device_id.clone()); }

        let art_disp = if ev.artist.is_empty() { "Artis Tidak Diketahui" } else { &ev.artist };
        let art_entry = artist_map.entry(art_disp.to_lowercase()).or_insert_with(|| RankedArtist {
            artist: art_disp.to_string(),
            plays: 0,
            total_secs: 0,
        });
        art_entry.plays += 1;
        art_entry.total_secs += ev.listened_secs;

        let tr_key = (ev.title.to_lowercase(), art_disp.to_lowercase());
        let tr_entry = track_map.entry(tr_key).or_insert_with(|| RankedTrack {
            title: ev.title.clone(),
            artist: art_disp.to_string(),
            album: ev.album.clone(),
            plays: 0,
            total_secs: 0,
        });
        tr_entry.plays += 1;
        tr_entry.total_secs += ev.listened_secs;
    }

    let unique_artists = artist_map.len();
    let unique_tracks = track_map.len();
    let mut top_artists: Vec<RankedArtist> = artist_map.into_values().collect();
    top_artists.sort_by(|a, b| b.plays.cmp(&a.plays).then_with(|| b.total_secs.cmp(&a.total_secs)));
    top_artists.truncate(5);

    let mut top_tracks: Vec<RankedTrack> = track_map.into_values().collect();
    top_tracks.sort_by(|a, b| b.plays.cmp(&a.plays).then_with(|| b.total_secs.cmp(&a.total_secs)));
    top_tracks.truncate(10);

    let peak_hour = hour_secs.iter().enumerate().max_by_key(|&(_, s)| *s).map(|(i, _)| i).unwrap_or(20);
    let (persona_title, persona_desc) = persona_for_hour(peak_hour);
    let peak_weekday = weekday_secs.iter().enumerate().max_by_key(|&(_, s)| *s).map(|(i, _)| i).unwrap_or(0);
    let peak_month = month_secs.iter().enumerate().max_by_key(|&(_, s)| *s).map(|(i, _)| i).unwrap_or(0);

    WrappedStats {
        year,
        total_plays,
        total_secs,
        unique_tracks,
        unique_artists,
        top_artists,
        top_tracks,
        hour_secs,
        peak_hour,
        persona_title,
        persona_desc,
        weekday_secs,
        peak_weekday,
        month_secs,
        peak_month,
        device_count: devices.len(),
    }
}