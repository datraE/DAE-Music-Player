use super::*;

impl SpatialPlayerApp {
    pub(crate) fn data_file_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("pemutar_musik").join("data.txt")
    }

    pub(crate) fn load_startup_window() -> ([f32; 2], Option<[f32; 2]>, bool) {
        let mut size = [1020.0, 680.0];
        let mut pos = None;
        let mut max = false;
        if let Ok(content) = fs::read_to_string(Self::data_file_path()) {
            for line in content.lines().map(str::trim) {
                if let Some(s) = line.strip_prefix("[WIN_SIZE]") {
                    let p: Vec<f32> = s.split(';').filter_map(|x| x.parse::<f32>().ok()).collect();
                    if p.len() == 2 && p[0] >= 760.0 && p[1] >= 520.0 {
                        size = [p[0], p[1]];
                    }
                } else if let Some(s) = line.strip_prefix("[WIN_POS]") {
                    let p: Vec<f32> = s.split(';').filter_map(|x| x.parse::<f32>().ok()).collect();
                    if p.len() == 2 && p[0] > -10000.0 && p[1] > -10000.0 {
                        pos = Some([p[0], p[1]]);
                    }
                } else if let Some(s) = line.strip_prefix("[WIN_MAX]") {
                    if let Ok(b) = s.parse::<bool>() {
                        max = b;
                    }
                }
            }
        }
        (size, pos, max)
    }

    pub(crate) fn save_user_data(&self) {
        let path = Self::data_file_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut out = String::new();
        out.push_str(&format!("[VOL]{:.4}\n", self.volume));
        let clean_user = self.username.replace(['\r', '\n'], " ");
        let clean_bio = self.user_bio.replace(['\r', '\n'], " ");
        out.push_str(&format!("[USER_NAME]{}\n", clean_user));
        out.push_str(&format!("[USER_BIO]{}\n", clean_bio));
        if let Some(av) = &self.avatar_path {
            out.push_str(&format!("[USER_AVATAR]{}\n", av.to_string_lossy()));
        }
        if let Some(mdir) = &self.music_folder {
            out.push_str(&format!("[MUSIC_DIR]{}\n", mdir.to_string_lossy()));
        }
        if let Some(track) = self.current_index.and_then(|i| self.tracks.get(i)) {
            out.push_str(&format!("[LAST]{}\n", track.path.to_string_lossy()));
        }
        let pos_secs = if !self.player.empty() {
            self.player.get_pos().as_secs_f32()
        } else {
            self.resume_pos_secs
        };
        out.push_str(&format!("[POS]{:.3}\n", pos_secs));
        out.push_str(&format!("[EQ_ON]{}\n", self.eq_enabled));
        out.push_str(&format!("[EQ_PRESET]{}\n", self.active_preset));
        out.push_str(&format!(
            "[EQ_TONE]{:.2};{:.2};{:.2}\n",
            self.preamp_db, self.bass_db, self.treble_db
        ));
        let bands_str: Vec<String> = self.bands_db.iter().map(|b| format!("{:.2}", b)).collect();
        out.push_str(&format!("[EQ_BANDS]{}\n", bands_str.join(";")));

        out.push_str("[FAV]\n");
        for fav in &self.favorites {
            out.push_str(&fav.to_string_lossy());
            out.push('\n');
        }
        for (name, tracks) in &self.playlists {
            let clean_name = name.replace(['\r', '\n'], " ");
            out.push_str(&format!("[PL]{}\n", clean_name));
            for tr in tracks {
                out.push_str(&tr.to_string_lossy());
                out.push('\n');
            }
        }

        out.push_str(&format!("[WIN_SIZE]{:.1};{:.1}\n", self.win_size[0], self.win_size[1]));
        if let Some([wx, wy]) = self.win_pos {
            out.push_str(&format!("[WIN_POS]{:.1};{:.1}\n", wx, wy));
        }
        out.push_str(&format!("[WIN_MAX]{}\n", self.win_maximized));
        out.push_str(&format!("[FL_SIZE]{:.1};{:.1}\n", self.fl_win_size[0], self.fl_win_size[1]));
        if let Some([fx, fy]) = self.fl_win_pos {
            out.push_str(&format!("[FL_POS]{:.1};{:.1}\n", fx, fy));
        }
        out.push_str(&format!("[DARK_MODE]{}\n", self.dark_mode));
        out.push_str(&format!("[LYR_SCALE]{:.2}\n", self.lyrics_font_scale.clamp(0.50, 1.60)));
        out.push_str(&format!("[TR1_ON]{}\n", self.trans_line1_enabled));
        out.push_str(&format!("[TR1_MODE]{}\n", self.trans_line1_mode.replace(['\r', '\n'], "")));
        out.push_str(&format!("[TR2_ON]{}\n", self.trans_line2_enabled));
        out.push_str(&format!("[TR2_MODE]{}\n", self.trans_line2_mode.replace(['\r', '\n'], "")));
        if !self.ai_api_key.trim().is_empty() {
            out.push_str(&format!("[AI_KEY]{}\n", self.ai_api_key.trim().replace(['\r', '\n'], "")));
        }
        out.push_str(&format!("[ACC_EMAIL]{}\n", self.account_email.replace(['\r', '\n'], "")));
        out.push_str(&format!("[G_CID]{}\n", self.google_client_id.replace(['\r', '\n'], "")));
        out.push_str(&format!("[G_CSEC]{}\n", self.google_client_secret.replace(['\r', '\n'], "")));
        out.push_str(&format!("[G_REF]{}\n", self.google_refresh_token.replace(['\r', '\n'], "")));
        out.push_str(&format!("[PROF_TS]{}\n", self.profile_updated_at));
        out.push_str(&format!("[AUTO_SYNC]{}\n", self.auto_sync_enabled));
        out.push_str("[HIDDEN]\n");
        for h in &self.hidden_tracks {
            out.push_str(&h.to_string_lossy());
            out.push('\n');
        }
        let _ = fs::write(path, out);
    }

    pub(crate) fn load_user_data(&mut self) {
        let Ok(content) = fs::read_to_string(Self::data_file_path()) else {
            return;
        };
        let mut mode = 0u8;
        let mut loaded_pl: Vec<(String, Vec<PathBuf>)> = Vec::new();
        let mut last_path: Option<PathBuf> = None;

        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(v) = line.strip_prefix("[VOL]") {
                if let Ok(vol) = v.parse::<f32>() {
                    self.volume = vol.clamp(0.0, 1.5);
                    self.player.set_volume(self.volume);
                }
                continue;
            }
            if let Some(un) = line.strip_prefix("[USER_NAME]") {
                if !un.trim().is_empty() {
                    self.username = un.trim().to_string();
                }
                continue;
            }
            if let Some(ub) = line.strip_prefix("[USER_BIO]") {
                self.user_bio = ub.trim().to_string();
                continue;
            }
            if let Some(ua) = line.strip_prefix("[USER_AVATAR]") {
                let p = PathBuf::from(ua);
                if p.exists() {
                    self.avatar_path = Some(p);
                }
                continue;
            }
            if let Some(md) = line.strip_prefix("[MUSIC_DIR]") {
                let p = PathBuf::from(md);
                if p.exists() {
                    self.music_folder = Some(p);
                }
                continue;
            }
            if let Some(lp) = line.strip_prefix("[LAST]") {
                last_path = Some(PathBuf::from(lp));
                continue;
            }
            if let Some(ps) = line.strip_prefix("[POS]") {
                if let Ok(sec) = ps.parse::<f32>() {
                    self.resume_pos_secs = sec.max(0.0);
                }
                continue;
            }
            if let Some(on) = line.strip_prefix("[EQ_ON]") {
                if let Ok(b) = on.parse::<bool>() {
                    self.eq_enabled = b;
                }
                continue;
            }
            if let Some(pr) = line.strip_prefix("[EQ_PRESET]") {
                self.active_preset = match pr {
                    "Flat" => "Flat",
                    "Bass" => "Bass",
                    "Rock" => "Rock",
                    "Pop" => "Pop",
                    "Jazz" => "Jazz",
                    "Vocal" => "Vocal",
                    _ => "Custom",
                };
                continue;
            }
            if let Some(tone) = line.strip_prefix("[EQ_TONE]") {
                let parts: Vec<f32> = tone.split(';').filter_map(|s| s.parse::<f32>().ok()).collect();
                if parts.len() == 3 {
                    self.preamp_db = parts[0].clamp(-12.0, 12.0);
                    self.bass_db = parts[1].clamp(-12.0, 12.0);
                    self.treble_db = parts[2].clamp(-12.0, 12.0);
                }
                continue;
            }
            if let Some(bands) = line.strip_prefix("[EQ_BANDS]") {
                let vals: Vec<f32> = bands.split(';').filter_map(|s| s.parse::<f32>().ok()).collect();
                if vals.len() == 10 {
                    for i in 0..10 {
                        self.bands_db[i] = vals[i].clamp(-12.0, 12.0);
                    }
                }
                continue;
            }
            if let Some(s) = line.strip_prefix("[WIN_SIZE]") {
                let p: Vec<f32> = s.split(';').filter_map(|x| x.parse::<f32>().ok()).collect();
                if p.len() == 2 && p[0] >= 760.0 && p[1] >= 520.0 {
                    self.win_size = [p[0], p[1]];
                }
                continue;
            }
            if let Some(s) = line.strip_prefix("[WIN_POS]") {
                let p: Vec<f32> = s.split(';').filter_map(|x| x.parse::<f32>().ok()).collect();
                if p.len() == 2 && p[0] > -10000.0 && p[1] > -10000.0 {
                    self.win_pos = Some([p[0], p[1]]);
                }
                continue;
            }
            if let Some(s) = line.strip_prefix("[WIN_MAX]") {
                if let Ok(b) = s.parse::<bool>() {
                    self.win_maximized = b;
                }
                continue;
            }
                        if let Some(s) = line.strip_prefix("[FL_SIZE]") {
                let p: Vec<f32> = s.split(';').filter_map(|x| x.parse::<f32>().ok()).collect();
                if p.len() == 2 && p[0] >= 260.0 && p[1] >= 92.0 {
                    self.fl_win_size = [p[0], p[1]];
                }
                continue;
            }
            if let Some(s) = line.strip_prefix("[FL_POS]") {
                let p: Vec<f32> = s.split(';').filter_map(|x| x.parse::<f32>().ok()).collect();
                if p.len() == 2 && p[0] > -10000.0 && p[1] > -10000.0 {
                    self.fl_win_pos = Some([p[0], p[1]]);
                }
                continue;
            }
            if line == "[FAV]" {
                mode = 1;
                continue;
            }
            if let Some(name) = line.strip_prefix("[PL]") {
                loaded_pl.push((name.to_string(), Vec::new()));
                mode = 2;
                continue;
            }
            if let Some(dm) = line.strip_prefix("[DARK_MODE]") {
                if let Ok(b) = dm.parse::<bool>() {
                    self.dark_mode = b;
                }
                continue;
            }
            if let Some(ls) = line.strip_prefix("[LYR_SCALE]") {
                if let Ok(s) = ls.parse::<f32>() {
                    self.lyrics_font_scale = s.clamp(0.50, 1.60);
                }
                continue;
            }
            if let Some(v) = line.strip_prefix("[TR1_ON]") {
                if let Ok(b) = v.parse::<bool>() {
                    self.trans_line1_enabled = b;
                }
                continue;
            }
            if let Some(v) = line.strip_prefix("[TR1_MODE]") {
                if !v.trim().is_empty() {
                    self.trans_line1_mode = v.trim().to_string();
                }
                continue;
            }
            if let Some(v) = line.strip_prefix("[TR2_ON]") {
                if let Ok(b) = v.parse::<bool>() {
                    self.trans_line2_enabled = b;
                }
                continue;
            }
            if let Some(v) = line.strip_prefix("[TR2_MODE]") {
                if !v.trim().is_empty() {
                    self.trans_line2_mode = v.trim().to_string();
                }
                continue;
            }
            if let Some(v) = line.strip_prefix("[AI_KEY]") {
                self.ai_api_key = v.trim().to_string();
                continue;
            }
            if let Some(v) = line.strip_prefix("[ACC_EMAIL]") { self.account_email = v.trim().to_string(); continue; }
            if let Some(v) = line.strip_prefix("[G_CID]") { self.google_client_id = v.trim().to_string(); continue; }
            if let Some(v) = line.strip_prefix("[G_CSEC]") { self.google_client_secret = v.trim().to_string(); continue; }
            if let Some(v) = line.strip_prefix("[G_REF]") { self.google_refresh_token = v.trim().to_string(); continue; }
            if let Some(v) = line.strip_prefix("[AUTO_SYNC]") { if let Ok(b) = v.trim().parse::<bool>() { self.auto_sync_enabled = b; } continue; }
            if let Some(v) = line.strip_prefix("[PROF_TS]") { if let Ok(ts) = v.trim().parse::<u64>() { self.profile_updated_at = ts; } continue; }
            if line == "[HIDDEN]" {
                mode = 3;
                continue;
            }
            let p = PathBuf::from(line);
            if p.exists() {
                if mode == 3 {
                    self.hidden_tracks.insert(p);
                    continue;
                }
                if !self.tracks.iter().any(|t| t.path == p) {
                    self.tracks.push(Self::read_track_metadata(&p));
                }
                if mode == 1 {
                    self.favorites.insert(p);
                } else if mode == 2 {
                    if let Some((_, list)) = loaded_pl.last_mut() {
                        if !list.contains(&p) {
                            list.push(p);
                        }
                    }
                }
            }
        }
        if !loaded_pl.is_empty() {
            self.tracks.retain(|t| !self.hidden_tracks.contains(&t.path));
            self.playlists = loaded_pl;
        }
        if let Some(lp) = last_path {
            if lp.exists() {
                if let Some(idx) = self.tracks.iter().position(|t| t.path == lp) {
                    self.current_index = Some(idx);
                    self.status_msg = self.tracks[idx].title.clone();
                } else {
                    self.tracks.push(Self::read_track_metadata(&lp));
                    let idx = self.tracks.len() - 1;
                    self.current_index = Some(idx);
                    self.status_msg = self.tracks[idx].title.clone();
                }
            }
        }
        self.sync_eq_to_audio();
    }
}