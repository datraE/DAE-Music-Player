use super::*;
use lofty::tag::ItemKey;

#[derive(Clone)]
pub struct LyricLine {
    pub time_secs: Option<f32>,
    pub text: String,
}

fn strip_inline_timestamps(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('>') {
            let inner = &after[..end];
            if inner.contains(':') && inner.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                rest = &after[end + 1..];
                continue;
            }
        }
        out.push('<');
        rest = after;
    }
    out.push_str(rest);
    out.trim().to_string()
}

fn parse_lrc_timestamp(token: &str) -> Option<f32> {
    let (m_str, rest) = token.split_once(':')?;
    let mins: f32 = m_str.trim().parse().ok()?;
    let (s_str, frac_secs) = if let Some((s, f)) = rest.split_once('.').or_else(|| rest.split_once(':')) {
        let f_clean = f.trim();
        let f_val: f32 = f_clean.parse().ok()?;
        let denom = 10_f32.powi(f_clean.len().min(6) as i32);
        (s, f_val / denom)
    } else {
        (rest, 0.0)
    };
    let secs: f32 = s_str.trim().parse().ok()?;
    Some((mins * 60.0 + secs + frac_secs).max(0.0))
}

fn parse_lyrics(raw: &str) -> (Vec<LyricLine>, bool) {
    let mut synced: Vec<LyricLine> = Vec::new();
    let mut offset_secs: f32 = 0.0;

    for raw_line in raw.lines() {
        let mut rest = raw_line.trim();
        if rest.is_empty() {
            continue;
        }

        if let Some(inner) = rest.strip_prefix("[offset:").and_then(|s| s.strip_suffix(']')) {
            if let Ok(ms) = inner.trim().parse::<f32>() {
                offset_secs = ms / 1000.0;
            }
            continue;
        }

        let mut times: Vec<f32> = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(t) = parse_lrc_timestamp(tag) {
                    times.push(t);
                    rest = rest[end + 1..].trim_start();
                    continue;
                }
            }
            break;
        }

        if !times.is_empty() {
            let text = strip_inline_timestamps(rest);
            for t in times {
                synced.push(LyricLine {
                    time_secs: Some((t - offset_secs).max(0.0)),
                    text: text.clone(),
                });
            }
        }
    }

    if !synced.is_empty() {
        synced.sort_by(|a, b| {
            a.time_secs
                .unwrap_or(0.0)
                .partial_cmp(&b.time_secs.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        while synced.first().map(|l| l.text.is_empty()).unwrap_or(false) {
            synced.remove(0);
        }
        while synced.last().map(|l| l.text.is_empty()).unwrap_or(false) {
            synced.pop();
        }
        let mut deduped: Vec<LyricLine> = Vec::with_capacity(synced.len());
        for line in synced {
            let prev_empty = deduped.last().map(|l| l.text.is_empty()).unwrap_or(false);
            if line.text.is_empty() && prev_empty {
                continue;
            }
            deduped.push(line);
        }
        return (deduped, true);
    }

    let mut plain: Vec<LyricLine> = Vec::new();
    for raw_line in raw.lines() {
        let t = raw_line.trim().to_string();
        if t.is_empty() && plain.last().map(|l| l.text.is_empty()).unwrap_or(true) {
            continue;
        }
        plain.push(LyricLine {
            time_secs: None,
            text: t,
        });
    }
    while plain.last().map(|l| l.text.is_empty()).unwrap_or(false) {
        plain.pop();
    }
    (plain, false)
}

fn read_raw_lyrics(path: &Path) -> Option<String> {
    let cache_path = scraper::lyrics_path_for(path);
    if let Ok(txt) = fs::read_to_string(&cache_path) {
        if !txt.trim().is_empty() {
            return Some(txt);
        }
    }
    if let Ok(tagged) = lofty::read_from_path(path) {
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(lyr) = tag
                .get_string(ItemKey::Lyrics)
                .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
            {
                if !lyr.trim().is_empty() {
                    return Some(lyr.to_string());
                }
            }
        }
    }
    None
}

impl SpatialPlayerApp {
    pub(crate) fn ensure_lyrics_loaded(&mut self, path: &Path) {
        if self.lyrics_cache_path.as_deref() == Some(path) {
            return;
        }
        self.lyrics_cache_path = Some(path.to_path_buf());
        if let Some(raw) = read_raw_lyrics(path) {
            let (lines, synced) = parse_lyrics(&raw);
            self.lyrics_lines = lines;
            self.lyrics_is_synced = synced;
        } else {
            self.lyrics_lines.clear();
            self.lyrics_is_synced = false;
        }
    }

    pub(crate) fn render_lyrics_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let close_now = ctx.input(|i| i.key_pressed(egui::Key::Escape));

        if let Some(cur_idx) = self.current_index {
            if let Some(path) = self.tracks.get(cur_idx).map(|t| t.path.clone()) {
                self.ensure_lyrics_loaded(&path);
                if !self.lyrics_lines.is_empty() {
                    if self.trans_line1_enabled {
                        let m1 = self.trans_line1_mode.clone();
                        self.ensure_translation(&path, &m1);
                    }
                    if self.trans_line2_enabled {
                        let m2 = self.trans_line2_mode.clone();
                        self.ensure_translation(&path, &m2);
                    }
                }
            }
        }

        let current_track = self.current_index.and_then(|i| self.tracks.get(i)).cloned();
        let Some(track) = current_track else {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Belum ada lagu yang diputar. Pilih lagu dari daftar terlebih dahulu.")
                        .size(13.0)
                        .color(Color32::from_white_alpha(200))
                );
            });
            if close_now {
                self.show_lyrics = false;
            }
            return;
        };

        let tr1_lines: Vec<String> = if self.trans_line1_enabled {
            let k1 = translator::normalize_lang_code(&self.trans_line1_mode);
            self.trans_cache.get(&(track.path.clone(), k1)).cloned().unwrap_or_default()
        } else {
            Vec::new()
        };
        let tr2_lines: Vec<String> = if self.trans_line2_enabled {
            let k2 = translator::normalize_lang_code(&self.trans_line2_mode);
            self.trans_cache.get(&(track.path.clone(), k2)).cloned().unwrap_or_default()
        } else {
            Vec::new()
        };
        let is_translating = (self.trans_line1_enabled
            && self.trans_in_flight.contains(&(
                track.path.clone(),
                translator::normalize_lang_code(&self.trans_line1_mode),
            )))
            || (self.trans_line2_enabled
                && self.trans_in_flight.contains(&(
                    track.path.clone(),
                    translator::normalize_lang_code(&self.trans_line2_mode),
                )));

        let avail_w = ui.available_width();
        let panel_rect = ui.max_rect();
        let avail_h = ui.available_height().max(180.0);
        let w_t = ((avail_w - 820.0) / 360.0).clamp(0.0, 1.0);
        let h_t = ((avail_h - 490.0) / 110.0).clamp(0.0, 1.0);
        let mut big_t = (w_t + h_t) * 0.5;
        if self.lyrics_fullscreen {
            big_t = big_t.max(0.85);
        }
        let lyr_scale_id = egui::Id::from(egui::ViewportId::ROOT).with("lyrics_user_font_scale");
        let mut lyr_scale = ctx.data_mut(|d| *d.get_temp_mut_or(lyr_scale_id, 1.0_f32));
        let left_w = (avail_w * (0.36 - 0.04 * big_t)).clamp(190.0, 320.0 + 110.0 * big_t);
        let right_w = (avail_w - left_w - 22.0).max(200.0);

        let current_secs = if self.is_seeking {
            self.seek_preview
        } else if !self.player.empty() {
            self.player.get_pos().as_secs_f32()
        } else {
            self.resume_pos_secs
        };

        let active_idx: Option<usize> = if self.lyrics_is_synced {
            self.lyrics_lines
                .iter()
                .enumerate()
                .rev()
                .find(|(_, l)| l.time_secs.map(|t| current_secs + 0.15 >= t).unwrap_or(false))
                .map(|(i, _)| i)
        } else {
            None
        };

        let now = ctx.input(|i| i.time);
        let dt = ctx.input(|i| i.stable_dt).min(0.05);

        let scroll_y_id = ui.scope_id().with("lyrics_smooth_scroll_y");
        let manual_until_id = ui.scope_id().with("lyrics_manual_until");
        let last_track_id = ui.scope_id().with("lyrics_last_track");
        let active_y_id = ui.scope_id().with("lyrics_active_rel_y");

        let prev_track = ctx.data_mut(|d| d.get_temp::<PathBuf>(last_track_id));
        let mut smooth_scroll_y = ctx.data_mut(|d| *d.get_temp_mut_or(scroll_y_id, 0.0_f32));
        let mut manual_until = ctx.data_mut(|d| *d.get_temp_mut_or(manual_until_id, 0.0_f64));
        let last_active_rel_y = ctx.data_mut(|d| *d.get_temp_mut_or(active_y_id, 0.0_f32));

        if prev_track.as_ref() != Some(&track.path) {
            smooth_scroll_y = 0.0;
            manual_until = 0.0;
            ctx.data_mut(|d| d.insert_temp(last_track_id, track.path.clone()));
        }

        let mut seek_to_secs: Option<f32> = None;
        let mut fs_media_act: u8 = 0;

        ui.horizontal_top(|ui| {
            // SISI KIRI: Cover Besar 3D + Info Lagu (Posisi di tengah vertikal!)
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, avail_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    let ctrl_extra = if self.lyrics_fullscreen { 48.0 } else { 0.0 };
                    let cov_side = (left_w - 24.0)
                        .min((avail_h - (106.0 + 24.0 * big_t) - ctrl_extra).max(110.0))
                        .clamp(110.0, 270.0 + 90.0 * big_t);
                    let cov_sz = Vec2::splat(cov_side);
                    let est_block_h = cov_side + 16.0 + (72.0 + 24.0 * big_t) + ctrl_extra;
                    let top_pad = ((avail_h - est_block_h) * 0.5).max(0.0);

                    ui.add_space(top_pad);
                    if let Some(tex) = &self.active_cover {
                        let (cr, _) = ui.allocate_exact_size(cov_sz, egui::Sense::hover());
                        paint_3d_shadow(ui.painter(), cr, 12, 10.0);
                        let uv = calc_cover_uv(tex.size_vec2(), cov_sz, Vec2::ZERO);
                        ui.put(
                            cr,
                            egui::Image::new((tex.id(), cov_sz))
                                .uv(uv)
                                .corner_radius(CornerRadius::same(12)),
                        );
                        ui.painter().rect_stroke(
                            cr,
                            CornerRadius::same(12),
                            Stroke::new(1.0, Color32::from_white_alpha(95)),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        draw_thumb_3d(ui, None, &track.title, cov_sz, 12);
                    }

                    ui.add_space(16.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w - 12.0, 80.0 + 28.0 * big_t),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(&track.title)
                                    .size(18.0 + 6.0 * big_t)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(&track.artist)
                                    .size(13.0 + 3.0 * big_t)
                                    .strong()
                                    .color(Color32::from_white_alpha(220)),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format!(
                                    "{}  •  {}",
                                    track.album,
                                    format_duration(track.duration)
                                ))
                                .size(11.5 + 2.0 * big_t)
                                .color(Color32::from_white_alpha(155)),
                            );
                        },
                    );
                    if self.lyrics_fullscreen {
                        ui.add_space(10.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(172.0, 36.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                // Shuffle
                                let (sr, sresp) = ui.allocate_exact_size(Vec2::new(26.0, 30.0), egui::Sense::click());
                                if sresp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let sc = if self.shuffle || sresp.hovered() {
                                    Color32::WHITE
                                } else {
                                    Color32::from_white_alpha(135)
                                };
                                let c = sr.center() - Vec2::new(0.0, 1.0);
                                ui.painter().line_segment([c + Vec2::new(-5.0, -3.2), c + Vec2::new(5.0, 3.2)], Stroke::new(1.35, sc));
                                ui.painter().line_segment([c + Vec2::new(-5.0, 3.2), c + Vec2::new(5.0, -3.2)], Stroke::new(1.35, sc));
                                ui.painter().line_segment([c + Vec2::new(2.8, -3.2), c + Vec2::new(5.0, -3.2)], Stroke::new(1.35, sc));
                                ui.painter().line_segment([c + Vec2::new(5.0, -3.2), c + Vec2::new(5.0, -1.0)], Stroke::new(1.35, sc));
                                ui.painter().line_segment([c + Vec2::new(2.8, 3.2), c + Vec2::new(5.0, 3.2)], Stroke::new(1.35, sc));
                                ui.painter().line_segment([c + Vec2::new(5.0, 3.2), c + Vec2::new(5.0, 1.0)], Stroke::new(1.35, sc));
                                if self.shuffle {
                                    ui.painter().circle_filled(Pos2::new(sr.center().x, sr.center().y + 8.5), 1.5, Color32::WHITE);
                                }
                                if sresp.on_hover_text("Putar Acak").clicked() {
                                    fs_media_act = 1;
                                }

                                // Prev
                                let (pr, presp) = ui.allocate_exact_size(Vec2::new(28.0, 30.0), egui::Sense::click());
                                if presp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let pcol = if presp.hovered() { Color32::WHITE } else { Color32::from_white_alpha(220) };
                                let pc = pr.center();
                                ui.painter().rect_filled(Rect::from_center_size(pc + Vec2::new(-4.5, 0.0), Vec2::new(1.7, 9.5)), 0.5, pcol);
                                ui.painter().add(Shape::convex_polygon(
                                    vec![pc + Vec2::new(-2.8, 0.0), pc + Vec2::new(4.8, -4.6), pc + Vec2::new(4.8, 4.6)],
                                    pcol,
                                    Stroke::NONE,
                                ));
                                if presp.on_hover_text("Sebelumnya").clicked() {
                                    fs_media_act = 2;
                                }

                                // Play / Pause
                                let (br, bresp) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
                                if bresp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let bc = br.center();
                                ui.painter().circle_filled(
                                    bc,
                                    16.5,
                                    Color32::from_white_alpha(if bresp.hovered() { 255 } else { 232 }),
                                );
                                if self.is_playing {
                                    ui.painter().rect_filled(Rect::from_center_size(bc + Vec2::new(-3.0, 0.0), Vec2::new(2.8, 10.5)), 1.0, TEXT_INK);
                                    ui.painter().rect_filled(Rect::from_center_size(bc + Vec2::new(3.0, 0.0), Vec2::new(2.8, 10.5)), 1.0, TEXT_INK);
                                } else {
                                    ui.painter().add(Shape::convex_polygon(
                                        vec![bc + Vec2::new(-3.2, -6.0), bc + Vec2::new(-3.2, 6.0), bc + Vec2::new(6.5, 0.0)],
                                        TEXT_INK,
                                        Stroke::NONE,
                                    ));
                                }
                                if bresp.on_hover_text(if self.is_playing { "Jeda" } else { "Putar" }).clicked() {
                                    fs_media_act = 3;
                                }

                                // Next
                                let (nr, nresp) = ui.allocate_exact_size(Vec2::new(28.0, 30.0), egui::Sense::click());
                                if nresp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let ncol = if nresp.hovered() { Color32::WHITE } else { Color32::from_white_alpha(220) };
                                let nc = nr.center();
                                ui.painter().add(Shape::convex_polygon(
                                    vec![nc + Vec2::new(-4.8, -4.6), nc + Vec2::new(-4.8, 4.6), nc + Vec2::new(2.8, 0.0)],
                                    ncol,
                                    Stroke::NONE,
                                ));
                                ui.painter().rect_filled(Rect::from_center_size(nc + Vec2::new(4.5, 0.0), Vec2::new(1.7, 9.5)), 0.5, ncol);
                                if nresp.on_hover_text("Berikutnya").clicked() {
                                    fs_media_act = 4;
                                }

                                // Repeat
                                let (rr, rresp) = ui.allocate_exact_size(Vec2::new(26.0, 30.0), egui::Sense::click());
                                if rresp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let rcol = if self.repeat != RepeatMode::Off || rresp.hovered() {
                                    Color32::WHITE
                                } else {
                                    Color32::from_white_alpha(135)
                                };
                                let rc = rr.center() - Vec2::new(0.0, 1.0);
                                ui.painter().rect_stroke(Rect::from_center_size(rc, Vec2::new(14.0, 10.5)), CornerRadius::same(4), Stroke::new(1.35, rcol), egui::StrokeKind::Inside);
                                ui.painter().line_segment([rc + Vec2::new(3.8, -5.2), rc + Vec2::new(6.2, -5.2)], Stroke::new(1.35, rcol));
                                ui.painter().line_segment([rc + Vec2::new(4.2, -6.8), rc + Vec2::new(6.5, -5.2)], Stroke::new(1.25, rcol));
                                ui.painter().line_segment([rc + Vec2::new(4.2, -3.6), rc + Vec2::new(6.5, -5.2)], Stroke::new(1.25, rcol));
                                if self.repeat == RepeatMode::One {
                                    ui.painter().line_segment([rc + Vec2::new(0.2, -2.5), rc + Vec2::new(0.2, 2.5)], Stroke::new(1.35, Color32::WHITE));
                                    ui.painter().line_segment([rc + Vec2::new(-1.2, -1.1), rc + Vec2::new(0.2, -2.5)], Stroke::new(1.25, Color32::WHITE));
                                    ui.painter().line_segment([rc + Vec2::new(-1.1, 2.5), rc + Vec2::new(1.5, 2.5)], Stroke::new(1.2, Color32::WHITE));
                                }
                                if self.repeat != RepeatMode::Off {
                                    ui.painter().circle_filled(Pos2::new(rr.center().x, rr.center().y + 8.5), 1.5, Color32::WHITE);
                                }
                                if rresp.on_hover_text("Ulangi").clicked() {
                                    fs_media_act = 5;
                                }
                            },
                        );
                    }
                },
            );

            ui.add_space(18.0);

            // SISI KANAN: Panel Lirik Berjalan
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, avail_h),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    let pad_x = (24.0 + 20.0 * big_t).round() as i8;
                    let pad_y = (18.0 + 10.0 * big_t).round() as i8;
                    let _card_resp = egui::Frame::new()
                        .fill(Color32::from_black_alpha(36))
                        .corner_radius(CornerRadius::same(10))
                        .stroke(Stroke::new(1.0, Color32::from_white_alpha(22)))
                        .inner_margin(Margin::symmetric(pad_x, pad_y))
                        .show(ui, |ui| {
                            let card_inner_h = (avail_h - (pad_y as f32 * 2.0 + 2.0)).max(140.0);
                            ui.set_min_size(Vec2::new(
                                (right_w - (pad_x as f32 * 2.0 + 2.0)).max(160.0),
                                card_inner_h,
                            ));

                            if self.lyrics_lines.is_empty() {
                                ui.centered_and_justified(|ui| {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space((avail_h * 0.30).max(16.0));
                                        ui.label(
                                            RichText::new("Lirik belum tersedia untuk lagu ini")
                                                .size(14.5 + 5.5 * big_t)
                                                .strong()
                                                .color(Color32::WHITE),
                                        );
                                        ui.add_space(8.0);
                                        if self.missing_map.get(&track.path).map(|m| m.need_lyrics).unwrap_or(false) {
                                            if self.scrape_in_flight.contains(&track.path) {
                                                ui.label(
                                                    RichText::new("Sedang mencari lirik...")
                                                        .size(12.0 + 3.0 * big_t)
                                                        .color(Color32::from_white_alpha(215)),
                                                );
                                            } else if let Some(cur_idx) = self.current_index {
                                                let find_btn = egui::Button::new(
                                                    RichText::new("Cari Lirik Otomatis").size(12.0).strong().color(TEXT_INK),
                                                )
                                                .fill(Color32::from_white_alpha(238))
                                                .corner_radius(CornerRadius::same(14));
                                                if ui.add_sized([144.0, 30.0], find_btn).clicked() {
                                                    self.queue_scrape_track(cur_idx);
                                                }
                                            }
                                        }
                                    });
                                });
                                return;
                            }

                            let pointer_in_lyrics = ctx
                                .input(|i| i.pointer.hover_pos())
                                .map(|p| ui.clip_rect().contains(p))
                                .unwrap_or(false);
                            let user_scrolled = pointer_in_lyrics
                                && ctx.input(|i| {
                                    i.smooth_scroll_delta.y.abs() > 0.2
                                        || i.raw.events.iter().any(|e| {
                                            matches!(e, egui::Event::MouseWheel { delta, .. } if delta.y.abs() > 0.01)
                                        })
                                });
                            let bar_zone_x = ui.clip_rect().right() - 28.0;
                            let pointer_on_bar = ctx
                                .input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()))
                                .map(|p| ui.clip_rect().contains(p) && p.x >= bar_zone_x)
                                .unwrap_or(false);
                            let dragging_bar = (pointer_on_bar && ctx.input(|i| i.pointer.primary_down()))
                                || (pointer_in_lyrics && ctx.input(|i| i.pointer.is_decidedly_dragging()));
                            if self.lyrics_is_synced && (user_scrolled || dragging_bar) {
                                manual_until = now + 3.0;
                            }

                            if self.lyrics_is_synced && now >= manual_until {
                                let target_scroll_y = (last_active_rel_y - card_inner_h * 0.42).max(0.0);
                                let diff = target_scroll_y - smooth_scroll_y;
                                if diff.abs() > 0.5 {
                                    smooth_scroll_y += diff * (1.0 - (-dt * 7.5).exp());
                                    ctx.request_repaint();
                                } else {
                                    smooth_scroll_y = target_scroll_y;
                                }
                            }

                            let mut scroll = egui::ScrollArea::vertical()
                                .id_salt("lyrics_scroll_area")
                                .auto_shrink([false, false]);
                            if self.lyrics_is_synced && now >= manual_until {
                                scroll = scroll.vertical_scroll_offset(smooth_scroll_y);
                            }

                            let scroll_out = scroll.show(ui, |ui| {
                                let inner_w = ui.available_width();
                                let content_top_y = ui.cursor().top();
                                let lines_snapshot = self.lyrics_lines.clone();

                                if self.lyrics_is_synced {
                                    ui.add_space((card_inner_h * 0.34).max(24.0));
                                }

                                if is_translating {
                                    ui.label(
                                        RichText::new("Menerjemahkan lirik...")
                                            .size(11.0 + 2.5 * big_t)
                                            .color(Color32::from_white_alpha(150)),
                                    );
                                    ui.add_space(8.0);
                                }

                                for (i, line) in lines_snapshot.iter().enumerate() {
                                    let is_active = active_idx == Some(i);
                                    let is_past = active_idx.map(|a| i < a).unwrap_or(false);
                                    let display_txt = if line.text.is_empty() {
                                        "•  •  •"
                                    } else {
                                        line.text.as_str()
                                    };

                                    let anim = if self.lyrics_is_synced {
                                        ctx.animate_bool_with_time(
                                            ui.scope_id().with(("lyr_line_anim", i)),
                                            is_active,
                                            0.28,
                                        )
                                    } else {
                                        0.0
                                    };
                                    let eased = 0.5 - 0.5 * (anim * std::f32::consts::PI).cos();

                                    let target_alpha = if !self.lyrics_is_synced {
                                        235.0
                                    } else if is_past {
                                        105.0 + 150.0 * eased
                                    } else {
                                        175.0 + 80.0 * eased
                                    };
                                    let txt_col = Color32::from_white_alpha(target_alpha.round() as u8);
                                    let font_sz = ((14.5 + 8.5 * big_t) + (3.5 + 3.0 * big_t) * eased) * lyr_scale;
                                    let x_shift = eased * (8.0 + 5.0 * big_t) * lyr_scale.min(1.25);

                                    let tr1_opt = tr1_lines.get(i).map(|s| s.trim()).filter(|s| !s.is_empty());
                                    let tr2_opt = tr2_lines.get(i).map(|s| s.trim()).filter(|s| !s.is_empty());

                                    let row_resp = ui.allocate_ui_with_layout(
                                        Vec2::new(inner_w, 0.0),
                                        egui::Layout::top_down(egui::Align::LEFT),
                                        |ui| {
                                            ui.horizontal(|ui| {
                                                ui.add_space(x_shift);
                                                let block_resp = ui.allocate_ui_with_layout(
                                                    Vec2::new((inner_w - x_shift - 4.0).max(60.0), 0.0),
                                                    egui::Layout::top_down(egui::Align::LEFT),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.y = 2.0;
                                                        let sense = if self.lyrics_is_synced {
                                                            egui::Sense::click()
                                                        } else {
                                                            egui::Sense::hover()
                                                        };
                                                        let mut rt = RichText::new(display_txt).size(font_sz).color(txt_col);
                                                        if eased > 0.45 {
                                                            rt = rt.strong();
                                                        }
                                                        let mut clicked_any = ui.add(egui::Label::new(rt).sense(sense)).clicked();

                                                        if !line.text.is_empty() {
                                                            let tr_sz = ((11.5 + 4.5 * big_t) + (2.0 + 1.0 * big_t) * eased) * lyr_scale;
                                                            if let Some(t1) = tr1_opt {
                                                                let c1 = Color32::from_white_alpha((target_alpha * 0.80).round() as u8);
                                                                if ui.add(egui::Label::new(RichText::new(t1).size(tr_sz).color(c1)).sense(sense)).clicked() {
                                                                    clicked_any = true;
                                                                }
                                                            }
                                                            if let Some(t2) = tr2_opt {
                                                                let c2 = Color32::from_white_alpha((target_alpha * 0.72).round() as u8);
                                                                if ui.add(egui::Label::new(RichText::new(t2).size(tr_sz).color(c2)).sense(sense)).clicked() {
                                                                    clicked_any = true;
                                                                }
                                                            }
                                                        }
                                                        clicked_any
                                                    },
                                                );
                                                let blk_r = block_resp.response.rect;
                                                if eased > 0.02 {
                                                    let bar_h = (blk_r.height() - 4.0).max(8.0) * eased;
                                                    let cy = blk_r.center().y;
                                                    let bar_w = 3.5 + 1.5 * big_t;
                                                    let bar_off = 11.0 + 3.0 * big_t;
                                                    let bar = Rect::from_min_max(
                                                        Pos2::new(blk_r.left() - bar_off, cy - bar_h * 0.5),
                                                        Pos2::new(blk_r.left() - (bar_off - bar_w), cy + bar_h * 0.5),
                                                    );
                                                    let bar_col = Color32::from_white_alpha((eased * 235.0) as u8);
                                                    ui.painter().rect_filled(bar, CornerRadius::same(2), bar_col);
                                                }
                                                (block_resp.response, block_resp.inner)
                                            })
                                            .inner
                                        },
                                    );

                                    let (line_resp, line_clicked) = row_resp.inner;
                                    if self.lyrics_is_synced {
                                        if ctx.input(|inp| inp.pointer.hover_pos()).map(|p| line_resp.rect.contains(p)).unwrap_or(false) {
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if line_clicked {
                                            seek_to_secs = line.time_secs;
                                            manual_until = 0.0;
                                        }
                                        if is_active {
                                            let rel_y = line_resp.rect.center().y - content_top_y;
                                            ctx.data_mut(|d| d.insert_temp(active_y_id, rel_y));
                                        }
                                    }

                                    let has_tr = !line.text.is_empty() && (tr1_opt.is_some() || tr2_opt.is_some());
                                    let base_gap = (if has_tr { 12.0 + 9.0 * big_t } else { 9.0 + 7.0 * big_t }) * lyr_scale;
                                    ui.add_space(base_gap + (3.0 + 3.0 * big_t) * lyr_scale * eased);
                                }

                                if self.lyrics_is_synced {
                                    ui.add_space((card_inner_h * 0.45).max(48.0));
                                }
                            });

                            if self.lyrics_is_synced && now < manual_until {
                                smooth_scroll_y = scroll_out.state.clamped_offset().y;
                            }
                        });
                },
            );
        });

        ctx.data_mut(|d| {
            d.insert_temp(scroll_y_id, smooth_scroll_y);
            d.insert_temp(manual_until_id, manual_until);
        });

        if let Some(t_sec) = seek_to_secs {
            if self.player.empty() {
                if let Some(cur_i) = self.current_index {
                    self.play_index(&ctx, cur_i);
                    if t_sec > 0.2 {
                        let _ = self.player.try_seek(Duration::from_secs_f32(t_sec));
                    }
                }
            } else {
                let _ = self.player.try_seek(Duration::from_secs_f32(t_sec));
            }
        }

        match fs_media_act {
            1 => self.shuffle = !self.shuffle,
            2 => self.prev_track(&ctx),
            3 => self.toggle_play_pause(&ctx),
            4 => self.next_track(&ctx),
            5 => {
                self.repeat = match self.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
            }
            _ => {}
        }

        let prox_rect = Rect::from_min_size(
            panel_rect.left_top() - Vec2::new(26.0, 20.0),
            Vec2::new(150.0, 105.0),
        );
        let near_top_left = ctx
            .input(|i| i.pointer.hover_pos())
            .map(|p| prox_rect.contains(p))
            .unwrap_or(false);
        let reveal = ctx.animate_bool_with_time(
            ui.scope_id().with("lyr_top_btns_reveal"),
            near_top_left,
            0.20,
        );
        if reveal > 0.01 {
            let y_slide = (1.0 - reveal) * -4.0;
            let btns_rect = Rect::from_min_size(
                panel_rect.left_top() + Vec2::new(0.0, y_slide),
                Vec2::new(62.0, 26.0),
            );
            ui.scope_builder(UiBuilder::new().max_rect(btns_rect), |ui| {
                ui.set_opacity(reveal);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;

                    let (fs_r, fs_resp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                    let fs_col = if self.lyrics_fullscreen || fs_resp.hovered() {
                        Color32::WHITE
                    } else {
                        Color32::from_white_alpha(180)
                    };
                    draw_icon_fullscreen(ui.painter(), fs_r.center(), fs_col, self.lyrics_fullscreen);
                    if fs_resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let fs_tip = if self.lyrics_fullscreen {
                        "Keluar Layar Penuh"
                    } else {
                        "Layar Penuh Borderless"
                    };
                    if fs_resp.on_hover_text(fs_tip).clicked() {
                        self.lyrics_fullscreen = !self.lyrics_fullscreen;
                        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.lyrics_fullscreen));
                    }

                    let (fl_r, fl_resp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
                    let fl_col = if self.floating_lyrics || fl_resp.hovered() {
                        Color32::WHITE
                    } else {
                        Color32::from_white_alpha(180)
                    };
                    draw_icon_floating(ui.painter(), fl_r.center(), fl_col);
                    if self.floating_lyrics {
                        ui.painter().circle_filled(fl_r.center() + Vec2::new(0.0, 9.5), 1.5, Color32::WHITE);
                    }
                    if fl_resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let fl_tip = if self.floating_lyrics {
                        "Tutup Lirik Mengambang"
                    } else {
                        "Lirik Mengambang"
                    };
                    if fl_resp.on_hover_text(fl_tip).clicked() {
                        self.floating_lyrics = !self.floating_lyrics;
                    }
                });
            });
        }

        let card_pad_x = (24.0 + 20.0 * big_t).round();
        let zoom_prox = Rect::from_min_max(
            panel_rect.right_bottom() - Vec2::new(card_pad_x + 150.0, 90.0),
            panel_rect.right_bottom() + Vec2::new(26.0, 20.0),
        );
        let near_bot_right = !self.account_modal_open
            && ctx
                .input(|i| i.pointer.hover_pos())
                .map(|p| zoom_prox.contains(p))
                .unwrap_or(false);
        let zoom_reveal = ctx.animate_bool_with_time(
            ui.scope_id().with("lyr_zoom_btns_reveal"),
            near_bot_right,
            0.20,
        );
        if zoom_reveal > 0.01 {
            let y_slide = (1.0 - zoom_reveal) * 4.0;
            let z_pos = Pos2::new(
                panel_rect.right() - card_pad_x - 122.0,
                panel_rect.bottom() - 28.0 + y_slide,
            );
            egui::Area::new(ui.scope_id().with("lyr_zoom_area"))
                .order(egui::Order::Foreground)
                .fixed_pos(z_pos)
                .show(&ctx, |ui| {
                    ui.set_opacity(zoom_reveal);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let r_m = ui.add_sized(
                            [24.0, 22.0],
                            egui::Button::new(
                                RichText::new("-")
                                    .size(15.0)
                                    .strong()
                                    .color(Color32::from_white_alpha(225)),
                            )
                            .fill(Color32::TRANSPARENT),
                        );
                        if r_m.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if r_m.on_hover_text("Perkecil teks lirik").clicked() {
                            lyr_scale = (lyr_scale - 0.10).max(0.50);
                            ctx.request_repaint();
                        }

                        let r_p = ui.add_sized(
                            [42.0, 22.0],
                            egui::Button::new(
                                RichText::new(format!("{:.0}%", lyr_scale * 100.0))
                                    .size(11.5)
                                    .color(Color32::from_white_alpha(185)),
                            )
                            .fill(Color32::TRANSPARENT),
                        );
                        if r_p.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if r_p.on_hover_text("Reset ukuran (100%)").clicked() {
                            lyr_scale = 1.0;
                            ctx.request_repaint();
                        }

                        let r_pl = ui.add_sized(
                            [24.0, 22.0],
                            egui::Button::new(
                                RichText::new("+")
                                    .size(15.0)
                                    .strong()
                                    .color(Color32::from_white_alpha(225)),
                            )
                            .fill(Color32::TRANSPARENT),
                        );
                        if r_pl.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if r_pl.on_hover_text("Perbesar teks lirik").clicked() {
                            lyr_scale = (lyr_scale + 0.10).min(1.60);
                            ctx.request_repaint();
                        }
                    });
                });
        }

        if close_now {
            if self.lyrics_fullscreen {
                self.lyrics_fullscreen = false;
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            } else {
                self.show_lyrics = false;
            }
        }
    }

    pub(crate) fn render_floating_lyrics(&mut self, ui: &mut egui::Ui) {
        if !self.floating_lyrics {
            return;
        }

        if let Some(cur_idx) = self.current_index {
            if let Some(path) = self.tracks.get(cur_idx).map(|t| t.path.clone()) {
                self.ensure_lyrics_loaded(&path);
            }
        }

        let vp_id = egui::ViewportId::from_hash_of("floating_lyrics_window");
        let mut builder = egui::ViewportBuilder::default()
            .with_title("Lirik Mengambang")
            .with_decorations(false)
            .with_always_on_top()
            .with_inner_size(self.fl_win_size)
            .with_min_inner_size([260.0, 92.0])
            .with_resizable(true)
            .with_taskbar(false);
        if let Some(pos) = self.fl_win_pos {
            builder = builder.with_position(pos);
        }

        let track = self.current_index.and_then(|i| self.tracks.get(i)).cloned();
        let is_playing = self.is_playing;
        let is_synced = self.lyrics_is_synced;
        let lines = self.lyrics_lines.clone();
        if let Some(t) = &track {
            if !lines.is_empty() {
                if self.trans_line1_enabled {
                    let m1 = self.trans_line1_mode.clone();
                    self.ensure_translation(&t.path, &m1);
                }
                if self.trans_line2_enabled {
                    let m2 = self.trans_line2_mode.clone();
                    self.ensure_translation(&t.path, &m2);
                }
            }
        }
        let fl_tr1: Vec<String> = if self.trans_line1_enabled {
            track
                .as_ref()
                .and_then(|t| {
                    let k1 = translator::normalize_lang_code(&self.trans_line1_mode);
                    self.trans_cache.get(&(t.path.clone(), k1)).cloned()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let fl_tr2: Vec<String> = if self.trans_line2_enabled {
            track
                .as_ref()
                .and_then(|t| {
                    let k2 = translator::normalize_lang_code(&self.trans_line2_mode);
                    self.trans_cache.get(&(t.path.clone(), k2)).cloned()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let base = self.active_bg_color;
        let backdrop_tex = self.backdrop_tex.clone();
        let current_secs = if self.is_seeking {
            self.seek_preview
        } else if !self.player.empty() {
            self.player.get_pos().as_secs_f32()
        } else {
            self.resume_pos_secs
        };

        let mut act: u8 = 0;
        let mut close_req = false;
        let mut next_fl_size: Option<[f32; 2]> = None;
        let mut next_fl_pos: Option<[f32; 2]> = None;

        ui.show_viewport_immediate(vp_id, builder, |ui, _class| {
            let vctx = ui.ctx().clone();
            if vctx.input(|i| i.viewport().close_requested()) {
                close_req = true;
            }
            vctx.input(|i| {
                let vp = i.viewport();
                if let Some(ir) = vp.inner_rect {
                    if ir.width() >= 260.0 && ir.height() >= 92.0 {
                        next_fl_size = Some([ir.width(), ir.height()]);
                    }
                }
                if let Some(or) = vp.outer_rect.or(vp.inner_rect) {
                    if or.left() > -10000.0 && or.top() > -10000.0 {
                        next_fl_pos = Some([or.left(), or.top()]);
                    }
                }
            });
            if is_playing {
                vctx.request_repaint_after(Duration::from_millis(60));
            }

            egui::CentralPanel::default()
                .frame(egui::Frame::new().inner_margin(Margin::ZERO))
                .show(ui, |ui| {
                    let full = ui.max_rect();
                    let bp = ui.painter_at(full);

                    let top_l = lerp_color(base, Color32::WHITE, 0.06);
                    let bot_r = lerp_color(base, Color32::from_rgb(10, 12, 16), 0.50);
                    let bot_l = lerp_color(base, Color32::from_rgb(12, 14, 20), 0.36);
                    bp.rect_filled(full, CornerRadius::ZERO, base);
                    if let Some(btex) = &backdrop_tex {
                        let uv = calc_cover_uv(btex.size_vec2(), full.size(), Vec2::ZERO);
                        bp.image(btex.id(), full, uv, Color32::from_white_alpha(60));
                    }
                    paint_gradient_rect(
                        &bp,
                        full,
                        Color32::from_rgba_unmultiplied(top_l.r(), top_l.g(), top_l.b(), 210),
                        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 220),
                        Color32::from_rgba_unmultiplied(bot_r.r(), bot_r.g(), bot_r.b(), 242),
                        Color32::from_rgba_unmultiplied(bot_l.r(), bot_l.g(), bot_l.b(), 232),
                    );
                    bp.rect_stroke(
                        full,
                        CornerRadius::ZERO,
                        Stroke::new(1.0, Color32::from_white_alpha(38)),
                        egui::StrokeKind::Inside,
                    );

                    let mut on_edge = false;
                    if let Some(pos) = vctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos())) {
                        let edge = 6.0;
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
                            on_edge = true;
                            vctx.set_cursor_icon(cursor);
                            if vctx.input(|i| i.pointer.primary_pressed()) {
                                vctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
                            }
                        }
                    }

                    let hovered_win = vctx
                        .input(|i| i.pointer.hover_pos())
                        .map(|p| full.contains(p))
                        .unwrap_or(false);
                    let ctrl_alpha = vctx.animate_bool_with_time(
                        ui.scope_id().with("fl_ctrl_reveal"),
                        hovered_win,
                        0.18,
                    );

                    let header_rect = Rect::from_min_max(
                        full.left_top() + Vec2::new(14.0, 8.0),
                        Pos2::new(full.right() - 12.0, full.top() + 30.0),
                    );
                    ui.scope_builder(UiBuilder::new().max_rect(header_rect), |ui| {
                        ui.horizontal(|ui| {
                            let info_txt = match &track {
                                Some(t) => format!("{}  —  {}", t.title, t.artist),
                                None => "Pemutar Musik".to_string(),
                            };
                            let info_w = (header_rect.width() - 96.0).max(80.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(info_w, 20.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(info_txt)
                                                .size(11.0)
                                                .color(Color32::from_white_alpha(if hovered_win { 215 } else { 135 })),
                                        )
                                        .truncate(),
                                    );
                                },
                            );

                            if ctrl_alpha > 0.02 {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.set_opacity(ctrl_alpha);
                                    ui.spacing_mut().item_spacing.x = 4.0;

                                    let (xr, xresp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                                    if xresp.hovered() {
                                        vctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let xc = if xresp.hovered() { Color32::WHITE } else { Color32::from_white_alpha(200) };
                                    ui.painter().line_segment([xr.center() + Vec2::new(-3.5, -3.5), xr.center() + Vec2::new(3.5, 3.5)], Stroke::new(1.4, xc));
                                    ui.painter().line_segment([xr.center() + Vec2::new(3.5, -3.5), xr.center() + Vec2::new(-3.5, 3.5)], Stroke::new(1.4, xc));
                                    if xresp.on_hover_text("Tutup Lirik Mengambang").clicked() {
                                        act = 4;
                                    }

                                    let (nr, nresp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                                    if nresp.hovered() {
                                        vctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let nc = if nresp.hovered() { Color32::WHITE } else { Color32::from_white_alpha(200) };
                                    ui.painter().add(Shape::convex_polygon(
                                        vec![nr.center() + Vec2::new(-3.8, -3.8), nr.center() + Vec2::new(-3.8, 3.8), nr.center() + Vec2::new(2.2, 0.0)],
                                        nc,
                                        Stroke::NONE,
                                    ));
                                    ui.painter().rect_filled(Rect::from_center_size(nr.center() + Vec2::new(3.6, 0.0), Vec2::new(1.4, 7.6)), 0.5, nc);
                                    if nresp.on_hover_text("Berikutnya").clicked() {
                                        act = 3;
                                    }

                                    let (pr, presp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                                    if presp.hovered() {
                                        vctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let pc = if presp.hovered() { Color32::WHITE } else { Color32::from_white_alpha(220) };
                                    if is_playing {
                                        ui.painter().rect_filled(Rect::from_center_size(pr.center() + Vec2::new(-2.2, 0.0), Vec2::new(2.0, 8.0)), 0.5, pc);
                                        ui.painter().rect_filled(Rect::from_center_size(pr.center() + Vec2::new(2.2, 0.0), Vec2::new(2.0, 8.0)), 0.5, pc);
                                    } else {
                                        ui.painter().add(Shape::convex_polygon(
                                            vec![pr.center() + Vec2::new(-2.5, -4.5), pr.center() + Vec2::new(-2.5, 4.5), pr.center() + Vec2::new(4.8, 0.0)],
                                            pc,
                                            Stroke::NONE,
                                        ));
                                    }
                                    if presp.on_hover_text(if is_playing { "Jeda" } else { "Putar" }).clicked() {
                                        act = 2;
                                    }

                                    let (vr, vresp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                                    if vresp.hovered() {
                                        vctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let vc = if vresp.hovered() { Color32::WHITE } else { Color32::from_white_alpha(200) };
                                    ui.painter().rect_filled(Rect::from_center_size(vr.center() + Vec2::new(-3.6, 0.0), Vec2::new(1.4, 7.6)), 0.5, vc);
                                    ui.painter().add(Shape::convex_polygon(
                                        vec![vr.center() + Vec2::new(-2.2, 0.0), vr.center() + Vec2::new(3.8, -3.8), vr.center() + Vec2::new(3.8, 3.8)],
                                        vc,
                                        Stroke::NONE,
                                    ));
                                    if vresp.on_hover_text("Sebelumnya").clicked() {
                                        act = 1;
                                    }
                                });
                            }
                        });
                    });

                    let body_rect = Rect::from_min_max(
                        Pos2::new(full.left() + 18.0, full.top() + 32.0),
                        Pos2::new(full.right() - 18.0, full.bottom() - 12.0),
                    );

                    ui.scope_builder(UiBuilder::new().max_rect(body_rect), |ui| {
                        ui.set_clip_rect(body_rect);
                        if track.is_none() {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Belum ada lagu yang diputar").size(13.0).color(Color32::from_white_alpha(180)));
                            });
                        } else if lines.is_empty() {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Lirik belum tersedia").size(13.0).color(Color32::from_white_alpha(180)));
                            });
                        } else if is_synced {
                            let active_idx = lines
                                .iter()
                                .enumerate()
                                .rev()
                                .find(|(_, l)| l.time_secs.map(|t| current_secs + 0.15 >= t).unwrap_or(false))
                                .map(|(i, _)| i)
                                .unwrap_or(0);

                            let extra_ctx = ((body_rect.height() - 95.0) / 52.0).floor().clamp(0.0, 2.0) as isize;
                            let radius = 1 + extra_ctx;
                            let start_i = (active_idx as isize - radius).max(0) as usize;
                            let end_i = ((active_idx as isize + radius) as usize).min(lines.len().saturating_sub(1));
                            let est_lines = (end_i - start_i + 1) as f32;
                            let est_h = (est_lines * 24.0 + 6.0).min(body_rect.height());

                            ui.vertical_centered(|ui| {
                                ui.add_space(((body_rect.height() - est_h) * 0.5).max(0.0));
                                for i in start_i..=end_i {
                                    let txt = if lines[i].text.is_empty() {
                                        "•  •  •"
                                    } else {
                                        lines[i].text.as_str()
                                    };
                                    let is_cur = i == active_idx;
                                    let dist = (i as isize - active_idx as isize).abs();
                                    let (sz, alpha, bold) = if is_cur {
                                        (17.5, 255, true)
                                    } else if dist == 1 {
                                        (13.0, if i < active_idx { 115 } else { 170 }, false)
                                    } else {
                                        (11.5, 85, false)
                                    };
                                    let mut rt = RichText::new(txt).size(sz).color(Color32::from_white_alpha(alpha));
                                    if bold {
                                        rt = rt.strong();
                                    }
                                    ui.add(egui::Label::new(rt).wrap());
                                    if is_cur && !lines[i].text.is_empty() {
                                        if let Some(t1) = fl_tr1.get(i).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                            ui.add(egui::Label::new(RichText::new(t1).size(12.5).color(Color32::from_white_alpha(205))).wrap());
                                        }
                                        if let Some(t2) = fl_tr2.get(i).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                                            ui.add(egui::Label::new(RichText::new(t2).size(12.0).color(Color32::from_white_alpha(175))).wrap());
                                        }
                                    }
                                    if i < end_i {
                                        ui.add_space(4.0);
                                    }
                                }
                            });
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("fl_plain_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        for line in &lines {
                                            let txt = if line.text.is_empty() { " " } else { line.text.as_str() };
                                            ui.label(RichText::new(txt).size(13.5).color(Color32::from_white_alpha(230)));
                                            ui.add_space(4.0);
                                        }
                                    });
                                });
                        }
                    });

                    if !on_edge {
                        let drag_top = Rect::from_min_max(
                            full.left_top() + Vec2::new(6.0, 6.0),
                            Pos2::new((full.right() - 102.0).max(full.left() + 60.0), full.top() + 32.0),
                        );
                        let dt_resp = ui.interact(drag_top, ui.scope_id().with("fl_drag_top"), egui::Sense::drag());
                        if dt_resp.drag_started() {
                            vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                        if is_synced || lines.is_empty() || track.is_none() {
                            let db_resp = ui.interact(body_rect, ui.scope_id().with("fl_drag_body"), egui::Sense::drag());
                            if db_resp.drag_started() {
                                vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                        }
                    }
                });
        });

        if let Some(sz) = next_fl_size {
            self.fl_win_size = sz;
        }
        if let Some(ps) = next_fl_pos {
            self.fl_win_pos = Some(ps);
        }

        let pctx = ui.ctx().clone();
        if close_req || act == 4 {
            self.floating_lyrics = false;
        } else if act == 1 {
            self.prev_track(&pctx);
        } else if act == 2 {
            self.toggle_play_pause(&pctx);
        } else if act == 3 {
            self.next_track(&pctx);
        }
    }
}