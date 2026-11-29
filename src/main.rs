#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod cloud_sync;
mod scraper;
mod translator;
mod storage;
mod ui_account;
mod ui_dl_modal;
mod ui_equalizer;
mod ui_library;
mod ui_playlist;
mod ui_lyrics;
mod ui_theme;
mod ui_wrapped;
mod wrapped;

use audio::*;
use ui_theme::*;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use eframe::egui::viewport::ResizeDirection;
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Shape, Stroke, UiBuilder,
    Vec2, ViewportCommand,
};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::tag::Accessor;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone)]
struct Track {
    path: PathBuf,
    title: String,
    artist: String,
    album: String,
    duration: Duration,
    format_info: String,
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Home,
    Playlist,
    CustomPlaylists,
    Equalizer,
    Favorites,
}

#[derive(PartialEq, Clone, Copy)]
enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(PartialEq, Clone, Copy)]
struct NavState {
    page: Page,
    show_lyrics: bool,
    lyrics_fullscreen: bool,
    pl_detail: bool,
    pl_idx: usize,
    pl_creating: bool,
    pl_picking: bool,
}

enum CloudReply { LoginOk(cloud_sync::LoginResult), LoginErr(String), SyncDone(cloud_sync::SyncResult) }

struct TransJob {
    path: PathBuf,
    lines: Vec<String>,
    lang: String,
    api_key: String, title: String, artist: String,
}


struct ScrapeJob {
    path: PathBuf,
    title: String,
    artist: String,
    album: String,
    dur_secs: u64,
    missing: scraper::MissingInfo,
}

struct AvatarCropState {
    raw_img: image::DynamicImage,
    preview_tex: egui::TextureHandle,
    zoom: f32,
    pan: Vec2,
}


struct SpatialPlayerApp {
    hidden_tracks: HashSet<PathBuf>,
    _sink_handle: MixerDeviceSink,
    player: Player,
    shared: Arc<SharedAudioState>,
    tracks: Vec<Track>,
    play_queue: Vec<usize>,
    favorites: HashSet<PathBuf>,
    playlists: Vec<(String, Vec<PathBuf>)>,
    selected_playlist: usize,
    new_playlist_name: String,
    show_add_menu: bool,
    current_index: Option<usize>,
    active_cover: Option<egui::TextureHandle>,
    backdrop_tex: Option<egui::TextureHandle>,
    thumb_cache: HashMap<PathBuf, Option<egui::TextureHandle>>,
    page: Page,
    is_playing: bool,
    volume: f32,
    shuffle: bool,
    repeat: RepeatMode,
    search_query: String,
    status_msg: String,
    is_seeking: bool,
    seek_preview: f32,
    resume_pos_secs: f32,
    win_size: [f32; 2],
    win_pos: Option<[f32; 2]>,
    win_maximized: bool,
    fl_win_size: [f32; 2],
    fl_win_pos: Option<[f32; 2]>,
    account_modal_open: bool,
    account_tab: u8,
    username: String,
    profile_avatar: Option<egui::TextureHandle>,
    user_bio: String,
    avatar_path: Option<PathBuf>,
    music_folder: Option<PathBuf>,
    avatar_crop: Option<AvatarCropState>,
    dark_mode: bool,
    trans_line1_enabled: bool,
    trans_line1_mode: String,
    trans_line2_enabled: bool,
    trans_line2_mode: String,
    ai_api_key: String,
    account_email: String,
    google_client_id: String,
    google_client_secret: String,
    google_refresh_token: String,
    profile_updated_at: u64,
    device_id: String,
    cloud_busy: bool,
    cloud_status: String,
    cloud_rx: Receiver<CloudReply>,
    cloud_tx: Sender<CloudReply>,
    pending_events_cnt: usize,
    track_listen_secs: f32,
    track_logged_current: bool,
    last_auto_sync: Option<std::time::Instant>,
    auto_sync_enabled: bool,
    trans_job_tx: Sender<TransJob>,
    trans_res_rx: Receiver<translator::TranslationResult>,
    trans_in_flight: HashSet<(PathBuf, String)>,
    trans_cache: HashMap<(PathBuf, String), Vec<String>>,
    missing_map: HashMap<PathBuf, scraper::MissingInfo>,
    scrape_job_tx: Sender<ScrapeJob>,
    scrape_res_rx: Receiver<scraper::FetchedMetadata>,
    scrape_cancel: Arc<AtomicBool>,
    scrape_in_flight: Vec<PathBuf>,
    scrape_notes: HashMap<PathBuf, String>,
    scrape_prog_rx: Receiver<(PathBuf, u8, String)>,
    scrape_progress: HashMap<PathBuf, u8>,
    scrape_batch_total: usize,
    scrape_batch_done: usize,
    just_finished_rows: HashMap<PathBuf, f32>,
    missing_artists: Vec<String>,
    artist_job_tx: Sender<String>,
    artist_res_rx: Receiver<(String, Option<scraper::ArtistInfo>)>,
    artist_in_flight: Vec<String>,
    toasts: Vec<(String, std::time::Instant)>,
    parallax: Vec2,
    eq_enabled: bool,
    preamp_db: f32,
    bass_db: f32,
    treble_db: f32,
    bands_db: [f32; 10],
    active_preset: &'static str,
    show_lyrics: bool,
    lyrics_cache_path: Option<PathBuf>,
    lyrics_fullscreen: bool,
    floating_lyrics: bool,
    lyrics_lines: Vec<ui_lyrics::LyricLine>,
    lyrics_is_synced: bool,
    lyrics_font_scale: f32,
    wrapped_open: bool,
    wrapped_slide: u8,
    wrapped_year: i32,
    wrapped_preview_unlock: bool,
    wrapped_events: Vec<wrapped::PlayEvent>,
    wrapped_stats: Option<wrapped::WrappedStats>,
    wrapped_shot_pending: Option<PathBuf>,
    wrapped_shot_msg: Arc<std::sync::Mutex<Option<String>>>,
    active_bg_color: Color32,
    bar_height: f32,
    pl_detail_open: bool,
    pl_creating: bool,
    pl_picking: bool,
    nav_history: Vec<NavState>,
    nav_cursor: usize,
}

impl SpatialPlayerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::light();
        visuals.selection.bg_fill = TEXT_INK;
        visuals.widgets.active.bg_fill = TEXT_INK;
        visuals.widgets.noninteractive.bg_fill = BG_BAR;
        cc.egui_ctx.set_visuals(visuals);

        let mut fonts = egui::FontDefinitions::default();
        for jp_path in [
            r"C:\Windows\Fonts\YuGothR.ttc",
            r"C:\Windows\Fonts\meiryo.ttc",
            r"C:\Windows\Fonts\msgothic.ttc",
        ] {
            if let Ok(bytes) = fs::read(jp_path) {
                fonts.font_data.insert("jp_font".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
                fonts.families.entry(egui::FontFamily::Proportional).or_default().push("jp_font".to_owned());
                break;
            }
        }
        if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\malgun.ttf") {
            fonts.font_data.insert("kr_font".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.entry(egui::FontFamily::Proportional).or_default().push("kr_font".to_owned());
        }
        cc.egui_ctx.set_fonts(fonts);

        let mut sink_handle =
            DeviceSinkBuilder::open_default_sink().expect("Gagal membuka perangkat audio");
        sink_handle.log_on_drop(false);
        let player = Player::connect_new(sink_handle.mixer());
        let volume = 0.85;
        player.set_volume(volume);

        let (job_tx, job_rx) = mpsc::channel::<ScrapeJob>();
        let (res_tx, res_rx) = mpsc::channel::<scraper::FetchedMetadata>();
        let (prog_tx, prog_rx) = mpsc::channel::<(PathBuf, u8, String)>();
        let scrape_cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&scrape_cancel);

        thread::spawn(move || {
            while let Ok(job) = job_rx.recv() {
                if cancel_worker.load(Ordering::Relaxed) {
                    continue;
                }
                let p_prog = job.path.clone();
                let meta = scraper::fetch_for_track(
                    job.path,
                    job.title,
                    job.artist,
                    job.album,
                    job.dur_secs,
                    job.missing,
                    |pct, note| {
                        let _ = prog_tx.send((p_prog.clone(), pct, note.to_string()));
                    },
                );
                let _ = res_tx.send(meta);
            }
        });

        let (art_job_tx, art_job_rx) = mpsc::channel::<String>();
        let (art_res_tx, art_res_rx) = mpsc::channel::<(String, Option<scraper::ArtistInfo>)>();
        let art_cancel = Arc::clone(&scrape_cancel);
        thread::spawn(move || {
            while let Ok(artist_name) = art_job_rx.recv() {
                if art_cancel.load(Ordering::Relaxed) {
                    continue;
                }
                let info = scraper::fetch_and_save_artist(&artist_name);
                let _ = art_res_tx.send((artist_name, info));
            }
        });
        let (cloud_tx, cloud_rx) = mpsc::channel::<CloudReply>();
        let (tr_job_tx, tr_job_rx) = mpsc::channel::<TransJob>();
        let (tr_res_tx, tr_res_rx) = mpsc::channel::<translator::TranslationResult>();
        let tr_rx = Arc::new(std::sync::Mutex::new(tr_job_rx));
        for _ in 0..2 {
            let rx = Arc::clone(&tr_rx);
            let tx = tr_res_tx.clone();
            thread::spawn(move || loop {
                let job = {
                    let Ok(guard) = rx.lock() else { break };
                    guard.recv()
                };
                let Ok(job) = job else { break };
                let res = translator::fetch_translation_with_key(job.path, job.lines, job.lang, &job.api_key, &job.title, &job.artist);
                let _ = tx.send(res);
            });
        } 

        let mut app = Self {
            _sink_handle: sink_handle,
            player,
            shared: Arc::new(SharedAudioState::new()),
            tracks: Vec::new(),
            play_queue: Vec::new(),
            favorites: HashSet::new(),
            hidden_tracks: HashSet::new(),
            playlists: vec![("Playlist Saya".to_string(), Vec::new())],
            selected_playlist: 0,
            new_playlist_name: String::new(),
            show_add_menu: false,
            current_index: None,
            active_cover: None,
            backdrop_tex: None,
            thumb_cache: HashMap::new(),
            page: Page::Home,
            is_playing: false,
            volume,
            shuffle: false,
            repeat: RepeatMode::Off,
            search_query: String::new(),
            status_msg: "Siap memutar".to_string(),
            is_seeking: false,
            seek_preview: 0.0,
            resume_pos_secs: 0.0,
            win_size: [1020.0, 680.0],
            win_pos: None,
            win_maximized: false,
            fl_win_size: [460.0, 210.0],
            fl_win_pos: None,
            account_modal_open: false,
            account_tab: 0,
            username: "Pengguna".to_string(),
            profile_avatar: None,
            user_bio: "Menikmati musik setiap hari".to_string(),
            avatar_path: None,
            music_folder: None,
            avatar_crop: None,
            dark_mode: false,
            trans_line1_enabled: true,
            trans_line1_mode: "Romanji".to_string(),
            trans_line2_enabled: true,
            trans_line2_mode: "Bahasa Indonesia".to_string(),
            missing_map: HashMap::new(),
            scrape_job_tx: job_tx,
            scrape_res_rx: res_rx,
            scrape_cancel,
            scrape_in_flight: Vec::new(),
            scrape_notes: HashMap::new(),
            scrape_prog_rx: prog_rx,
            scrape_progress: HashMap::new(),
            scrape_batch_total: 0,
            scrape_batch_done: 0,
            just_finished_rows: HashMap::new(),
            missing_artists: Vec::new(),
            artist_job_tx: art_job_tx,
            artist_res_rx: art_res_rx,
            artist_in_flight: Vec::new(),
            toasts: Vec::new(),
            parallax: Vec2::ZERO,
            eq_enabled: true,
            preamp_db: 0.0,
            bass_db: 0.0,
            treble_db: 0.0,
            bands_db: [0.0; 10],
            active_preset: "Flat",
            show_lyrics: false,
            trans_job_tx: tr_job_tx,
            trans_res_rx: tr_res_rx,
            trans_in_flight: HashSet::new(),
            trans_cache: HashMap::new(),
            ai_api_key: String::new(),
            account_email: String::new(),
            google_client_id: String::new(),
            google_client_secret: String::new(),
            google_refresh_token: String::new(),
            profile_updated_at: 0,
            device_id: cloud_sync::get_or_create_device_id(),
            cloud_busy: false,
            cloud_status: "Belum terhubung".to_string(),
            cloud_rx,
            cloud_tx,
            pending_events_cnt: cloud_sync::count_pending_events(),
            track_listen_secs: 0.0,
            track_logged_current: false,
            last_auto_sync: None,
            auto_sync_enabled: true,
            lyrics_cache_path: None,
            lyrics_fullscreen: false,
            floating_lyrics: false,
            lyrics_lines: Vec::new(),
            lyrics_is_synced: false,
            lyrics_font_scale: 1.0,
            wrapped_open: false,
            wrapped_slide: 0,
            wrapped_year: wrapped::release_status_now().0,
            wrapped_preview_unlock: false,
            wrapped_events: Vec::new(),
            wrapped_stats: None,
            wrapped_shot_pending: None,
            wrapped_shot_msg: Arc::new(std::sync::Mutex::new(None)),
            active_bg_color: Color32::from_rgb(36, 42, 52),
            bar_height: 66.0,
            pl_detail_open: false,
            pl_creating: false,
            pl_picking: false,
            nav_history: vec![NavState {
                page: Page::Home,
                show_lyrics: false,
                lyrics_fullscreen: false,
                pl_detail: false,
                pl_idx: 0,
                pl_creating: false,
                pl_picking: false,
            }],
            nav_cursor: 0,
        };

        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let music_dir = PathBuf::from(profile).join("Music");
            if music_dir.exists() {
                app.scan_folder(&music_dir);
            }
        }
        app.load_user_data();
        if !app.account_email.is_empty() && !app.google_refresh_token.is_empty() {
            app.cloud_status = format!("Terhubung: {}", app.account_email);
            let (cid, csec) = app.effective_google_creds();
            if !cid.is_empty() && !csec.is_empty() {
                app.trigger_drive_sync(false);
            }
        }
        app.play_queue = (0..app.tracks.len()).collect();
        app.refresh_missing_metadata();
        if let Some(mdir) = app.music_folder.clone() {
            let def_dir = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Music"));
            if mdir.exists() && def_dir.as_ref() != Some(&mdir) {
                let last_p = app.current_index.and_then(|i| app.tracks.get(i)).map(|t| t.path.clone());
                app.scan_folder(&mdir);
                app.tracks.retain(|t| !app.hidden_tracks.contains(&t.path));
                if let Some(lp) = last_p {
                    app.current_index = app.tracks.iter().position(|t| t.path == lp);
                }
                app.play_queue = (0..app.tracks.len()).collect();
                app.refresh_missing_metadata();
            }
        } else if let Some(p) = std::env::var_os("USERPROFILE") {
            let d = PathBuf::from(p).join("Music");
            if d.exists() {
                app.music_folder = Some(d);
            }
        }
        if let Some(ap) = app.avatar_path.clone() {
            app.load_profile_avatar(&cc.egui_ctx, &ap);
        }
        app.toasts.clear();
        let initial_path = app
            .current_index
            .and_then(|i| app.tracks.get(i))
            .or_else(|| app.tracks.first())
            .map(|t| t.path.clone());
        if let Some(p) = initial_path {
            app.load_active_cover(&cc.egui_ctx, &p);
        }
        app
    }

    fn sync_eq_to_audio(&self) {
        self.shared.eq_enabled.store(self.eq_enabled, Ordering::Relaxed);
        self.shared.preamp_cd_db.store((self.preamp_db * 100.0) as i32, Ordering::Relaxed);
        self.shared.bass_cd_db.store((self.bass_db * 100.0) as i32, Ordering::Relaxed);
        self.shared.treble_cd_db.store((self.treble_db * 100.0) as i32, Ordering::Relaxed);
        for i in 0..10 {
            self.shared.bands_cd_db[i].store((self.bands_db[i] * 100.0) as i32, Ordering::Relaxed);
        }
        self.shared.bump();
    }

    fn apply_preset(&mut self, name: &'static str, bands: [f32; 10], bass: f32, treble: f32) {
        self.active_preset = name;
        self.bands_db = bands;
        self.bass_db = bass;
        self.treble_db = treble;
        self.eq_enabled = true;
        self.sync_eq_to_audio();
        self.save_user_data();
    }

    fn read_track_metadata(path: &Path) -> Track {
        let fallback_title = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let ext = path.extension().unwrap_or_default().to_string_lossy().to_uppercase();

        let mut title = fallback_title;
        let mut artist = "Artis Tidak Diketahui".to_string();
        let mut album = "Single".to_string();
        let mut duration = Duration::ZERO;
        let mut format_info = ext.clone();

        if let Ok(tagged) = lofty::read_from_path(path) {
            let props = tagged.properties();
            duration = props.duration();
            let sr = props.sample_rate().map(|s| format!("{:.1} kHz", s as f32 / 1000.0)).unwrap_or_default();
            let br = props.audio_bitrate().map(|b| format!(" • {} kbps", b)).unwrap_or_default();
            if !sr.is_empty() {
                format_info = format!("{} • {}{}", ext, sr, br);
            }
            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                if let Some(t) = tag.title().filter(|s| !s.trim().is_empty()) {
                    title = t.to_string();
                }
                if let Some(a) = tag.artist().filter(|s| !s.trim().is_empty()) {
                    artist = a.to_string();
                }
                if let Some(al) = tag.album().filter(|s| !s.trim().is_empty()) {
                    album = al.to_string();
                }
            }
        }

        Track { path: path.to_path_buf(), title, artist, album, duration, format_info }
    }
    fn load_profile_avatar(&mut self, ctx: &egui::Context, path: &Path) {
        self.profile_avatar = None;
        if let Ok(bytes) = fs::read(path) {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let thumb = img.thumbnail(256, 256).to_rgba8();
                let size = [thumb.width() as usize, thumb.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, &thumb);
                self.profile_avatar = Some(ctx.load_texture(
                    "user_profile_avatar",
                    color_img,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
    }
    
    fn open_avatar_crop(&mut self, ctx: &egui::Context, src: &Path) {
        if let Ok(bytes) = fs::read(src) {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let raw_img = if img.width().max(img.height()) > 1200 {
                    img.thumbnail(1200, 1200)
                } else {
                    img
                };
                let thumb = raw_img.thumbnail(512, 512).to_rgba8();
                let size = [thumb.width() as usize, thumb.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, &thumb);
                let preview_tex = ctx.load_texture(
                    "avatar_crop_preview",
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                self.avatar_crop = Some(AvatarCropState {
                    raw_img,
                    preview_tex,
                    zoom: 1.0,
                    pan: Vec2::ZERO,
                });
                return;
            }
        }
        self.push_toast("Gagal membuka gambar".to_string());
    }

    fn save_cropped_avatar(&mut self, ctx: &egui::Context, cropped: image::DynamicImage) {
        let resized = cropped.resize_exact(256, 256, image::imageops::FilterType::Triangle);
        let data_file = Self::data_file_path();
        if let Some(dir) = data_file.parent() {
            let _ = fs::create_dir_all(dir);
            let dest = dir.join("avatar.png");
            if let Ok(mut f) = File::create(&dest) {
                if resized.write_to(&mut f, image::ImageFormat::Png).is_ok() {
                    self.avatar_path = Some(dest.clone());
                    self.load_profile_avatar(ctx, &dest);
                    self.profile_updated_at = cloud_sync::now_secs();
                    self.save_user_data();
                    self.push_toast("Foto profil 1:1 diperbarui".to_string());
                    return;
                }
            }
        }
        self.push_toast("Gagal menyimpan foto profil".to_string());
    }
    fn clear_profile_avatar(&mut self) {
        if let Some(dir) = Self::data_file_path().parent() {
            let _ = fs::remove_file(dir.join("avatar.png"));
        }
        self.avatar_path = None;
        self.profile_avatar = None;
        self.profile_updated_at = cloud_sync::now_secs();
        self.save_user_data();
        self.push_toast("Foto profil dikembalikan ke default".to_string());
    }
    fn extract_ambient_color(img: &image::RgbaImage) -> Color32 {
        let mut buckets = [(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32); 13];
        for px in img.pixels() {
            let r = px[0] as f32 / 255.0;
            let g = px[1] as f32 / 255.0;
            let b = px[2] as f32 / 255.0;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let delta = max_c - min_c;
            let sat = if max_c > 0.001 { delta / max_c } else { 0.0 };
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            if luma < 0.05 || luma > 0.95 {
                continue;
            }
            let (bucket, w) = if sat < 0.15 || delta < 0.04 {
                (12, 0.18)
            } else {
                let hue = if (max_c - r).abs() < 1e-5 {
                    ((g - b) / delta).rem_euclid(6.0)
                } else if (max_c - g).abs() < 1e-5 {
                    (b - r) / delta + 2.0
                } else {
                    (r - g) / delta + 4.0
                };
                (((hue * 2.0) as usize).min(11), 0.2 + sat * sat * 3.5)
            };
            buckets[bucket].0 += w;
            buckets[bucket].1 += r * w;
            buckets[bucket].2 += g * w;
            buckets[bucket].3 += b * w;
        }

        let best = buckets
            .iter()
            .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
            .copied()
            .unwrap_or((0.0, 0.0, 0.0, 0.0));
        if best.0 <= 0.001 {
            return Color32::from_rgb(36, 42, 52);
        }

        let mut r = best.1 / best.0;
        let mut g = best.2 / best.0;
        let mut b = best.3 / best.0;
        let avg = (r + g + b) / 3.0;
        r = (avg + (r - avg) * 1.25).clamp(0.0, 1.0);
        g = (avg + (g - avg) * 1.25).clamp(0.0, 1.0);
        b = (avg + (b - avg) * 1.25).clamp(0.0, 1.0);

        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        let target_luma = luma.clamp(0.14, 0.27);
        if luma > 0.001 {
            let scale = target_luma / luma;
            r = (r * scale).clamp(0.0, 0.78);
            g = (g * scale).clamp(0.0, 0.78);
            b = (b * scale).clamp(0.0, 0.78);
        }
        Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }

    fn load_active_cover(&mut self, ctx: &egui::Context, path: &Path) {
        self.active_cover = None;
        self.backdrop_tex = None;
        self.active_bg_color = Color32::from_rgb(36, 42, 52);
        if let Ok(tagged) = lofty::read_from_path(path) {
            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                let pic = tag
                    .pictures()
                    .iter()
                    .find(|p| p.pic_type() == PictureType::CoverFront)
                    .or_else(|| tag.pictures().first());
                if let Some(p) = pic {
                    if let Ok(img) = image::load_from_memory(p.data()) {
                        let thumb = img.thumbnail(460, 460).to_rgba8();
                        let size = [thumb.width() as usize, thumb.height() as usize];
                        let color_img = egui::ColorImage::from_rgba_unmultiplied(size, &thumb);
                        self.active_cover = Some(ctx.load_texture(
                            "hero_cover",
                            color_img,
                            egui::TextureOptions::LINEAR,
                        ));

                        let blur = img.thumbnail(16, 16).blur(1.2).to_rgba8();
                        self.active_bg_color = Self::extract_ambient_color(&blur);
                        let bsize = [blur.width() as usize, blur.height() as usize];
                        let bimg = egui::ColorImage::from_rgba_unmultiplied(bsize, &blur);
                        self.backdrop_tex = Some(ctx.load_texture(
                            "backdrop_blur",
                            bimg,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        }
    }

    fn get_or_load_thumb(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        budget: &mut usize,
    ) -> Option<egui::TextureHandle> {
        if let Some(cached) = self.thumb_cache.get(path) {
            return cached.clone();
        }
        if *budget == 0 {
            ctx.request_repaint();
            return None;
        }
        *budget -= 1;

        let mut loaded = None;
        if let Ok(tagged) = lofty::read_from_path(path) {
            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                let pic = tag
                    .pictures()
                    .iter()
                    .find(|p| p.pic_type() == PictureType::CoverFront)
                    .or_else(|| tag.pictures().first());
                if let Some(p) = pic {
                    if let Ok(img) = image::load_from_memory(p.data()) {
                        let thumb = img.thumbnail(280, 280).to_rgba8();
                        let size = [thumb.width() as usize, thumb.height() as usize];
                        let color_img = egui::ColorImage::from_rgba_unmultiplied(size, &thumb);
                        loaded = Some(ctx.load_texture(
                            format!("th_{}", path.display()),
                            color_img,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        }
        self.thumb_cache.insert(path.to_path_buf(), loaded.clone());
        loaded
    }

    fn scan_folder(&mut self, folder: &Path) {
        let mut found = Vec::new();
        self.collect_audio_files(folder, &mut found);
        found.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        self.status_msg = format!("{} lagu", found.len());
        self.tracks = found;
        self.thumb_cache.clear();
        self.refresh_missing_metadata();
        self.push_toast(format!("Import selesai: {} lagu dimuat", self.tracks.len()));
    }

    fn collect_audio_files(&self, dir: &Path, out: &mut Vec<Track>) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if path.file_name().and_then(|n| n.to_str()) != Some("target") {
                        self.collect_audio_files(&path, out);
                    }
                } else if path.is_file() {
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        if matches!(ext.to_lowercase().as_str(), "mp3" | "wav" | "flac" | "ogg") {
                            out.push(Self::read_track_metadata(&path));
                        }
                    }
                }
            }
        }
    }

    fn add_files(&mut self, paths: Vec<PathBuf>) {
        let mut added = 0;
        for path in paths {
            if !self.tracks.iter().any(|t| t.path == path) {
                self.hidden_tracks.remove(&path);
                self.tracks.push(Self::read_track_metadata(&path));
                added += 1;
            }
        }
        if added > 0 {
            self.refresh_missing_metadata();
            self.status_msg = format!("+{} lagu", added);
            self.push_toast(format!("Import selesai: {} lagu ditambahkan", added));
        }
    }

    fn play_from_queue(&mut self, ctx: &egui::Context, queue: Vec<usize>, idx: usize) {
        if !queue.is_empty() && queue.contains(&idx) {
            self.play_queue = queue;
        } else {
            self.play_queue = (0..self.tracks.len()).collect();
        }
        self.play_index(ctx, idx);
    }

    fn play_index(&mut self, ctx: &egui::Context, idx: usize) {
        self.flush_listen_event();
        self.track_listen_secs = 0.0;
        self.track_logged_current = false;
        if let Some(track) = self.tracks.get(idx).cloned() {
            match File::open(&track.path) {
                Ok(file) => match Decoder::try_from(file) {
                    Ok(decoder) => {
                        let dsp = PowerampDsp::new(decoder, Arc::clone(&self.shared));
                        self.player.clear();
                        self.player.append(dsp);
                        self.player.set_volume(self.volume);
                        self.player.play();
                        self.current_index = Some(idx);
                        self.is_playing = true;
                        self.is_seeking = false;
                        self.resume_pos_secs = 0.0;
                        self.load_active_cover(ctx, &track.path);
                        self.lyrics_cache_path = None;
                        self.status_msg = track.title;
                        self.save_user_data();
                    }
                    Err(e) => self.status_msg = format!("Gagal decode: {}", e),
                },
                Err(e) => self.status_msg = format!("Error: {}", e),
            }
        }
    }

    fn toggle_play_pause(&mut self, ctx: &egui::Context) {
        if self.player.empty() {
            let target = self.current_index.unwrap_or(0);
            let resume = self.resume_pos_secs;
            if target < self.tracks.len() {
                self.play_index(ctx, target);
                if resume > 0.5 {
                    let _ = self.player.try_seek(Duration::from_secs_f32(resume));
                }
            }
            return;
        }
        if self.is_playing {
            self.player.pause();
            self.is_playing = false;
        } else {
            self.player.play();
            self.is_playing = true;
        }
    }

    fn next_track(&mut self, ctx: &egui::Context) {
        if self.tracks.is_empty() {
            return;
        }
        if self.repeat == RepeatMode::One {
            if let Some(idx) = self.current_index {
                self.play_index(ctx, idx);
                return;
            }
        }
        let q: Vec<usize> = if self.play_queue.is_empty() {
            (0..self.tracks.len()).collect()
        } else {
            self.play_queue.iter().copied().filter(|&i| i < self.tracks.len()).collect()
        };
        if q.is_empty() {
            return;
        }
        let cur_q = self.current_index.and_then(|c| q.iter().position(|&i| i == c));

        if self.shuffle && q.len() > 1 {
            let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().subsec_nanos() as usize;
            let mut next_q = nanos % q.len();
            if Some(next_q) == cur_q {
                next_q = (next_q + 1) % q.len();
            }
            self.play_index(ctx, q[next_q]);
            return;
        }

        match cur_q {
            Some(pos) if pos + 1 < q.len() => self.play_index(ctx, q[pos + 1]),
            Some(_) if self.repeat == RepeatMode::All => self.play_index(ctx, q[0]),
            None => self.play_index(ctx, q[0]),
            _ => {
                self.flush_listen_event();
                self.track_listen_secs = 0.0;
                self.track_logged_current = false;
                self.player.clear();
                self.is_playing = false;
            }
        }
    }

    fn prev_track(&mut self, ctx: &egui::Context) {
        if self.tracks.is_empty() {
            return;
        }
        if self.player.get_pos().as_secs() > 3 {
            if let Some(idx) = self.current_index {
                self.play_index(ctx, idx);
                return;
            }
        }
        let q: Vec<usize> = if self.play_queue.is_empty() {
            (0..self.tracks.len()).collect()
        } else {
            self.play_queue.iter().copied().filter(|&i| i < self.tracks.len()).collect()
        };
        if q.is_empty() {
            return;
        }
        let cur_q = self.current_index.and_then(|c| q.iter().position(|&i| i == c));
        match cur_q {
            Some(0) => {
                if self.repeat == RepeatMode::All {
                    self.play_index(ctx, q[q.len() - 1]);
                } else {
                    self.play_index(ctx, q[0]);
                }
            }
            Some(pos) => self.play_index(ctx, q[pos - 1]),
            None => self.play_index(ctx, q[0]),
        }
    }

    fn toggle_favorite(&mut self, path: &Path) {
        if self.favorites.contains(path) {
            self.favorites.remove(path);
        } else {
            self.favorites.insert(path.to_path_buf());
        }
        self.save_user_data();
    }

    fn remove_track(&mut self, idx: usize) {
        if idx >= self.tracks.len() {
            return;
        }
        let removed_path = self.tracks[idx].path.clone();
        if self.current_index == Some(idx) {
            self.flush_listen_event();
            self.track_listen_secs = 0.0;
            self.track_logged_current = false;
            self.player.clear();
            self.is_playing = false;
            self.current_index = None;
            self.active_bg_color = Color32::from_rgb(36, 42, 52);
            self.lyrics_cache_path = None;
            self.lyrics_lines.clear();
            self.lyrics_is_synced = false;
            self.active_cover = None;
            self.backdrop_tex = None;
            self.resume_pos_secs = 0.0;
        } else if let Some(cur) = self.current_index {
            if cur > idx {
                self.current_index = Some(cur - 1);
            }
        }
        self.tracks.remove(idx);
        self.missing_map.remove(&removed_path);
        self.scrape_notes.remove(&removed_path);
        self.thumb_cache.remove(&removed_path);
        self.favorites.remove(&removed_path);
        for (_, list) in &mut self.playlists {
            list.retain(|p| p != &removed_path);
        }
        translator::clear_cache_for_track(&removed_path);
        self.trans_cache.retain(|(p, _), _| p != &removed_path);
        self.trans_in_flight.retain(|(p, _)| p != &removed_path);
        self.hidden_tracks.insert(removed_path);
        self.play_queue = (0..self.tracks.len()).collect();
        self.save_user_data();
    }

    fn remove_tracks_batch(&mut self, indices: &[usize], delete_files: bool) {
        let mut sorted: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| i < self.tracks.len())
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        sorted.reverse();
        for idx in sorted {
            let p = self.tracks[idx].path.clone();
            self.remove_track(idx);
            if delete_files {
                let _ = fs::remove_file(p);
            }
        }
    }


    fn update_track_metadata(
        &mut self,
        ctx: &egui::Context,
        idx: usize,
        title: String,
        artist: String,
        album: String,
        cover_path: Option<PathBuf>,
    ) {
        let Some(path) = self.tracks.get(idx).map(|t| t.path.clone()) else {
            return;
        };
        let was_active = self.current_index == Some(idx) && !self.player.empty();
        let was_playing = self.is_playing;
        let saved_pos = if was_active { self.player.get_pos() } else { Duration::ZERO };

        let new_cover: Option<(Vec<u8>, lofty::picture::MimeType)> = cover_path.and_then(|cp| {
            let raw = fs::read(&cp).ok()?;
            let img = image::load_from_memory(&raw).ok()?;
            if raw.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
                Some((raw, lofty::picture::MimeType::Png))
            } else if raw.starts_with(&[0xFF, 0xD8, 0xFF]) {
                Some((raw, lofty::picture::MimeType::Jpeg))
            } else {
                let mut out = Vec::new();
                let rgb = image::DynamicImage::ImageRgb8(img.to_rgb8());
                rgb.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg).ok()?;
                Some((out, lofty::picture::MimeType::Jpeg))
            }
        });

        if was_active {
            self.player.clear();
            self.is_playing = false;
        }

        let cover_updated = new_cover.is_some();
        if let Ok(mut tagged) = lofty::read_from_path(&path) {
            let ptype = tagged.primary_tag_type();
            if tagged.primary_tag_mut().is_none() {
                tagged.insert_tag(lofty::tag::Tag::new(ptype));
            }
            let has_primary = tagged.primary_tag().is_some();
            let tag_opt = if has_primary {
                tagged.primary_tag_mut()
            } else {
                tagged.first_tag_mut()
            };
            if let Some(tag) = tag_opt {
                tag.set_title(title.clone());
                tag.set_artist(artist.clone());
                tag.set_album(album.clone());
                if let Some((bytes, mime)) = new_cover {
                    let pic = lofty::picture::Picture::unchecked(bytes)
                        .pic_type(PictureType::CoverFront)
                        .mime_type(mime)
                        .build();
                    if tag.pictures().is_empty() {
                        tag.push_picture(pic);
                    } else {
                        tag.set_picture(0, pic);
                    }
                }
            }
            match tagged.save_to_path(&path, lofty::config::WriteOptions::default()) {
                Ok(_) => self.status_msg = format!("Metadata disimpan: {}", title),
                Err(e) => self.status_msg = format!("Gagal simpan tag: {}", e),
            }
        }

        if let Some(tr) = self.tracks.get_mut(idx) {
            if !title.trim().is_empty() {
                tr.title = title;
            }
            if !artist.trim().is_empty() {
                tr.artist = artist;
            }
            if !album.trim().is_empty() {
                tr.album = album;
            }
        }

        if cover_updated {
            self.thumb_cache.remove(&path);
            if self.current_index == Some(idx) {
                self.load_active_cover(ctx, &path);
            }
        }
        self.refresh_missing_metadata();

        if was_active {
            self.play_index(ctx, idx);
            if saved_pos.as_secs_f32() > 0.2 {
                let _ = self.player.try_seek(saved_pos);
            }
            if !was_playing {
                self.player.pause();
                self.is_playing = false;
            }
        }
    }

    fn reset_track_metadata(&mut self, ctx: &egui::Context, idx: usize) {
        let Some(path) = self.tracks.get(idx).map(|t| t.path.clone()) else {
            return;
        };
        let was_active = self.current_index == Some(idx) && !self.player.empty();
        let was_playing = self.is_playing;
        let saved_pos = if was_active { self.player.get_pos() } else { Duration::ZERO };

        if was_active {
            self.player.clear();
            self.is_playing = false;
        }

        use lofty::tag::TagExt;
        if let Ok(mut tagged) = lofty::read_from_path(&path) {
            if let Some(tag) = tagged.primary_tag_mut() {
                tag.clear();
            }
            if let Some(tag) = tagged.first_tag_mut() {
                tag.clear();
            }
            let _ = tagged.save_to_path(&path, lofty::config::WriteOptions::default());
        }
        translator::clear_cache_for_track(&path);
        self.trans_cache.retain(|(p, _), _| p != &path);
        self.trans_in_flight.retain(|(p, _)| p != &path);

        let fallback_title = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
        if let Some(tr) = self.tracks.get_mut(idx) {
            tr.title = fallback_title;
            tr.artist = "Artis Tidak Diketahui".to_string();
            tr.album = "Single".to_string();
        }
        self.thumb_cache.remove(&path);
        self.scrape_notes.remove(&path);
        if self.current_index == Some(idx) {
            self.active_cover = None;
            self.backdrop_tex = None;
        }
        if self.lyrics_cache_path.as_deref() == Some(path.as_path()) {
            self.lyrics_cache_path = None;
            self.lyrics_lines.clear();
            self.lyrics_is_synced = false;
        }
        if self.current_index == Some(idx) {
            self.active_bg_color = Color32::from_rgb(36, 42, 52);
        }
        self.refresh_missing_metadata();
        self.status_msg = "Metadata & cover berhasil direset".to_string();

        if was_active {
            self.play_index(ctx, idx);
            if saved_pos.as_secs_f32() > 0.2 {
                let _ = self.player.try_seek(saved_pos);
            }
            if !was_playing {
                self.player.pause();
                self.is_playing = false;
            }
        }
    }

    fn push_toast(&mut self, msg: String) {
        self.toasts.push((msg, std::time::Instant::now()));
        if self.toasts.len() > 5 {
            let excess = self.toasts.len() - 5;
            self.toasts.drain(0..excess);
        }
    }

    fn refresh_missing_metadata(&mut self) {
        self.missing_map.clear();
        let mut seen_art = HashSet::new();
        let mut active_artists = Vec::new();
        let mut miss_art = Vec::new();
        for t in &self.tracks {
            let info = scraper::check_missing_metadata(&t.path, &t.title, &t.artist, &t.album);
            if info.any() {
                self.missing_map.insert(t.path.clone(), info);
            }
            let a = t.artist.trim();
            if !a.is_empty() && a != "Artis Tidak Diketahui" && seen_art.insert(a.to_lowercase()) {
                active_artists.push(a.to_string());
                if !scraper::artist_info_path(a).exists() {
                    miss_art.push(a.to_string());
                }
            }
        }
        miss_art.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
        scraper::cleanup_unused_artists(&active_artists);
        let art_dir = scraper::artists_cache_dir();
        self.thumb_cache.retain(|p, _| !p.starts_with(&art_dir) || p.exists());
        self.missing_artists = miss_art;
    }

    fn queue_scrape_artist(&mut self, artist: String) {
        let clean = artist.trim().to_string();
        if clean.is_empty() || clean == "Artis Tidak Diketahui" {
            return;
        }
        if self.artist_in_flight.iter().any(|a| a.eq_ignore_ascii_case(&clean)) {
            return;
        }
        self.scrape_cancel.store(false, Ordering::Relaxed);
        self.artist_in_flight.push(clean.clone());
        let _ = self.artist_job_tx.send(clean);
    }

    fn queue_scrape_track(&mut self, idx: usize) {
        let Some(t) = self.tracks.get(idx) else {
            return;
        };
        let Some(missing) = self.missing_map.get(&t.path).cloned() else {
            return;
        };
        if self.scrape_in_flight.contains(&t.path) {
            return;
        }
        self.scrape_cancel.store(false, Ordering::Relaxed);
        self.just_finished_rows.remove(&t.path);
        self.scrape_in_flight.push(t.path.clone());
        self.scrape_progress.insert(t.path.clone(), 0);
        self.scrape_notes.insert(t.path.clone(), "Menunggu...".to_string());
        self.scrape_batch_total += 1;
        let _ = self.scrape_job_tx.send(ScrapeJob {
            path: t.path.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            dur_secs: t.duration.as_secs(),
            missing,
        });
    }

    fn queue_scrape_all(&mut self) {
        self.scrape_cancel.store(false, Ordering::Relaxed);
        for idx in 0..self.tracks.len() {
            let has_missing = self
                .tracks
                .get(idx)
                .map(|t| self.missing_map.contains_key(&t.path))
                .unwrap_or(false);
            if has_missing {
                self.queue_scrape_track(idx);
            }
        }
        let arts = self.missing_artists.clone();
        for art in arts {
            self.queue_scrape_artist(art);
        }
    }

    fn flush_listen_event(&mut self) {
        if self.track_logged_current { return; }
        if let Some(tr) = self.current_index.and_then(|i| self.tracks.get(i)) {
            let dur = tr.duration.as_secs_f32();
            let min_req = if dur > 1.0 && dur < 60.0 {
                (dur * 0.5).max(15.0)
            } else {
                30.0
            };
            if self.track_listen_secs < min_req { return; }
            cloud_sync::log_play_event(
                &self.device_id,
                &tr.title,
                &tr.artist,
                &tr.album,
                tr.duration.as_secs(),
                self.track_listen_secs.round() as u64,
            );
            self.track_logged_current = true;
            self.pending_events_cnt = cloud_sync::count_pending_events();
            if self.auto_sync_enabled { self.trigger_drive_sync(false); }
        }
    }

    pub(crate) fn effective_google_creds(&self) -> (String, String) {
        let cid = self.google_client_id.trim();
        let csec = self.google_client_secret.trim();
        if !cid.is_empty() && !csec.is_empty() {
            (cid.to_string(), csec.to_string())
        } else {
            let (dcid, dcsec) = cloud_sync::default_google_creds();
            (dcid.to_string(), dcsec.to_string())
        }
    }

    fn trigger_google_login(&mut self) {
        if self.cloud_busy { return; }
        let (cid, csec) = self.effective_google_creds();
        if cid.is_empty() || csec.is_empty() {
            self.push_toast("Isi Client ID & Client Secret Google terlebih dahulu".to_string());
            return;
        }
        self.cloud_busy = true;
        self.cloud_status = "Menunggu login di browser...".to_string();
        let tx = self.cloud_tx.clone();
        thread::spawn(move || {
            match cloud_sync::login_with_google(&cid, &csec) {
                Ok(res) => { let _ = tx.send(CloudReply::LoginOk(res)); }
                Err(e) => { let _ = tx.send(CloudReply::LoginErr(e)); }
            }
        });
    }

    fn trigger_drive_sync(&mut self, force_pull_on_login: bool) {
        let (cid, csec) = self.effective_google_creds();
        if self.cloud_busy || self.google_refresh_token.trim().is_empty() || cid.is_empty() || csec.is_empty() {
            return;
        }
        self.cloud_busy = true;
        self.last_auto_sync = Some(std::time::Instant::now());
        self.cloud_status = "Menyinkronkan ke Google Drive...".to_string();
        let rtok = self.google_refresh_token.clone();
        let email = self.account_email.clone();
        let dev = self.device_id.clone();
        let uname = self.username.clone();
        let ubio = self.user_bio.clone();
        let uts = self.profile_updated_at;
        let av = self.avatar_path.clone();
        let tx = self.cloud_tx.clone();
        thread::spawn(move || {
            let res = cloud_sync::sync_with_drive(&cid, &csec, &rtok, &email, &dev, &uname, &ubio, uts, av.as_deref(), force_pull_on_login);
            let _ = tx.send(CloudReply::SyncDone(res));
        });
    }

        fn logout_google_account(&mut self) {
        self.account_email.clear();
        self.google_refresh_token.clear();
        self.username = "Pengguna".to_string();
        self.user_bio = "Menikmati musik setiap hari".to_string();
        if let Some(dir) = Self::data_file_path().parent() { let _ = fs::remove_file(dir.join("avatar.png")); }
        self.avatar_path = None;
        self.profile_avatar = None;
        self.profile_updated_at = 0;
        self.cloud_status = "Belum terhubung".to_string();
        self.save_user_data();
        self.push_toast("Keluar dari akun Google — profil kembali lokal".to_string());
    }

    fn poll_cloud_results(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.cloud_rx.try_recv() {
            match msg {
                CloudReply::LoginOk(lr) => {
                    self.cloud_busy = false;
                    let switched = !self.account_email.is_empty() && self.account_email != lr.email;
                    self.account_email = lr.email;
                    self.google_refresh_token = lr.refresh_token;
                    if switched { self.profile_updated_at = 0; }
                    self.save_user_data();
                    self.push_toast(format!("Login berhasil: {}", self.account_email));
                    self.trigger_drive_sync(true);
                }
                CloudReply::LoginErr(e) => {
                    self.cloud_busy = false;
                    self.cloud_status = format!("Login gagal: {}", e);
                    self.push_toast(e);
                }
                CloudReply::SyncDone(res) => {
                    self.cloud_busy = false;
                    self.pending_events_cnt = cloud_sync::count_pending_events();
                    if res.ok {
                        let pulled = res.pulled_profile.is_some();
                        if let Some((r_user, r_bio, r_ts, r_av)) = res.pulled_profile {
                            self.username = r_user;
                            self.user_bio = r_bio;
                            self.profile_updated_at = r_ts;
                            if let Some(bytes) = r_av.filter(|b| !b.is_empty()) {
                                if let Some(dir) = Self::data_file_path().parent() {
                                    let _ = fs::create_dir_all(dir);
                                    let dest = dir.join("avatar.png");
                                    if fs::write(&dest, bytes).is_ok() {
                                        self.avatar_path = Some(dest.clone());
                                        self.load_profile_avatar(ctx, &dest);
                                    }
                                }
                            } else {
                                if let Some(dir) = Self::data_file_path().parent() { let _ = fs::remove_file(dir.join("avatar.png")); }
                                self.avatar_path = None;
                                self.profile_avatar = None;
                            }
                            self.save_user_data();
                        }
                        self.cloud_status = format!("Tersinkron: {}", self.account_email);
                        if pulled {
                            self.push_toast("Profil diperbarui dari Google Drive".to_string());
                        }
                    } else {
                        self.cloud_status = format!("Tunda (offline): {}", res.message);
                    }
                }
            }
            ctx.request_repaint();
        }
        if self.cloud_busy { ctx.request_repaint_after(Duration::from_millis(80)); }
    }

    fn poll_translation_results(&mut self, ctx: &egui::Context) {
        let mut got_new = false;
        while let Ok(res) = self.trans_res_rx.try_recv() {
            self.trans_in_flight.remove(&(res.path.clone(), res.lang.clone()));
            self.trans_cache.insert((res.path, res.lang), res.lines); if let Some(note) = res.ai_note { self.push_toast(note); }
            got_new = true;
        }
        if got_new {
            ctx.request_repaint();
        } else if !self.trans_in_flight.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn ensure_translation(&mut self, path: &Path, raw_lang: &str) { 
        let lang = translator::normalize_lang_code(raw_lang);
        if lang.is_empty() || self.lyrics_lines.is_empty() {
            return;
        }
        let key = (path.to_path_buf(), lang.clone());
        if let Some(cached) = self.trans_cache.get(&key) {
            if cached.len() == self.lyrics_lines.len() {
                return;
            }
        }
        if self.trans_in_flight.contains(&key) {
            return;
        }
        let has_ai = !self.ai_api_key.trim().is_empty();
        if let Some(disk_cached) =
            translator::load_cached_translation_with_key(path, &lang, self.lyrics_lines.len(), has_ai)
        {
            self.trans_cache.insert(key, disk_cached);
            return;
        }

        self.trans_in_flight.insert(key);
        let raw_lines: Vec<String> = self.lyrics_lines.iter().map(|l| l.text.clone()).collect();
        let (title, artist) = self.tracks.iter().find(|t| t.path == path).map(|t| (t.title.clone(), t.artist.clone())).unwrap_or_default(); let _ = self.trans_job_tx.send(TransJob { title, artist,
            path: path.to_path_buf(),
            lines: raw_lines,
            lang,
            api_key: self.ai_api_key.clone(),
        });
    }
    fn poll_scrape_results(&mut self, ctx: &egui::Context) {
        while let Ok((p, pct, note)) = self.scrape_prog_rx.try_recv() {
            if self.scrape_in_flight.contains(&p) {
                self.scrape_progress.insert(p.clone(), pct);
                self.scrape_notes.insert(p, note);
            }
        }

        while let Ok(meta) = self.scrape_res_rx.try_recv() {
            let was_active = self.scrape_in_flight.contains(&meta.path);
            self.scrape_in_flight.retain(|p| p != &meta.path);
            self.scrape_progress.remove(&meta.path);
            if !was_active {
                continue;
            }
            if self.scrape_batch_total > 0 {
                self.scrape_batch_done += 1;
            }
            if self.scrape_in_flight.is_empty() {
                self.scrape_batch_total = 0;
                self.scrape_batch_done = 0;
            }

            self.scrape_notes.insert(meta.path.clone(), meta.source_note.clone());

            let found_any = meta.title.is_some()
                || meta.artist.is_some()
                || meta.album.is_some()
                || meta.cover_bytes.is_some()
                || meta.lyrics.is_some();

            let song_name = self
                .tracks
                .iter()
                .find(|t| t.path == meta.path)
                .map(|t| t.title.clone())
                .unwrap_or_else(|| meta.path.file_stem().unwrap_or_default().to_string_lossy().to_string());

            let path_done = meta.path.clone();
            self.apply_fetched_metadata(ctx, meta);
            if !self.missing_map.contains_key(&path_done) {
                self.just_finished_rows.insert(path_done, 0.0);
            }

            if !found_any {
                self.push_toast(format!("Metadata tidak ditemukan: {}", song_name));
            } else {
                self.push_toast(format!("Metadata dilengkapi: {}", song_name));
            }
        }

        while let Ok((art_name, info_opt)) = self.artist_res_rx.try_recv() {
            let was_active = self.artist_in_flight.iter().any(|a| a.eq_ignore_ascii_case(&art_name));
            self.artist_in_flight.retain(|a| !a.eq_ignore_ascii_case(&art_name));
            if !was_active {
                continue;
            }
            self.thumb_cache.remove(&scraper::artist_avatar_path(&art_name));
            self.refresh_missing_metadata();
            if let Some(info) = info_opt {
                if info.has_avatar || !info.genre.is_empty() || !info.bio.is_empty() {
                    self.push_toast(format!("Info & PP artis diunduh: {}", art_name));
                } else {
                    self.push_toast(format!("Info artis tidak ditemukan: {}", art_name));
                }
            }
        }
    }

    fn apply_fetched_metadata(&mut self, ctx: &egui::Context, meta: scraper::FetchedMetadata) {
        if let Some(idx) = self.tracks.iter().position(|t| t.path == meta.path) {
            let was_active = self.current_index == Some(idx) && !self.player.empty();
            let was_playing = self.is_playing;
            let saved_pos = if was_active { self.player.get_pos() } else { Duration::ZERO };

            if was_active {
                self.player.clear();
                self.is_playing = false;
            }

            if meta.lyrics.is_some() {
                translator::clear_cache_for_track(&meta.path);
                self.trans_cache.retain(|(p, _), _| p != &meta.path);
                self.trans_in_flight.retain(|(p, _)| p != &meta.path);
            }

            scraper::save_fetched_to_file(&meta);

            if let Some(tr) = self.tracks.get_mut(idx) {
                if let Some(t) = &meta.title {
                    tr.title = t.clone();
                }
                if let Some(a) = &meta.artist {
                    tr.artist = a.clone();
                }
                if let Some(al) = &meta.album {
                    tr.album = al.clone();
                }
            }
            self.thumb_cache.remove(&meta.path);
            if self.lyrics_cache_path.as_deref() == Some(meta.path.as_path()) {
                self.lyrics_cache_path = None;
            }
            if self.current_index == Some(idx) {
                self.load_active_cover(ctx, &meta.path);
            }

            if was_active {
                self.play_index(ctx, idx);
                if saved_pos.as_secs_f32() > 0.2 {
                    let _ = self.player.try_seek(saved_pos);
                }
                if !was_playing {
                    self.player.pause();
                    self.is_playing = false;
                }
            }
            self.refresh_missing_metadata();
        }
    }


fn paint_hero_banner(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        hero_top: f32,
        left_x: f32,
        right_x: f32,
        alpha: f32,
        interactive: bool,
        show_info: bool,
        current_track: Option<&Track>,
    ) {
        let mut hero_rect = Rect::from_min_max(
            Pos2::new(left_x, hero_top),
            Pos2::new(right_x, hero_top + 190.0),
        );

        let mouse_pos = ctx.input(|i| i.pointer.hover_pos());
        let is_hovering_hero = interactive && mouse_pos.map(|m| hero_rect.contains(m)).unwrap_or(false);
        let target_parallax = if let Some(m) = mouse_pos {
            if is_hovering_hero {
                let nx = ((m.x - hero_rect.center().x) / hero_rect.width()).clamp(-0.5, 0.5);
                let ny = ((m.y - hero_rect.center().y) / hero_rect.height()).clamp(-0.5, 0.5);
                Vec2::new(nx * 0.04, ny * 0.04)
            } else {
                Vec2::ZERO
            }
        } else {
            Vec2::ZERO
        };
        if interactive {
            self.parallax = self.parallax + (target_parallax - self.parallax) * 0.14;
            if is_hovering_hero {
                hero_rect = hero_rect.translate(Vec2::new(0.0, -2.0));
                ctx.request_repaint();
            }
        }

        let shadow_alpha = alpha * alpha;
        if shadow_alpha > 0.04 {
            let mut shadow_p = ui.painter().clone();
            shadow_p.set_opacity(shadow_alpha);
            paint_3d_shadow(&shadow_p, hero_rect, 4, if is_hovering_hero { 20.0 } else { 16.0 });
        }

        let mut hero_clip = ui.painter_at(hero_rect);
        hero_clip.set_opacity(alpha);
        hero_clip.rect_filled(hero_rect, CornerRadius::same(4), Color32::from_rgb(48, 52, 56));
        if let Some(tex) = &self.active_cover {
            let uv = calc_cover_uv(tex.size_vec2(), hero_rect.size(), if interactive { self.parallax } else { Vec2::ZERO });
            hero_clip.image(tex.id(), hero_rect, uv, Color32::WHITE);
        }

        paint_gradient_rect(
            &hero_clip,
            hero_rect,
            Color32::from_rgba_unmultiplied(32, 36, 40, 205),
            Color32::from_rgba_unmultiplied(32, 36, 40, 95),
            Color32::from_rgba_unmultiplied(24, 28, 32, 175),
            Color32::from_rgba_unmultiplied(24, 28, 32, 230),
        );

        hero_clip.line_segment(
            [hero_rect.left_top() + Vec2::new(1.0, 1.0), hero_rect.right_top() + Vec2::new(-1.0, 1.0)],
            Stroke::new(1.0, Color32::from_white_alpha(85)),
        );

        if show_info {
            let track_num = self.current_index.map(|i| format!("{:02}", i + 1)).unwrap_or_else(|| "01".to_string());
            hero_clip.text(
                Pos2::new(hero_rect.right() - 28.0, hero_rect.bottom() - 10.0),
                egui::Align2::RIGHT_BOTTOM,
                track_num,
                egui::FontId::proportional(64.0),
                Color32::from_white_alpha(28),
            );

            let hero_track = current_track.or_else(|| self.tracks.first());
            let title_txt = hero_track.map(|t| t.title.as_str()).unwrap_or("Pemutar Musik");
            let artist_txt = hero_track
                .map(|t| format!("Musik oleh {}  •  {}", t.artist, t.album))
                .unwrap_or_else(|| "Klik tombol + di kiri untuk memuat musik".to_string());
            let meta_txt = hero_track
                .map(|t| format!("{}   |   Durasi {}", t.format_info, format_duration(t.duration)))
                .unwrap_or_else(|| "Mendukung MP3, FLAC, WAV, OGG".to_string());

            hero_clip.text(
                hero_rect.left_top() + Vec2::new(32.0, 34.0),
                egui::Align2::LEFT_TOP,
                title_txt,
                egui::FontId::proportional(32.0),
                Color32::WHITE,
            );
            hero_clip.text(
                hero_rect.left_top() + Vec2::new(32.0, 82.0),
                egui::Align2::LEFT_TOP,
                artist_txt,
                egui::FontId::proportional(13.5),
                Color32::from_white_alpha(225),
            );
            hero_clip.text(
                hero_rect.left_top() + Vec2::new(32.0, 110.0),
                egui::Align2::LEFT_TOP,
                meta_txt,
                egui::FontId::proportional(11.5),
                Color32::from_white_alpha(180),
            );
        }

        if interactive {
            let hdrag = ui.interact(hero_rect, ui.scope_id().with("hero_drag"), egui::Sense::drag());
            if hdrag.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }
    }


fn current_nav_state(&self) -> NavState {
        NavState {
            page: self.page,
            show_lyrics: self.show_lyrics,
            lyrics_fullscreen: self.lyrics_fullscreen,
            pl_detail: self.pl_detail_open,
            pl_idx: self.selected_playlist,
            pl_creating: self.pl_creating,
            pl_picking: self.pl_picking,
        }
    }

    fn apply_nav_state(&mut self, st: NavState) {
        self.page = st.page;
        self.show_lyrics = st.show_lyrics;
        self.lyrics_fullscreen = st.lyrics_fullscreen && st.show_lyrics;
        self.pl_detail_open = st.pl_detail;
        self.selected_playlist = st.pl_idx.min(self.playlists.len().saturating_sub(1));
        self.pl_creating = st.pl_creating;
        self.pl_picking = st.pl_picking;
        self.show_add_menu = false;
    }

    fn nav_back(&mut self) {
        if self.nav_cursor > 0 {
            self.nav_cursor -= 1;
            let target = self.nav_history[self.nav_cursor];
            self.apply_nav_state(target);
        }
    }

    fn nav_forward(&mut self) {
        if self.nav_cursor + 1 < self.nav_history.len() {
            self.nav_cursor += 1;
            let target = self.nav_history[self.nav_cursor];
            self.apply_nav_state(target);
        }
    }

    fn record_nav_history(&mut self) {
        let now_st = self.current_nav_state();
        if self.nav_history.get(self.nav_cursor) != Some(&now_st) {
            self.nav_history.truncate(self.nav_cursor + 1);
            self.nav_history.push(now_st);
            if self.nav_history.len() > 50 {
                let drop_cnt = self.nav_history.len() - 50;
                self.nav_history.drain(0..drop_cnt);
            }
            self.nav_cursor = self.nav_history.len().saturating_sub(1);
        }
    }
}




impl eframe::App for SpatialPlayerApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_listen_event();
        self.save_user_data();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        self.poll_scrape_results(&ctx);
        self.poll_translation_results(&ctx);
        self.poll_cloud_results(&ctx);
        let shot_toast = self.wrapped_shot_msg.lock().ok().and_then(|mut g| g.take());
        if let Some(msg) = shot_toast {
            self.push_toast(msg);
        }
        if self.is_playing && !self.player.empty() {
            self.track_listen_secs += ctx.input(|i| i.stable_dt).min(0.25);
        }
                if self.auto_sync_enabled && !self.cloud_busy && !self.google_refresh_token.is_empty() {
            if self.last_auto_sync.map(|t| t.elapsed().as_secs() >= 60).unwrap_or(true) {
                self.last_auto_sync = Some(std::time::Instant::now());
                self.trigger_drive_sync(false);
            }
        }
        set_dark_theme(self.dark_mode);
        let theme_id = ui.scope_id().with("applied_dark_mode");
        if ctx.data_mut(|d| d.get_temp::<bool>(theme_id)) != Some(self.dark_mode) {
            let mut visuals = if self.dark_mode {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            visuals.selection.bg_fill = btn_primary_bg();
            visuals.selection.stroke.color = btn_primary_fg();
            visuals.widgets.active.bg_fill = btn_primary_bg();
            visuals.widgets.noninteractive.bg_fill = bg_bar();
            ctx.set_visuals(visuals);
            ctx.data_mut(|d| d.insert_temp(theme_id, self.dark_mode));
        }
        if !self.scrape_in_flight.is_empty() || !self.artist_in_flight.is_empty() || !self.just_finished_rows.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        
        if self.lyrics_fullscreen && !self.show_lyrics {
            self.lyrics_fullscreen = false;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        if self.account_modal_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.account_modal_open = false;
        }
        if self.wrapped_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.wrapped_open = false;
        }
        // Tombol media bawaan keyboard/laptop
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::MediaPlayPause)) {
            self.toggle_play_pause(&ctx);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::MediaTrackNext)) {
            self.next_track(&ctx);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::MediaTrackPrevious)) {
            self.prev_track(&ctx);
        }

        // Tombol samping kiri mouse (Extra1 = Belakang / Prev, Extra2 = Depan / Next)
        if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Extra1)) {
            let was_fs = self.lyrics_fullscreen;
            self.nav_back();
            if self.lyrics_fullscreen != was_fs {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.lyrics_fullscreen));
            }
        }
        if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Extra2)) {
            let was_fs = self.lyrics_fullscreen;
            self.nav_forward();
            if self.lyrics_fullscreen != was_fs {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.lyrics_fullscreen));
            }
        } 


        // Shortcut keyboard saat tidak sedang mengetik
        if !ctx.egui_wants_keyboard_input() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                self.toggle_play_pause(&ctx);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)) {
                let total = self
                    .current_index
                    .and_then(|i| self.tracks.get(i))
                    .map(|t| t.duration.as_secs_f32())
                    .unwrap_or(0.0);
                if total > 0.0 {
                    if self.player.empty() {
                        self.resume_pos_secs = (self.resume_pos_secs + 5.0).min(total);
                    } else {
                        let target = (self.player.get_pos().as_secs_f32() + 5.0).min(total);
                        let _ = self.player.try_seek(Duration::from_secs_f32(target));
                    }
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)) {
                if self.player.empty() {
                    self.resume_pos_secs = (self.resume_pos_secs - 5.0).max(0.0);
                } else {
                    let target = (self.player.get_pos().as_secs_f32() - 5.0).max(0.0);
                    let _ = self.player.try_seek(Duration::from_secs_f32(target));
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
                self.volume = (self.volume + 0.05).min(1.5);
                self.player.set_volume(self.volume);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
                self.volume = (self.volume - 0.05).max(0.0);
                self.player.set_volume(self.volume);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::M)) {
                let prev_id = ui.scope_id().with("kb_prev_vol");
                if self.volume > 0.01 {
                    let v = self.volume;
                    ctx.data_mut(|d| d.insert_temp(prev_id, v));
                    self.volume = 0.0;
                } else {
                    self.volume = ctx.data_mut(|d| *d.get_temp_mut_or(prev_id, 0.85_f32));
                }
                self.player.set_volume(self.volume);
            }
        }

        // Terima Drag & Drop file lagu atau folder langsung ke jendela aplikasi
        let dropped_paths: Vec<PathBuf> = ctx.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect()
        });
        if !dropped_paths.is_empty() {
            let mut new_files = Vec::new();
            for path in dropped_paths {
                if path.is_dir() {
                    let mut folder_tracks = Vec::new();
                    self.collect_audio_files(&path, &mut folder_tracks);
                    for tr in folder_tracks {
                        new_files.push(tr.path);
                    }
                } else if path.is_file() {
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        if matches!(ext.to_lowercase().as_str(), "mp3" | "wav" | "flac" | "ogg") {
                            new_files.push(path);
                        }
                    }
                }
            }
            if !new_files.is_empty() {
                let first_new = new_files[0].clone();
                self.add_files(new_files);
                self.play_queue = (0..self.tracks.len()).collect();
                if self.current_index.is_none() {
                    if let Some(idx) = self.tracks.iter().position(|t| t.path == first_new) {
                        self.play_index(&ctx, idx);
                    }
                }
            }
        }

        if self.is_playing && self.player.empty() && !self.tracks.is_empty() {
            self.next_track(&ctx);
        }
        if self.is_playing {
            ctx.request_repaint_after(Duration::from_millis(60));
        }

        let current_track = self.current_index.and_then(|i| self.tracks.get(i)).cloned();
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        ctx.input(|i| {
            if !self.lyrics_fullscreen {
                let vp = i.viewport();
                let is_min = vp.minimized.unwrap_or(false);
                self.win_maximized = is_max;
                if !is_max && !is_min {
                    if let Some(ir) = vp.inner_rect {
                        if ir.width() >= 760.0 && ir.height() >= 520.0 {
                            self.win_size = [ir.width(), ir.height()];
                        }
                    }
                    if let Some(or) = vp.outer_rect.or(vp.inner_rect) {
                        if or.left() > -10000.0 && or.top() > -10000.0 {
                            self.win_pos = Some([or.left(), or.top()]);
                        }
                    }
                }
            }

        });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                let full = ui.max_rect();
                let bp = ui.painter_at(full);
                if self.lyrics_fullscreen && self.show_lyrics {
                    let base = self.active_bg_color;
                    let top_l = lerp_color(base, Color32::WHITE, 0.06);
                    let bot_r = lerp_color(base, Color32::from_rgb(10, 12, 16), 0.50);
                    let bot_l = lerp_color(base, Color32::from_rgb(12, 14, 20), 0.36);
                    bp.rect_filled(full, CornerRadius::ZERO, base);
                    if let Some(btex) = &self.backdrop_tex {
                        let uv = calc_cover_uv(btex.size_vec2(), full.size(), Vec2::ZERO);
                        bp.image(btex.id(), full, uv, Color32::from_white_alpha(65));
                    }
                    paint_gradient_rect(
                        &bp,
                        full,
                        Color32::from_rgba_unmultiplied(top_l.r(), top_l.g(), top_l.b(), 205),
                        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 215),
                        Color32::from_rgba_unmultiplied(bot_r.r(), bot_r.g(), bot_r.b(), 238),
                        Color32::from_rgba_unmultiplied(bot_l.r(), bot_l.g(), bot_l.b(), 228),
                    );
                    let fs_rect = full.shrink2(Vec2::new(44.0, 34.0));
                    ui.scope_builder(UiBuilder::new().max_rect(fs_rect), |ui| {
                        ui.set_clip_rect(full);
                        self.render_lyrics_page(ui);
                    });
                    return;
                }
                if let Some(btex) = &self.backdrop_tex { // <-- YANG DIGANTI MULAI DARI SINI
                    let uv = calc_cover_uv(btex.size_vec2(), full.size(), Vec2::ZERO);
                    bp.image(btex.id(), full, uv, Color32::WHITE);
                    if is_dark() {
                        paint_gradient_rect(
                            &bp,
                            full,
                            Color32::from_rgba_unmultiplied(22, 24, 28, 175),
                            Color32::from_rgba_unmultiplied(16, 17, 21, 190),
                            Color32::from_rgba_unmultiplied(12, 13, 17, 205),
                            Color32::from_rgba_unmultiplied(18, 20, 24, 185),
                        );
                    } else {
                        paint_gradient_rect(
                            &bp,
                            full,
                            Color32::from_rgba_unmultiplied(185, 188, 192, 130),
                            Color32::from_rgba_unmultiplied(150, 152, 156, 145),
                            Color32::from_rgba_unmultiplied(135, 138, 142, 160),
                            Color32::from_rgba_unmultiplied(175, 178, 182, 140),
                        );
                    }
                } else if is_dark() {
                    paint_gradient_rect(
                        &bp,
                        full,
                        Color32::from_rgb(22, 24, 29),
                        Color32::from_rgb(16, 17, 22),
                        Color32::from_rgb(13, 14, 18),
                        Color32::from_rgb(19, 21, 26),
                    );
                } else {
                    paint_gradient_rect(
                        &bp,
                        full,
                        Color32::from_rgb(192, 194, 196),
                        Color32::from_rgb(156, 160, 165),
                        Color32::from_rgb(138, 142, 148),
                        Color32::from_rgb(174, 176, 180),
                    );
                } 

                if !is_max {
                    if let Some(pos) = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos())) {
                        let edge = 8.0;
                        let left = (pos.x - full.left()).abs() <= edge;
                        let right = (full.right() - pos.x).abs() <= edge;
                        let top = (pos.y - full.top()).abs() <= edge;
                        let bottom = (full.bottom() - pos.y).abs() <= edge;

                        let dir = match (left, right, top, bottom) {
                            (true, false, true, false) => Some((ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe)),
                            (false, true, true, false) => Some((ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw)),
                            (true, false, false, true) => Some((ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw)),
                            (false, true, false, true) => Some((ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe)),
                            (true, false, false, false) => Some((ResizeDirection::West, egui::CursorIcon::ResizeHorizontal)),
                            (false, true, false, false) => Some((ResizeDirection::East, egui::CursorIcon::ResizeHorizontal)),
                            (false, false, true, false) => Some((ResizeDirection::North, egui::CursorIcon::ResizeVertical)),
                            (false, false, false, true) => Some((ResizeDirection::South, egui::CursorIcon::ResizeVertical)),
                            _ => None,
                        };

                        if let Some((resize_dir, cursor)) = dir {
                            ctx.set_cursor_icon(cursor);
                            if ctx.input(|i| i.pointer.primary_pressed()) {
                                ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
                            }
                        }
                    }
                }

                let pad_x = if is_max { 0.0 } else { 30.0 };
                let top_inset = if is_max { 74.0 } else { 86.0 };
                let bot_inset = if is_max { 0.0 } else { 26.0 };

                let app_rect = Rect::from_min_max(
                    Pos2::new(full.left() + pad_x, full.top() + top_inset),
                    Pos2::new(full.right() - pad_x, full.bottom() - bot_inset),
                );

                let top_drag_rect = Rect::from_min_max(
                    full.left_top() + Vec2::new(8.0, 8.0),
                    Pos2::new(full.right() - 115.0, app_rect.top()),
                );
                let drag_resp = ui.interact(
                    top_drag_rect,
                    ui.scope_id().with("win_drag"),
                    egui::Sense::click_and_drag(),
                );
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                }

                let hero_top_base = if is_max { full.top() + 34.0 } else { full.top() + 26.0 };
                let hero_front_anim = ctx.animate_bool_with_time(
                    ui.scope_id().with("hero_front_anim"),
                    self.page == Page::Home && !self.show_lyrics,
                    0.24,
                );
                if hero_front_anim < 0.99 {
                    self.paint_hero_banner(
                        ui,
                        &ctx,
                        hero_top_base,
                        app_rect.left() + 62.0 + 26.0,
                        app_rect.right() - 26.0,
                        1.0,
                        false,
                        false,
                        current_track.as_ref(),
                    );
                }

                if !is_max {
                    paint_3d_shadow(&bp, app_rect, 6, 18.0);
                }
                bp.rect_filled(app_rect, CornerRadius::same(if is_max { 0 } else { 4 }), bg_shell()); 
                bp.rect_stroke(
                    app_rect,
                    CornerRadius::same(if is_max { 0 } else { 4 }),
                    Stroke::new(1.0, if is_dark() { Color32::from_white_alpha(26) } else { Color32::from_white_alpha(150) }),
                    egui::StrokeKind::Inside,
                ); 

                let rail_rect = Rect::from_min_max(
                    app_rect.left_top(),
                    Pos2::new(app_rect.left() + 62.0, app_rect.bottom()),
                );
                let bar_h = self.bar_height.clamp(56.0, 104.0);
                let bar_rect = Rect::from_min_max(
                    Pos2::new(rail_rect.right(), app_rect.bottom() - bar_h),
                    app_rect.right_bottom(),
                );
                let bar_edge_rect = Rect::from_min_max(
                    Pos2::new(bar_rect.left(), bar_rect.top() - 3.0),
                    Pos2::new(bar_rect.right(), bar_rect.top() + 3.0),
                );
                let bar_edge_resp = ui.interact(
                    bar_edge_rect,
                    ui.scope_id().with("bar_resize_edge"),
                    egui::Sense::drag(),
                );
                if bar_edge_resp.hovered() || bar_edge_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
                if bar_edge_resp.dragged() {
                    if let Some(ppos) = ctx.input(|i| i.pointer.interact_pos()) {
                        self.bar_height = (app_rect.bottom() - ppos.y).clamp(56.0, 104.0);
                    }
                }

                bp.rect_filled(rail_rect, CornerRadius::ZERO, bg_rail()); 
                bp.line_segment([rail_rect.right_top(), rail_rect.right_bottom()], Stroke::new(1.0, border_line()));
                bp.rect_filled(bar_rect, CornerRadius::ZERO, bg_bar());
                bp.line_segment([bar_rect.left_top(), bar_rect.right_top()], Stroke::new(1.0, border_line()));
                bp.line_segment(
                    [bar_rect.left_top() + Vec2::new(0.0, 1.0), bar_rect.right_top() + Vec2::new(0.0, 1.0)],
                    Stroke::new(1.0, if is_dark() { Color32::from_white_alpha(16) } else { Color32::from_white_alpha(180) }),
                );

                let mut plus_btn_rect = Rect::NOTHING;
                ui.scope_builder(UiBuilder::new().max_rect(rail_rect), |ui| {
                    ui.set_clip_rect(rail_rect);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    let active_idx = match self.page {
                        Page::Home => 0usize,
                        Page::Playlist => 1,
                        Page::CustomPlaylists => 2,
                        Page::Equalizer => 3,
                        Page::Favorites => 4,
                    };
                    let target_y = rail_rect.top() + 74.0 + active_idx as f32 * 48.0 + 19.0;
                    let dt = ctx.input(|i| i.stable_dt).min(0.05);
                    let pill_id = ui.scope_id().with("rail_pill_y_smooth");
                    let mut pill_y = ctx.data_mut(|d| *d.get_temp_mut_or(pill_id, target_y));
                    let diff = target_y - pill_y;
                    if diff.abs() > 0.25 {
                        pill_y += diff * (1.0 - (-dt * 8.5).exp());
                        ctx.request_repaint();
                    } else {
                        pill_y = target_y;
                    }
                    ctx.data_mut(|d| d.insert_temp(pill_id, pill_y));
                    let bar_alpha = if self.show_lyrics { 90 } else { 255 };
                    let bar_col = Color32::from_rgba_unmultiplied(ACCENT_WARM.r(), ACCENT_WARM.g(), ACCENT_WARM.b(), bar_alpha);
                    let pill_rect = Rect::from_center_size(
                        Pos2::new(rail_rect.left() + 3.0, pill_y),
                        Vec2::new(3.5, 20.0),
                    );
                    ui.painter().rect_filled(pill_rect, CornerRadius::same(2), bar_col);
                    ui.add_space(18.0);
                    ui.vertical_centered(|ui| {
                        let (logo_r, logo_resp) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::click_and_drag()); 
                        let av_was_open_id = ui.scope_id().with("av_was_open");
                        if logo_resp.is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed()) {
                            let was = self.account_modal_open;
                            ctx.data_mut(|d| d.insert_temp(av_was_open_id, was));
                        }
                        if let Some(tex) = &self.profile_avatar {
                            let uv = calc_cover_uv(tex.size_vec2(), Vec2::splat(34.0), Vec2::ZERO);
                            ui.put(
                                logo_r,
                                egui::Image::new((tex.id(), Vec2::splat(34.0)))
                                    .uv(uv)
                                    .corner_radius(CornerRadius::same(17)),
                            );
                        } else {
                             ui.painter().circle_filled(
                                logo_r.center(),
                                16.0,
                                if self.account_modal_open { ACCENT_WARM } else { btn_primary_bg() },
                            );
                            let ch = self
                                .username
                                .chars()
                                .next()
                                .unwrap_or('U')
                                .to_uppercase()
                                .to_string();
                            ui.painter().text(
                                logo_r.center(),
                                egui::Align2::CENTER_CENTER,
                                ch,
                                egui::FontId::proportional(14.0),
                                if self.account_modal_open { Color32::WHITE } else { btn_primary_fg() },
                            );
                        }
                        if self.account_modal_open || logo_resp.hovered() {
                            ui.painter().circle_stroke(
                                logo_r.center(),
                                16.5,
                                Stroke::new(1.5, if self.account_modal_open { ACCENT_WARM } else { text_ink() }),
                            );
                        }
                        if logo_resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if logo_resp.drag_started() {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                        if logo_resp.on_hover_text("Akun & Pengaturan").clicked() {
                            let was = ctx.data_mut(|d| d.get_temp::<bool>(av_was_open_id)).unwrap_or(false);
                            if !was {
                                self.account_modal_open = !self.account_modal_open;
                                self.show_add_menu = false;
                            }
                        } 
                        ui.add_space(24.0);

                        let rail_items: [(u8, &str); 6] = [
                            (0, "Beranda"),
                            (1, "Semua Lagu"),
                            (2, "Playlist"),
                            (3, "Equalizer (Poweramp DSP)"),
                            (4, "Favorit"),
                            (5, "Tambah Musik / Buka Folder"),
                        ];

                        for (id, tooltip) in rail_items {
                            let active = match id {
                                0 => self.page == Page::Home,
                                1 => self.page == Page::Playlist,
                                2 => self.page == Page::CustomPlaylists,
                                3 => self.page == Page::Equalizer,
                                4 => self.page == Page::Favorites,
                                _ => self.show_add_menu,
                            };
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::click());
                            if id == 5 {
                                plus_btn_rect = r;
                            }
                            let p = ui.painter();
                            if id == 5 && active {
                                p.rect_filled(r, CornerRadius::same(6), bg_hover());
                            } else if active && !self.show_lyrics {
                                p.rect_filled(
                                    r,
                                    CornerRadius::same(8),
                                    Color32::from_rgba_unmultiplied(ACCENT_WARM.r(), ACCENT_WARM.g(), ACCENT_WARM.b(), 32),
                                );
                                p.rect_stroke(
                                    r,
                                    CornerRadius::same(8),
                                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(ACCENT_WARM.r(), ACCENT_WARM.g(), ACCENT_WARM.b(), 72)),
                                    egui::StrokeKind::Inside,
                                );
                            } else if active && self.show_lyrics {
                                p.rect_filled(r, CornerRadius::same(8), bg_hover());
                            } else if !active && resp.hovered() {
                                p.rect_filled(r, CornerRadius::same(8), bg_hover());
                            }
                            let col = if active && id != 5 && !self.show_lyrics {
                                ACCENT_WARM
                            } else if active {
                                text_ink()
                            } else {
                                text_muted()
                            };
                            match id {
                                0 => draw_icon_home(p, r.center(), col),
                                1 => draw_icon_list(p, r.center(), col),
                                2 => draw_icon_playlist(p, r.center(), col),
                                3 => draw_icon_eq(p, r.center(), col),
                                4 => draw_icon_heart(p, r.center(), col, active),
                                _ => draw_icon_plus(p, r.center(), col),
                            }
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.on_hover_text(tooltip).clicked() {
                                match id {
                                    0 => { self.page = Page::Home; self.show_add_menu = false; self.show_lyrics = false; }
                                    1 => { self.page = Page::Playlist; self.show_add_menu = false; self.show_lyrics = false; }
                                    2 => { self.page = Page::CustomPlaylists; self.show_add_menu = false; self.show_lyrics = false; }
                                    3 => { self.page = Page::Equalizer; self.show_add_menu = false; self.show_lyrics = false; }
                                    4 => { self.page = Page::Favorites; self.show_add_menu = false; self.show_lyrics = false; }
                                    _ => self.show_add_menu = !self.show_add_menu,
                                }
                            }
                            ui.add_space(10.0);
                        }
                    });
                });

               let mut bar_fav_toggle: Option<PathBuf> = None;
                let bar_inner = bar_rect.shrink2(Vec2::new(22.0, (bar_h * 0.11).clamp(6.0, 12.0)));
                ui.scope_builder(UiBuilder::new().max_rect(bar_inner), |ui| {
                    ui.set_clip_rect(bar_rect);
                    let total_secs = current_track.as_ref().map(|t| t.duration.as_secs_f32()).unwrap_or(0.0);
                    let current_secs = if self.is_seeking {
                        self.seek_preview
                    } else if !self.player.empty() {
                        self.player.get_pos().as_secs_f32().min(total_secs.max(0.0))
                    } else if current_track.is_some() {
                        self.resume_pos_secs.min(total_secs.max(0.0))
                    } else {
                        0.0
                    };

                    let side_w = (bar_inner.width() * 0.23).clamp(185.0, 238.0);
                    let left_w = side_w;
                    let right_w = side_w;
                    let center_w = (bar_inner.width() - left_w - right_w - 20.0).max(200.0);

                    let r_left = Rect::from_min_size(bar_inner.left_top(), Vec2::new(left_w, bar_inner.height()));
                    let r_right = Rect::from_min_max(
                        Pos2::new(bar_inner.right() - right_w, bar_inner.top()),
                        bar_inner.right_bottom(),
                    );
                    let r_center = Rect::from_min_max(
                        Pos2::new(r_left.right() + 10.0, bar_inner.top()),
                        Pos2::new(r_right.left() - 10.0, bar_inner.bottom()),
                    );

                    let compact_t = ((bar_h - 56.0) / 24.0).clamp(0.0, 1.0);
                    let cov_side = (bar_h - 24.0).clamp(32.0, 60.0);

                    // KIRI
                    ui.scope_builder(UiBuilder::new().max_rect(r_left), |ui| {
                        ui.horizontal_centered(|ui| {
                            let cov_sz = Vec2::splat(cov_side);
                            let (cr, cov_resp) = ui.allocate_exact_size(cov_sz, egui::Sense::click());
                            if let Some(tex) = &self.active_cover {
                                paint_3d_shadow(ui.painter(), cr, 6, 3.0);
                                let uv = calc_cover_uv(tex.size_vec2(), cov_sz, Vec2::ZERO);
                                ui.put(cr, egui::Image::new((tex.id(), cov_sz)).uv(uv).corner_radius(CornerRadius::same(6)));
                            } else {
                                let t_title = current_track.as_ref().map(|t| t.title.as_str()).unwrap_or("M");
                                ui.scope_builder(UiBuilder::new().max_rect(cr), |ui| {
                                    draw_thumb_3d(ui, None, t_title, cov_sz, 6);
                                });
                            }
                            if cov_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if cov_resp.on_hover_text("Lihat Lirik / Now Playing").clicked() {
                                self.show_lyrics = !self.show_lyrics;
                            }
                            ui.add_space(10.0);

                            let text_w = (left_w - cov_side - 46.0).max(76.0);
                            let txt_h = cov_side.max(32.0);
                            ui.allocate_ui_with_layout(Vec2::new(text_w, txt_h), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                ui.add_space(if bar_h < 64.0 { 0.0 } else { 2.0 });
                                if let Some(t) = &current_track {
                                    ui.add(egui::Label::new(RichText::new(&t.title).size(12.5).strong().color(text_ink())).truncate());
                                    ui.add(egui::Label::new(RichText::new(&t.artist).size(10.5).color(text_muted())).truncate());
                                } else {
                                    ui.label(RichText::new("Belum ada lagu").size(12.0).color(text_muted()));
                                    ui.label(RichText::new(&self.status_msg).size(10.5).color(text_muted()));
                                }
                            });

                            if let Some(t) = &current_track {
                                let is_fav = self.favorites.contains(&t.path);
                                let (hr, hresp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                                if hresp.hovered() {
                                    ui.painter().circle_filled(hr.center(), 11.0, if is_dark() { Color32::from_white_alpha(16) } else { Color32::from_black_alpha(10) });
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                draw_icon_heart(ui.painter(), hr.center(), if is_fav { ACCENT_WARM } else { text_muted() }, is_fav);
                                if hresp.on_hover_text("Simpan Favorit").clicked() {
                                    bar_fav_toggle = Some(t.path.clone());
                                }
                            }
                        });
                    });
                    // TENGAH (Tepat di tengah antara kiri dan kanan!)
                    ui.scope_builder(UiBuilder::new().max_rect(r_center), |ui| {
                        let btn_h = 26.0 + 6.0 * compact_t;
                        let play_sz = 28.0 + 8.0 * compact_t;
                        let play_r = 13.5 + 3.5 * compact_t;
                        let seek_h = 13.0 + 3.0 * compact_t;
                        let gap_y = 1.0 + 1.5 * compact_t;
                        let total_h = play_sz + gap_y + seek_h;
                        let start_y = (r_center.center().y - total_h * 0.5).max(r_center.top());

                        let gap_x = 6.0;
                        let side_btn_w = 26.0;
                        let step_btn_w = 28.0;
                        let ctrl_w = side_btn_w * 2.0 + step_btn_w * 2.0 + play_sz + gap_x * 4.0;
                        let ctrl_rect = Rect::from_min_size(
                            Pos2::new(r_center.center().x - ctrl_w * 0.5, start_y),
                            Vec2::new(ctrl_w, play_sz),
                        );
                        let hover_bg = if is_dark() { Color32::from_white_alpha(16) } else { Color32::from_black_alpha(12) };

                        ui.scope_builder(UiBuilder::new().max_rect(ctrl_rect), |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = gap_x;

                                let (sr, sresp) = ui.allocate_exact_size(Vec2::new(side_btn_w, btn_h), egui::Sense::click());
                                let sp = ui.painter();
                                if sresp.hovered() {
                                    sp.circle_filled(sr.center(), 12.5, hover_bg);
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let sc = if self.shuffle { ACCENT_WARM } else { text_muted() };
                                let c = sr.center() - Vec2::new(0.0, 1.0);
                                sp.line_segment([c + Vec2::new(-5.0, -3.2), c + Vec2::new(5.0, 3.2)], Stroke::new(1.35, sc));
                                sp.line_segment([c + Vec2::new(-5.0, 3.2), c + Vec2::new(5.0, -3.2)], Stroke::new(1.35, sc));
                                sp.line_segment([c + Vec2::new(2.8, -3.2), c + Vec2::new(5.0, -3.2)], Stroke::new(1.35, sc));
                                sp.line_segment([c + Vec2::new(5.0, -3.2), c + Vec2::new(5.0, -1.0)], Stroke::new(1.35, sc));
                                sp.line_segment([c + Vec2::new(2.8, 3.2), c + Vec2::new(5.0, 3.2)], Stroke::new(1.35, sc));
                                sp.line_segment([c + Vec2::new(5.0, 3.2), c + Vec2::new(5.0, 1.0)], Stroke::new(1.35, sc));
                                if self.shuffle {
                                    sp.circle_filled(Pos2::new(sr.center().x, sr.center().y + 8.5), 1.5, ACCENT_WARM);
                                }
                                if sresp.on_hover_text("Putar Acak").clicked() {
                                    self.shuffle = !self.shuffle;
                                }

                                let (pr, presp) = ui.allocate_exact_size(Vec2::new(step_btn_w, btn_h), egui::Sense::click());
                                let pp = ui.painter();
                                if presp.hovered() {
                                    pp.circle_filled(pr.center(), 13.0, hover_bg);
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let pc = pr.center();
                                pp.rect_filled(Rect::from_center_size(pc + Vec2::new(-4.5, 0.0), Vec2::new(1.7, 9.5)), 0.5, text_ink());
                                pp.add(Shape::convex_polygon(
                                    vec![pc + Vec2::new(-2.8, 0.0), pc + Vec2::new(4.8, -4.6), pc + Vec2::new(4.8, 4.6)],
                                    text_ink(),
                                    Stroke::NONE,
                                ));
                                if presp.on_hover_text("Sebelumnya").clicked() {
                                    self.prev_track(&ctx);
                                }

                                let (br, bresp) = ui.allocate_exact_size(Vec2::splat(play_sz), egui::Sense::click());
                                let bp2 = ui.painter();
                                bp2.circle_filled(br.center() + Vec2::new(0.0, 1.5), play_r, Color32::from_black_alpha(30));
                                bp2.circle_filled(br.center(), play_r, if bresp.hovered() { ACCENT_WARM } else { btn_primary_bg() });
                                let bc = br.center();
                                let icon_s = play_sz / 36.0;
                                let icon_fg = if bresp.hovered() { Color32::WHITE } else { btn_primary_fg() };
                                if self.is_playing {
                                    bp2.rect_filled(Rect::from_center_size(bc + Vec2::new(-3.0 * icon_s, 0.0), Vec2::new(2.8 * icon_s, 10.5 * icon_s)), 1.0, icon_fg);
                                    bp2.rect_filled(Rect::from_center_size(bc + Vec2::new(3.0 * icon_s, 0.0), Vec2::new(2.8 * icon_s, 10.5 * icon_s)), 1.0, icon_fg);
                                } else {
                                    bp2.add(Shape::convex_polygon(
                                        vec![bc + Vec2::new(-3.2 * icon_s, -6.0 * icon_s), bc + Vec2::new(-3.2 * icon_s, 6.0 * icon_s), bc + Vec2::new(6.5 * icon_s, 0.0)],
                                        icon_fg,
                                        Stroke::NONE,
                                    ));
                                }
                                if bresp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if bresp.clicked() {
                                    self.toggle_play_pause(&ctx);
                                }

                                let (nr, nresp) = ui.allocate_exact_size(Vec2::new(step_btn_w, btn_h), egui::Sense::click());
                                let np = ui.painter();
                                if nresp.hovered() {
                                    np.circle_filled(nr.center(), 13.0, hover_bg);
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let nc = nr.center();
                                np.add(Shape::convex_polygon(
                                    vec![nc + Vec2::new(-4.8, -4.6), nc + Vec2::new(-4.8, 4.6), nc + Vec2::new(2.8, 0.0)],
                                    text_ink(),
                                    Stroke::NONE,
                                ));
                                np.rect_filled(Rect::from_center_size(nc + Vec2::new(4.5, 0.0), Vec2::new(1.7, 9.5)), 0.5, text_ink());
                                if nresp.on_hover_text("Berikutnya").clicked() {
                                    self.next_track(&ctx);
                                }

                                let (rr, rresp) = ui.allocate_exact_size(Vec2::new(side_btn_w, btn_h), egui::Sense::click());
                                let rp2 = ui.painter();
                                if rresp.hovered() {
                                    rp2.circle_filled(rr.center(), 12.5, hover_bg);
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let rc = rr.center() - Vec2::new(0.0, 1.0);
                                let rcol = if self.repeat == RepeatMode::Off { text_muted() } else { ACCENT_WARM };
                                rp2.rect_stroke(Rect::from_center_size(rc, Vec2::new(14.0, 10.5)), CornerRadius::same(4), Stroke::new(1.35, rcol), egui::StrokeKind::Inside);
                                rp2.line_segment([rc + Vec2::new(3.8, -5.2), rc + Vec2::new(6.2, -5.2)], Stroke::new(1.35, rcol));
                                rp2.line_segment([rc + Vec2::new(4.2, -6.8), rc + Vec2::new(6.5, -5.2)], Stroke::new(1.25, rcol));
                                rp2.line_segment([rc + Vec2::new(4.2, -3.6), rc + Vec2::new(6.5, -5.2)], Stroke::new(1.25, rcol));
                                if self.repeat == RepeatMode::One {
                                    rp2.line_segment([rc + Vec2::new(0.2, -2.5), rc + Vec2::new(0.2, 2.5)], Stroke::new(1.35, ACCENT_WARM));
                                    rp2.line_segment([rc + Vec2::new(-1.2, -1.1), rc + Vec2::new(0.2, -2.5)], Stroke::new(1.25, ACCENT_WARM));
                                    rp2.line_segment([rc + Vec2::new(-1.1, 2.5), rc + Vec2::new(1.5, 2.5)], Stroke::new(1.2, ACCENT_WARM));
                                }
                                if self.repeat != RepeatMode::Off {
                                    rp2.circle_filled(Pos2::new(rr.center().x, rr.center().y + 8.5), 1.5, ACCENT_WARM);
                                }
                                if rresp.on_hover_text("Ulangi").clicked() {
                                    self.repeat = match self.repeat {
                                        RepeatMode::Off => RepeatMode::All,
                                        RepeatMode::All => RepeatMode::One,
                                        RepeatMode::One => RepeatMode::Off,
                                    };
                                }
                            });
                        });

                        let seek_box_w = (center_w * 0.72).clamp(172.0, 360.0);
                        let time_w = 34.0;
                        let seek_gap = 6.0;
                        let track_w = (seek_box_w - time_w * 2.0 - seek_gap * 2.0).max(86.0);
                        let seek_rect = Rect::from_min_size(
                            Pos2::new(r_center.center().x - seek_box_w * 0.5, start_y + play_sz + gap_y),
                            Vec2::new(seek_box_w, seek_h),
                        );

                        ui.scope_builder(UiBuilder::new().max_rect(seek_rect), |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = seek_gap;
                                ui.allocate_ui_with_layout(Vec2::new(time_w, seek_h), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(format_duration(Duration::from_secs_f32(current_secs))).size(10.0).color(text_muted()));
                                });

                                let (s_rect, s_resp) = ui.allocate_exact_size(Vec2::new(track_w, seek_h), egui::Sense::click_and_drag());
                                let active_seek = s_resp.hovered() || s_resp.dragged();
                                let mut frac = if total_secs > 0.0 { (current_secs / total_secs).clamp(0.0, 1.0) } else { 0.0 };

                                if total_secs > 0.0 {
                                    if let Some(ppos) = s_resp.interact_pointer_pos() {
                                        let f = ((ppos.x - s_rect.left()) / s_rect.width()).clamp(0.0, 1.0);
                                        if s_resp.dragged() {
                                            self.is_seeking = true;
                                            self.seek_preview = f * total_secs;
                                            frac = f;
                                        } else if s_resp.drag_stopped() {
                                            if self.player.empty() {
                                                self.resume_pos_secs = f * total_secs;
                                            } else {
                                                let _ = self.player.try_seek(Duration::from_secs_f32(f * total_secs));
                                            }
                                            self.is_seeking = false;
                                            frac = f;
                                        } else if s_resp.clicked() {
                                            if self.player.empty() {
                                                self.resume_pos_secs = f * total_secs;
                                            } else {
                                                let _ = self.player.try_seek(Duration::from_secs_f32(f * total_secs));
                                            }
                                            frac = f;
                                        }
                                    }
                                }

                                let sp = ui.painter();
                                let tr = Rect::from_center_size(s_rect.center(), Vec2::new(track_w, 3.0));
                                sp.rect_filled(tr, CornerRadius::same(2), track_bg());
                                let fill_w = tr.width() * frac;
                                if fill_w > 0.5 {
                                    sp.rect_filled(Rect::from_min_size(tr.left_top(), Vec2::new(fill_w, tr.height())), CornerRadius::same(2), if active_seek { ACCENT_WARM } else { text_ink() });
                                }
                                let kx = tr.left() + fill_w;
                                let knob_r = if active_seek { 5.5 } else { 3.5 };
                                sp.circle_filled(Pos2::new(kx, tr.center().y), knob_r + 1.0, Color32::from_black_alpha(25));
                                sp.circle_filled(Pos2::new(kx, tr.center().y), knob_r, bg_card());
                                sp.circle_stroke(Pos2::new(kx, tr.center().y), knob_r, Stroke::new(1.4, if active_seek { ACCENT_WARM } else { text_ink() }));
                                if active_seek {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }

                                ui.allocate_ui_with_layout(Vec2::new(time_w, seek_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(format_duration(Duration::from_secs_f32(total_secs))).size(10.0).color(text_muted()));
                                });
                            });
                        });
                    });

                    // KANAN
                    ui.scope_builder(UiBuilder::new().max_rect(r_right), |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(format!("{:.0}%", self.volume * 100.0)).size(10.0).color(text_muted()));
                            ui.add_space(6.0);

                            let vol_w = (right_w - 114.0).clamp(60.0, 106.0);
                            let (vr, vresp) = ui.allocate_exact_size(Vec2::new(vol_w, 18.0), egui::Sense::click_and_drag());
                            let active_v = vresp.hovered() || vresp.dragged();
                            if (vresp.dragged() || vresp.clicked()) && vresp.interact_pointer_pos().is_some() {
                                let px = vresp.interact_pointer_pos().unwrap().x;
                                let vf = ((px - vr.left()) / vr.width()).clamp(0.0, 1.0);
                                self.volume = vf * 1.5;
                                self.player.set_volume(self.volume);
                            }
                            let vp = ui.painter();
                            let vtr = Rect::from_center_size(vr.center(), Vec2::new(vol_w, 3.0));
                            vp.rect_filled(vtr, CornerRadius::same(2), track_bg());
                            let v_frac = (self.volume / 1.5).clamp(0.0, 1.0);
                            let vfw = vtr.width() * v_frac;
                            if vfw > 0.5 {
                                vp.rect_filled(Rect::from_min_size(vtr.left_top(), Vec2::new(vfw, vtr.height())), CornerRadius::same(2), if active_v { ACCENT_WARM } else { text_ink() });
                            }
                            let vkx = vtr.left() + vfw;
                            let vkr = if active_v { 5.2 } else { 3.8 };
                            vp.circle_filled(Pos2::new(vkx, vtr.center().y), vkr, bg_card());
                            vp.circle_stroke(Pos2::new(vkx, vtr.center().y), vkr, Stroke::new(1.4, if active_v { ACCENT_WARM } else { text_ink() }));
                            if active_v {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }

                            ui.add_space(6.0);

                            let hover_bg = if is_dark() { Color32::from_white_alpha(16) } else { Color32::from_black_alpha(10) };
                            let (skr, skresp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                            if skresp.hovered() {
                                ui.painter().circle_filled(skr.center(), 11.0, hover_bg);
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let sc = skr.center();
                            let spk_col = if self.volume < 0.01 { text_muted() } else { text_ink() };
                            ui.painter().add(Shape::convex_polygon(
                                vec![sc + Vec2::new(-5.5, -2.5), sc + Vec2::new(-2.5, -2.5), sc + Vec2::new(1.5, -5.5), sc + Vec2::new(1.5, 5.5), sc + Vec2::new(-2.5, 2.5), sc + Vec2::new(-5.5, 2.5)],
                                spk_col,
                                Stroke::NONE,
                            ));
                            if self.volume < 0.01 {
                                ui.painter().line_segment([sc + Vec2::new(3.5, -3.0), sc + Vec2::new(7.5, 3.0)], Stroke::new(1.4, ACCENT_WARM));
                                ui.painter().line_segment([sc + Vec2::new(7.5, -3.0), sc + Vec2::new(3.5, 3.0)], Stroke::new(1.4, ACCENT_WARM));
                            } else {
                                ui.painter().line_segment([sc + Vec2::new(3.8, -2.5), sc + Vec2::new(5.0, 0.0)], Stroke::new(1.3, spk_col));
                                ui.painter().line_segment([sc + Vec2::new(5.0, 0.0), sc + Vec2::new(3.8, 2.5)], Stroke::new(1.3, spk_col));
                            }
                            if skresp.on_hover_text("Mute / Unmute").clicked() {
                                let prev_id = ui.scope_id().with("prev_vol");
                                if self.volume > 0.01 {
                                    let v = self.volume;
                                    ctx.data_mut(|d| d.insert_temp(prev_id, v));
                                    self.volume = 0.0;
                                } else {
                                    self.volume = ctx.data_mut(|d| *d.get_temp_mut_or(prev_id, 0.85_f32));
                                }
                                self.player.set_volume(self.volume);
                            }

                            ui.add_space(4.0);
                            let (lr, lresp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                            if lresp.hovered() {
                                ui.painter().circle_filled(lr.center(), 11.0, hover_bg);
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            draw_icon_lyrics(
                                ui.painter(),
                                lr.center(),
                                if self.show_lyrics { ACCENT_WARM } else { text_ink() },
                            );
                            if lresp.on_hover_text("Lirik & Now Playing").clicked() {
                                self.show_lyrics = !self.show_lyrics;
                            }
                        });
                    });
                });
                if let Some(p) = bar_fav_toggle { 
                    self.toggle_favorite(&p);
                }

                // 6. ANIMASI TAB UTAMA & HERO LAYER DEPAN (KHUSUS BERANDA)
                let tab_key: u8 = match self.page {
                    Page::Home => 0,
                    Page::Playlist => 1,
                    Page::CustomPlaylists => 2,
                    Page::Equalizer => 3,
                    Page::Favorites => 4,
                };
                let now = ctx.input(|i| i.time);
                let tab_state_id = ui.scope_id().with("tab_slide_v3");
                let (mut cur_tab, mut anim_start, mut slide_dir) = ctx.data_mut(|d| {
                    *d.get_temp_mut_or(tab_state_id, (tab_key, now - 1.0, 1.0_f32))
                });
                if tab_key != cur_tab {
                    slide_dir = if tab_key > cur_tab { 1.0 } else { -1.0 };
                    cur_tab = tab_key;
                    anim_start = now;
                }
                ctx.data_mut(|d| d.insert_temp(tab_state_id, (cur_tab, anim_start, slide_dir)));

                let tab_t = (((now - anim_start) / 0.24) as f32).clamp(0.0, 1.0);
                if tab_t < 1.0 {
                    ctx.request_repaint();
                }
                let tab_eased = 1.0 - (1.0 - tab_t).powi(3);
                let alpha_t = (tab_t / 0.78).clamp(0.0, 1.0);
                let tab_alpha = 0.5 - 0.5 * (alpha_t * std::f32::consts::PI).cos();
                let slide_y = (1.0 - tab_eased) * 20.0 * slide_dir;

                let is_home_page = self.page == Page::Home;
                let non_home_bg_anim = ctx.animate_bool_with_time(
                    ui.scope_id().with("non_home_bg_anim"),
                    !is_home_page,
                    0.24,
                );
                let lyrics_anim = ctx.animate_bool_with_time(
                    ui.scope_id().with("lyrics_slide_anim"),
                    self.show_lyrics,
                    0.26,
                );
                let lyr_ease = 1.0 - (1.0 - lyrics_anim).powi(3);

                if hero_front_anim > 0.01 {
                    self.paint_hero_banner(
                        ui,
                        &ctx,
                        hero_top_base,
                        rail_rect.right() + 26.0,
                        app_rect.right() - 26.0,
                        hero_front_anim,
                        is_home_page && !self.show_lyrics && lyrics_anim < 0.05,
                        true,
                        current_track.as_ref(),
                    );
                }

                // 7. KONTEN UTAMA (Di Beranda mulai di bawah Hero; di tab lain FULL menimpa Hero!)
                let panel_zone = Rect::from_min_max(
                    Pos2::new(rail_rect.right() + 1.0, app_rect.top() + 1.0),
                    Pos2::new(app_rect.right() - 1.0, bar_rect.top() - 1.0),
                );
                let content_top = if is_home_page { hero_top_base + 190.0 + 18.0 } else { app_rect.top() + 20.0 };
                let content_rect = Rect::from_min_max(
                    Pos2::new(rail_rect.right() + 26.0, content_top),
                    Pos2::new(app_rect.right() - 26.0, bar_rect.top() - 8.0),
                );
                let clip_top = if is_home_page {
                    (hero_top_base + 190.0 + 4.0).max(app_rect.top() + 2.0)
                } else {
                    app_rect.top() + 2.0
                };
                let clip_zone = Rect::from_min_max(
                    Pos2::new(rail_rect.right() + 1.0, clip_top),
                    Pos2::new(app_rect.right() - 2.0, bar_rect.top() - 1.0),
                );
                let anim_content_rect = content_rect.translate(Vec2::new(0.0, slide_y));

                if lyrics_anim < 0.99 {
                    if non_home_bg_anim > 0.01 {
                        let mut cover_p = ui.painter_at(panel_zone);
                        cover_p.set_opacity(non_home_bg_anim * (1.0 - lyr_ease));
                        cover_p.rect_filled(panel_zone, CornerRadius::ZERO, bg_shell());
                    }

                    ui.scope_builder(UiBuilder::new().max_rect(anim_content_rect), |ui| {
                        ui.set_clip_rect(clip_zone);
                        ui.set_opacity(tab_alpha * (1.0 - lyr_ease));

                        match self.page {
                            Page::Home | Page::Playlist | Page::Favorites => {
                                self.render_library_page(ui, content_rect);
                            }

                            Page::CustomPlaylists => {
                                self.render_custom_playlists(ui, content_rect);
                            }

                            Page::Equalizer => {
                                self.render_equalizer(ui);
                            }
                        }
                    });
                }

                // 8. LAYAR LIRIK (Slide Kanan <-> Kiri menimpa apa pun di belakangnya)
                if self.show_lyrics || lyrics_anim > 0.01 {
                    let lyr_slide_x = (1.0 - lyr_ease) * (panel_zone.width() * 0.28);
                    let lyr_bg_rect = panel_zone.translate(Vec2::new(lyr_slide_x, 0.0));
                    let lyr_inner_rect = Rect::from_min_max(
                        Pos2::new(rail_rect.right() + 26.0, app_rect.top() + 20.0),
                        Pos2::new(app_rect.right() - 26.0, bar_rect.top() - 12.0),
                    )
                    .translate(Vec2::new(lyr_slide_x, 0.0));

                    let mut lyr_p = ui.painter_at(panel_zone);
                    lyr_p.set_opacity(lyr_ease);
                    let base = self.active_bg_color;
                    let top_l = lerp_color(base, Color32::WHITE, 0.06);
                    let bot_r = lerp_color(base, Color32::from_rgb(10, 12, 16), 0.50);
                    let bot_l = lerp_color(base, Color32::from_rgb(12, 14, 20), 0.36);
                    lyr_p.rect_filled(lyr_bg_rect, CornerRadius::ZERO, base);
                    if let Some(btex) = &self.backdrop_tex {
                        let uv = calc_cover_uv(btex.size_vec2(), lyr_bg_rect.size(), Vec2::ZERO);
                        lyr_p.image(btex.id(), lyr_bg_rect, uv, Color32::from_white_alpha(65));
                    }
                    paint_gradient_rect(
                        &lyr_p,
                        lyr_bg_rect,
                        Color32::from_rgba_unmultiplied(top_l.r(), top_l.g(), top_l.b(), 205),
                        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 215),
                        Color32::from_rgba_unmultiplied(bot_r.r(), bot_r.g(), bot_r.b(), 238),
                        Color32::from_rgba_unmultiplied(bot_l.r(), bot_l.g(), bot_l.b(), 228),
                    );

                    if lyr_ease < 0.99 {
                        let edge_sh = Rect::from_min_max(
                            Pos2::new(lyr_bg_rect.left() - 14.0, lyr_bg_rect.top()),
                            Pos2::new(lyr_bg_rect.left(), lyr_bg_rect.bottom()),
                        );
                        lyr_p.rect_filled(
                            edge_sh,
                            CornerRadius::ZERO,
                            Color32::from_black_alpha(((1.0 - lyr_ease) * lyr_ease * 46.0) as u8),
                        );
                    }

                    ui.scope_builder(UiBuilder::new().max_rect(lyr_inner_rect), |ui| {
                        ui.set_clip_rect(panel_zone);
                        ui.set_opacity(lyr_ease);
                        self.render_lyrics_page(ui);
                    });
                }
                self.render_account_modal(ui, panel_zone);
                self.render_wrapped_modal(ui, panel_zone);

                if self.show_add_menu {
                    let menu_rect = Rect::from_min_size(
                        Pos2::new(rail_rect.right() + 8.0, (plus_btn_rect.top() - 16.0).max(app_rect.top() + 10.0)),
                        Vec2::new(178.0, 74.0),
                    );
                    paint_3d_shadow(ui.painter(), menu_rect, 6, 8.0);
                    ui.painter().rect_filled(menu_rect, CornerRadius::same(6), bg_card());
                    ui.painter().rect_stroke(menu_rect, CornerRadius::same(6), Stroke::new(1.0, border_line()), egui::StrokeKind::Inside);

                    ui.scope_builder(UiBuilder::new().max_rect(menu_rect.shrink(6.0)), |ui| {
                        ui.vertical(|ui| {
                            if ui
                                .add_sized(
                                    [ui.available_width(), 28.0],
                                    egui::Button::new(RichText::new("Tambah File Lagu").size(12.0).color(text_ink())).fill(Color32::TRANSPARENT),
                                )
                                .clicked()
                            {
                                self.show_add_menu = false;

                                if let Some(files) = rfd::FileDialog::new()
                                    .add_filter("Audio", &["mp3", "wav", "flac", "ogg"])
                                    .pick_files()
                                {
                                    self.add_files(files);
                                }
                            }
                            if ui
                                .add_sized(
                                    [ui.available_width(), 28.0],
                                    egui::Button::new(RichText::new("Buka Folder Musik").size(12.0).color(text_ink())).fill(Color32::TRANSPARENT),
                                )
                                .clicked()
                            {
                                self.show_add_menu = false;
                                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                    self.scan_folder(&folder);
                                }
                            }
                        });
                    });

                    if ctx.input(|i| i.pointer.primary_pressed()) {
                        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                            if !menu_rect.contains(pos) && !plus_btn_rect.contains(pos) {
                                self.show_add_menu = false;
                            }
                        }
                    }
                }

                if !ctx.input(|i| i.raw.hovered_files.is_empty()) {
                    let drop_rect = app_rect.shrink(12.0);
                    let drop_bg = if is_dark() {
                        Color32::from_rgba_unmultiplied(28, 30, 36, 225)
                    } else {
                        Color32::from_rgba_unmultiplied(245, 244, 240, 215)
                    };
                    ui.painter().rect_filled(drop_rect, CornerRadius::same(10), drop_bg);
                    ui.painter().rect_stroke(drop_rect, CornerRadius::same(10), Stroke::new(2.0, ACCENT_WARM), egui::StrokeKind::Inside);
                    ui.painter().text(
                        drop_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Lepaskan file audio atau folder di sini",
                        egui::FontId::proportional(16.0),
                        text_ink(),
                    );
                }

                self.toasts.retain(|(_, started_at)| started_at.elapsed().as_secs_f32() < 3.4);
                if !self.toasts.is_empty() {
                    ctx.request_repaint();
                    let base_tp = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        ui.scope_id().with("toast_layer"),
                    ));
                    let total_toasts = self.toasts.len();
                    for (idx_t, (msg, started_at)) in self.toasts.iter().enumerate() {
                        let elapsed = started_at.elapsed().as_secs_f32();
                        let alpha_f = if elapsed < 0.25 {
                            elapsed / 0.25
                        } else if elapsed > 2.8 {
                            ((3.4 - elapsed) / 0.6).clamp(0.0, 1.0)
                        } else {
                            1.0
                        };
                        let slide = if elapsed < 0.25 { (1.0 - alpha_f) * 10.0 } else { 0.0 };
                        let from_bottom = (total_toasts - 1 - idx_t) as f32;
                        let is_err = msg.contains("tidak ditemukan") || msg.contains("Gagal");
                        let short_msg = if msg.chars().count() > 46 {
                            format!("{}...", msg.chars().take(43).collect::<String>())
                        } else {
                            msg.clone()
                        };
                        let galley = base_tp.layout_no_wrap(
                            short_msg,
                            egui::FontId::proportional(12.0),
                            Color32::WHITE,
                        );
                        let tw = (galley.size().x + 48.0).clamp(200.0, 420.0);
                        let toast_rect = Rect::from_min_size(
                            Pos2::new(
                                app_rect.right() - tw - 18.0,
                                bar_rect.top() - 48.0 - from_bottom * 42.0 + slide,
                            ),
                            Vec2::new(tw, 34.0),
                        );

                        let mut tp = base_tp.clone();
                        tp.set_opacity(alpha_f);
                        paint_3d_shadow(&tp, toast_rect, 8, 8.0);
                        tp.rect_filled(toast_rect, CornerRadius::same(8), if is_dark() { bg_subcard() } else { TEXT_INK });
                        if is_dark() {
                            tp.rect_stroke(toast_rect, CornerRadius::same(8), Stroke::new(1.0, border_line()), egui::StrokeKind::Inside);
                        }
                        let ck = Pos2::new(toast_rect.left() + 16.0, toast_rect.center().y);
                        if is_err {
                            tp.circle_filled(ck, 7.0, Color32::from_rgb(195, 58, 58));
                            tp.line_segment([ck + Vec2::new(0.0, -3.5), ck + Vec2::new(0.0, 0.8)], Stroke::new(1.6, Color32::WHITE));
                            tp.circle_filled(ck + Vec2::new(0.0, 3.0), 1.0, Color32::WHITE);
                        } else {
                            tp.circle_filled(ck, 7.0, ACCENT_WARM);
                            tp.line_segment([ck + Vec2::new(-2.8, 0.0), ck + Vec2::new(-0.6, 2.2)], Stroke::new(1.5, Color32::WHITE));
                            tp.line_segment([ck + Vec2::new(-0.6, 2.2), ck + Vec2::new(3.2, -2.4)], Stroke::new(1.5, Color32::WHITE));
                        }
                        let mut tp_txt = tp.with_clip_rect(toast_rect.shrink2(Vec2::new(10.0, 0.0)));
                        tp_txt.set_opacity(alpha_f);
                        tp_txt.galley(
                            Pos2::new(toast_rect.left() + 32.0, toast_rect.center().y - galley.size().y * 0.5),
                            galley,
                            Color32::WHITE,
                        );
                    }
                }

                let win_btn_area = Rect::from_min_max(
                    Pos2::new(full.right() - 104.0, full.top() + 8.0),
                    Pos2::new(full.right() - 12.0, full.top() + 34.0),
                );
                ui.scope_builder(UiBuilder::new().max_rect(win_btn_area), |ui| {
                    ui.horizontal(|ui| {
                        let (mr, mresp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                        ui.painter().circle_filled(mr.center(), 10.0, Color32::from_black_alpha(if mresp.hovered() { 115 } else { 65 }));
                        ui.painter().line_segment(
                            [mr.center() + Vec2::new(-4.5, 0.0), mr.center() + Vec2::new(4.5, 0.0)],
                            Stroke::new(1.3, Color32::WHITE),
                        );
                        if mresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if mresp.on_hover_text("Perkecil").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        let (xr, xresp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                        ui.painter().circle_filled(xr.center(), 10.0, Color32::from_black_alpha(if xresp.hovered() { 115 } else { 65 }));
                        ui.painter().rect_stroke(
                            Rect::from_center_size(xr.center(), Vec2::splat(8.0)),
                            CornerRadius::ZERO,
                            Stroke::new(1.2, Color32::WHITE),
                            egui::StrokeKind::Inside,
                        );
                        if xresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if xresp.on_hover_text("Perbesar / Kembalikan").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                        }

                        let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                        ui.painter().circle_filled(
                            cr.center(),
                            10.0,
                            if cresp.hovered() { Color32::from_rgb(210, 72, 72) } else { Color32::from_black_alpha(65) },
                        );
                        ui.painter().line_segment([cr.center() + Vec2::new(-3.8, -3.8), cr.center() + Vec2::new(3.8, 3.8)], Stroke::new(1.3, Color32::WHITE));
                        ui.painter().line_segment([cr.center() + Vec2::new(3.8, -3.8), cr.center() + Vec2::new(-3.8, 3.8)], Stroke::new(1.3, Color32::WHITE));
                        if cresp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if cresp.on_hover_text("Tutup").clicked() {
                            self.save_user_data();
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    });
                });
            });
            self.render_floating_lyrics(ui);
        self.record_nav_history();
    }
}

fn main() -> eframe::Result {
    let (win_size, win_pos, win_max) = SpatialPlayerApp::load_startup_window();
    let mut vp = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_inner_size(win_size)
        .with_min_inner_size([760.0, 520.0])
        .with_maximized(win_max);
    if let Some(pos) = win_pos {
        vp = vp.with_position(pos);
    }

    let options = eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    };

    eframe::run_native(
        "Pemutar Musik",
        options,
        Box::new(|cc| Ok(Box::new(SpatialPlayerApp::new(cc)))),
    )
}

