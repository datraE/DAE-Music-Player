use super::*;

const ACCENT_SOFT: Color32 = Color32::from_rgb(218, 174, 122);

pub(crate) fn format_num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub(crate) fn draw_icon_sparkle(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    let pts = [
        c + Vec2::new(0.0, -r),
        c + Vec2::new(r * 0.28, -r * 0.28),
        c + Vec2::new(r, 0.0),
        c + Vec2::new(r * 0.28, r * 0.28),
        c + Vec2::new(0.0, r),
        c + Vec2::new(-r * 0.28, r * 0.28),
        c + Vec2::new(-r, 0.0),
        c + Vec2::new(-r * 0.28, -r * 0.28),
    ];
    p.add(Shape::convex_polygon(pts.to_vec(), col, Stroke::NONE));
}

impl SpatialPlayerApp {
    pub(crate) fn open_wrapped(&mut self) {
        self.wrapped_events = wrapped::load_all_events();
        let (cur_yr, _, _) = wrapped::release_status_now();
        self.wrapped_year = cur_yr;
        self.wrapped_stats = Some(wrapped::compute_for_year(&self.wrapped_events, cur_yr));
        self.wrapped_slide = 0;
        self.wrapped_open = true;
        self.show_add_menu = false;
        if !self.google_refresh_token.is_empty() {
            self.trigger_drive_sync(false);
        }
    }

    pub(crate) fn find_wrapped_cover(
        &mut self,
        ctx: &egui::Context,
        title: &str,
        artist: &str,
        budget: &mut usize,
    ) -> Option<egui::TextureHandle> {
        let path = self
            .tracks
            .iter()
            .find(|t| {
                t.title.eq_ignore_ascii_case(title)
                    && (artist.is_empty() || t.artist.eq_ignore_ascii_case(artist))
            })
            .or_else(|| self.tracks.iter().find(|t| t.title.eq_ignore_ascii_case(title)))
            .map(|t| t.path.clone())?;
        self.get_or_load_thumb(ctx, &path, budget)
    }

    pub(crate) fn find_artist_cover(
        &mut self,
        ctx: &egui::Context,
        artist: &str,
        stats: &wrapped::WrappedStats,
        budget: &mut usize,
    ) -> Option<egui::TextureHandle> {
        let art_p = scraper::artist_avatar_path(artist);
        if art_p.exists() {
            if let Some(cached) = self.thumb_cache.get(&art_p) {
                if cached.is_some() {
                    return cached.clone();
                }
            } else if *budget > 0 {
                *budget -= 1;
                let loaded = fs::read(&art_p)
                    .ok()
                    .and_then(|b| image::load_from_memory(&b).ok())
                    .map(|img| {
                        let th = img.thumbnail(240, 240).to_rgba8();
                        let cimg = egui::ColorImage::from_rgba_unmultiplied(
                            [th.width() as usize, th.height() as usize],
                            &th,
                        );
                        ctx.load_texture(format!("art_{}", art_p.display()), cimg, egui::TextureOptions::LINEAR)
                    });
                self.thumb_cache.insert(art_p, loaded.clone());
                if loaded.is_some() {
                    return loaded;
                }
            }
        }
        if let Some(tr) = stats.top_tracks.iter().find(|t| t.artist.eq_ignore_ascii_case(artist)) {
            if let Some(tex) = self.find_wrapped_cover(ctx, &tr.title, artist, budget) {
                return Some(tex);
            }
        }
        let path = self
            .tracks
            .iter()
            .find(|t| t.artist.eq_ignore_ascii_case(artist))
            .map(|t| t.path.clone())?;
        self.get_or_load_thumb(ctx, &path, budget)
    }

    pub(crate) fn render_wrapped_modal(&mut self, ui: &mut egui::Ui, zone_rect: Rect) {
        let ctx = ui.ctx().clone();
        let anim = ctx.animate_bool_with_time(
            ui.scope_id().with("wrapped_modal_anim"),
            self.wrapped_open,
            0.25,
        );
        if !self.wrapped_open && anim <= 0.01 {
            return;
        }

        let ease = 0.5 - 0.5 * (anim * std::f32::consts::PI).cos();
        let mw = (zone_rect.width() - 16.0).clamp(620.0, 1140.0) * (0.96 + 0.04 * ease);
        let mh = (zone_rect.height() - 14.0).clamp(430.0, 660.0) * (0.96 + 0.04 * ease);
        let m_pos = Pos2::new(
            zone_rect.center().x - mw * 0.5,
            zone_rect.center().y - mh * 0.5 + (1.0 - ease) * 14.0,
        );

        let (cur_yr, is_dec, days_left) = wrapped::release_status_now();
        let prev_years = wrapped::previous_wrapped_years(&self.wrapped_events, cur_yr);
        let stats = self
            .wrapped_stats
            .clone()
            .unwrap_or_else(|| wrapped::compute_for_year(&self.wrapped_events, self.wrapped_year));

        let mut thumb_budget = 16usize;
        let top_song_cov = stats
            .top_tracks
            .first()
            .and_then(|t| self.find_wrapped_cover(&ctx, &t.title, &t.artist, &mut thumb_budget));
        let mut art_covs: Vec<Option<egui::TextureHandle>> = Vec::with_capacity(stats.top_artists.len());
        for art in &stats.top_artists {
            art_covs.push(self.find_artist_cover(&ctx, &art.artist, &stats, &mut thumb_budget));
        }

        let mut track_covs: Vec<Option<egui::TextureHandle>> = Vec::with_capacity(stats.top_tracks.len());
        for tr in &stats.top_tracks {
            track_covs.push(self.find_wrapped_cover(&ctx, &tr.title, &tr.artist, &mut thumb_budget));
        }

        let can_view_cards = is_dec || self.wrapped_preview_unlock || self.wrapped_year < cur_yr;

        let mut close_now = false;
        let mut clicked_outside = false;
        let mut modal_rect = Rect::NOTHING;
        let mut switch_year: Option<i32> = None;
        let mut next_slide: Option<u8> = None;
        let mut toggle_preview = false;
        let mut card4_capture_rect: Option<Rect> = None;
        let mut ask_save_png = false;

        egui::Area::new(ui.scope_id().with("wrapped_modal_area"))
            .order(egui::Order::Foreground)
            .fixed_pos(m_pos)
            .show(&ctx, |ui| {
                ui.set_opacity(ease);
                let (m_rect, _) = ui.allocate_exact_size(Vec2::new(mw, mh), egui::Sense::click());
                modal_rect = m_rect;

                let mut sh = ui.painter().clone();
                sh.set_opacity(ease);
                paint_3d_shadow(&sh, m_rect, 14, 22.0 * ease);

                let mp = ui.painter_at(m_rect);
                let base = self.active_bg_color;
                mp.rect_filled(m_rect, CornerRadius::same(14), Color32::from_rgb(16, 18, 24));
                if let Some(btex) = &self.backdrop_tex {
                    let uv = calc_cover_uv(btex.size_vec2(), m_rect.size(), Vec2::ZERO);
                    mp.image(btex.id(), m_rect, uv, Color32::from_white_alpha(52));
                }
                let bg_tl = lerp_color(base, Color32::from_rgb(22, 25, 36), 0.55);
                let bg_tr = lerp_color(base, Color32::from_rgb(30, 28, 40), 0.65);
                paint_gradient_rect(
                    &mp,
                    m_rect,
                    Color32::from_rgba_unmultiplied(bg_tl.r(), bg_tl.g(), bg_tl.b(), 215),
                    Color32::from_rgba_unmultiplied(bg_tr.r(), bg_tr.g(), bg_tr.b(), 220),
                    Color32::from_rgba_unmultiplied(14, 15, 21, 242),
                    Color32::from_rgba_unmultiplied(18, 20, 28, 232),
                );
                mp.circle_filled(m_rect.right_top() + Vec2::new(-80.0, 40.0), 150.0, Color32::from_rgba_unmultiplied(ACCENT_SOFT.r(), ACCENT_SOFT.g(), ACCENT_SOFT.b(), 14));
                ui.painter().rect_stroke(
                    m_rect,
                    CornerRadius::same(14),
                    Stroke::new(1.0, Color32::from_white_alpha(36)),
                    egui::StrokeKind::Inside,
                );

                ui.scope_builder(UiBuilder::new().max_rect(m_rect.shrink(16.0)), |ui| {

                    // Header
                    ui.horizontal(|ui| {
                        let (sp_r, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                        draw_icon_sparkle(ui.painter(), sp_r.center(), 8.5, ACCENT_WARM);
                        ui.label(
                            RichText::new(format!("DAE WRAPPED {}", self.wrapped_year))
                                .size(16.0)
                                .strong()
                                .color(Color32::WHITE),
                        );

                        if !prev_years.is_empty() {
                            ui.add_space(10.0);
                            for yr in std::iter::once(cur_yr).chain(prev_years.iter().copied()).take(4) {
                                let sel = self.wrapped_year == yr;
                                let b = egui::Button::new(
                                    RichText::new(format!("{}", yr)).size(11.0).color(if sel { Color32::BLACK } else { Color32::WHITE }),
                                )
                                .fill(if sel { ACCENT_WARM } else { Color32::from_white_alpha(26) })
                                .corner_radius(CornerRadius::same(11));
                                if ui.add_sized([48.0, 22.0], b).clicked() {
                                    switch_year = Some(yr);
                                }
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (xr, xresp) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                            let xc = if xresp.hovered() { Color32::WHITE } else { Color32::from_white_alpha(170) };
                            ui.painter().line_segment([xr.center() + Vec2::new(-4.5, -4.5), xr.center() + Vec2::new(4.5, 4.5)], Stroke::new(1.5, xc));
                            ui.painter().line_segment([xr.center() + Vec2::new(4.5, -4.5), xr.center() + Vec2::new(-4.5, 4.5)], Stroke::new(1.5, xc));
                            if xresp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
                            if xresp.clicked() { close_now = true; }

                            if can_view_cards && stats.total_plays > 0 {
                                ui.add_space(8.0);
                                for s_idx in (0..4u8).rev() {
                                    let active = self.wrapped_slide == s_idx;
                                    let (dr, dresp) = ui.allocate_exact_size(Vec2::new(if active { 26.0 } else { 18.0 }, 18.0), egui::Sense::click());
                                    let col = if active { ACCENT_WARM } else if dresp.hovered() { Color32::from_white_alpha(140) } else { Color32::from_white_alpha(55) };
                                    let pill = Rect::from_center_size(dr.center(), Vec2::new(if active { 22.0 } else { 8.0 }, 7.0));
                                    ui.painter().rect_filled(pill, CornerRadius::same(4), col);
                                    if dresp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
                                    if dresp.clicked() { next_slide = Some(s_idx); }
                                }
                            }
                        });
                    });

                    ui.add_space(10.0);

                    if !can_view_cards {
                        ui.centered_and_justified(|ui| {
                            ui.vertical_centered(|ui| {
                                ui.add_space((mh * 0.14).max(20.0));
                                let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(46.0), egui::Sense::hover());
                                ui.painter().circle_filled(ic_r.center(), 22.0, Color32::from_rgba_unmultiplied(ACCENT_WARM.r(), ACCENT_WARM.g(), ACCENT_WARM.b(), 36));
                                draw_icon_sparkle(ui.painter(), ic_r.center(), 14.0, ACCENT_WARM);
                                ui.add_space(12.0);
                                ui.label(RichText::new(format!("{} Hari Lagi Menuju DAE Wrapped {}", days_left, cur_yr)).size(24.0).strong().color(Color32::WHITE));
                                ui.add_space(6.0);
                                ui.label(RichText::new("Terbuka setiap 1 – 31 Desember. Terus dengarkan lagu favoritmu minimal 30 detik!").size(12.5).color(Color32::from_white_alpha(185)));
                                ui.add_space(16.0);
                                egui::Frame::new()
                                    .fill(Color32::from_white_alpha(18))
                                    .corner_radius(CornerRadius::same(16))
                                    .stroke(Stroke::new(1.0, Color32::from_white_alpha(32)))
                                    .inner_margin(Margin::symmetric(18, 10))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "Tercatat sementara:  {} putar  •  {} menit  •  {} lagu unik",
                                                format_num(stats.total_plays as u64),
                                                format_num(stats.total_secs / 60),
                                                format_num(stats.unique_tracks as u64)
                                            ))
                                            .size(12.5)
                                            .color(ACCENT_WARM),
                                        );
                                    });
                                #[cfg(debug_assertions)]
                                {
                                    ui.add_space(16.0);
                                    let pb = egui::Button::new(RichText::new("Pratinjau 4 Kartu (Mode Dev)").size(11.5).color(Color32::WHITE))
                                        .fill(Color32::from_white_alpha(28))
                                        .corner_radius(CornerRadius::same(14));
                                    if ui.add_sized([196.0, 28.0], pb).clicked() {
                                        toggle_preview = true;
                                    }
                                }
                            });
                        });
                        return;
                    }

                    if stats.total_plays == 0 {
                        ui.centered_and_justified(|ui| {
                            ui.vertical_centered(|ui| {
                                ui.add_space((mh * 0.22).max(24.0));
                                ui.label(RichText::new(format!("Belum ada riwayat putar di tahun {}", stats.year)).size(18.0).strong().color(Color32::WHITE));
                                ui.add_space(6.0);
                                ui.label(RichText::new("Putar lagu minimal 30 detik tanpa skip untuk mulai mengisi Wrapped-mu.").size(12.5).color(Color32::from_white_alpha(175)));
                            });
                        });
                        return;
                    }

                    let body_h = (ui.available_height() - 40.0).max(240.0);
                    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), body_h), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        match self.wrapped_slide {
                            0 => {
                                let cols_h = (body_h - 56.0).max(190.0);
                                let full_w = ui.available_width();
                                let left_w = (full_w * 0.37).clamp(210.0, 360.0);
                                let right_w = (full_w - left_w - 16.0).max(260.0);

                                ui.horizontal_top(|ui| {
                                    // KIRI: Top 5 Artis (Top #1 lebih besar)
                                    ui.allocate_ui_with_layout(Vec2::new(left_w, cols_h), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                        ui.label(RichText::new("TOP 5 ARTIS").size(11.0).strong().color(Color32::from_white_alpha(150)));
                                        ui.add_space(6.0);
                                        let hero_h = (cols_h * 0.24).clamp(66.0, 82.0);
                                        if let Some(a1) = stats.top_artists.first() {
                                            let (hr, _) = ui.allocate_exact_size(Vec2::new(left_w, hero_h), egui::Sense::hover());
                                            paint_3d_shadow(ui.painter(), hr, 12, 6.0);
                                            ui.painter().rect_filled(hr, CornerRadius::same(12), Color32::from_white_alpha(18));
                                            ui.painter().rect_stroke(hr, CornerRadius::same(12), Stroke::new(1.0, Color32::from_white_alpha(48)), egui::StrokeKind::Inside);
                                            {
                                                let mut ch = ui.new_child(UiBuilder::new().max_rect(hr.shrink2(Vec2::new(12.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                                                let ui = &mut ch;
                                                let csz = Vec2::splat((hero_h - 18.0).clamp(44.0, 56.0));
                                                let rad = (csz.x * 0.5).round() as u8;
                                                if let Some(Some(tex)) = art_covs.first() {
                                                    let (ar, _) = ui.allocate_exact_size(csz, egui::Sense::hover());
                                                    let uv = calc_cover_uv(tex.size_vec2(), csz, Vec2::ZERO);
                                                    ui.put(ar, egui::Image::new((tex.id(), csz)).uv(uv).corner_radius(CornerRadius::same(rad)));
                                                    ui.painter().circle_stroke(ar.center(), csz.x * 0.5, Stroke::new(1.4, ACCENT_SOFT));
                                                } else {
                                                    draw_thumb_3d(ui, None, &a1.artist, csz, rad);
                                                }
                                                ui.add_space(10.0);
                                                ui.vertical(|ui| {
                                                    ui.label(RichText::new("#1 ARTIS TERATAS").size(9.5).strong().color(ACCENT_SOFT));
                                                    ui.add(egui::Label::new(RichText::new(&a1.artist).size(16.0).strong().color(Color32::WHITE)).truncate());
                                                    ui.label(RichText::new(format!("{}x putar  •  {} menit", a1.plays, (a1.total_secs / 60).max(1))).size(11.0).color(Color32::from_white_alpha(185)));
                                                });
                                            }
                                        }
                                        ui.add_space(8.0);
                                        let row_h = ((cols_h - hero_h - 46.0) / 4.0).clamp(36.0, 52.0);
                                        for (i, art) in stats.top_artists.iter().enumerate().skip(1) {
                                            let (rr, _) = ui.allocate_exact_size(Vec2::new(left_w, row_h), egui::Sense::hover());
                                            ui.painter().rect_filled(rr, CornerRadius::same(9), Color32::from_white_alpha(11));
                                            ui.painter().rect_stroke(rr, CornerRadius::same(9), Stroke::new(0.8, Color32::from_white_alpha(20)), egui::StrokeKind::Inside);
                                            {
                                                let mut cr = ui.new_child(UiBuilder::new().max_rect(rr.shrink2(Vec2::new(10.0, 4.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                                                let ui = &mut cr;
                                                ui.label(RichText::new(format!("#{}", i + 1)).size(12.0).strong().color(Color32::from_white_alpha(165)));
                                                ui.add_space(6.0);
                                                let pps = Vec2::splat((row_h - 14.0).clamp(24.0, 32.0));
                                                let ppr = (pps.x * 0.5).round() as u8;
                                                if let Some(Some(tex)) = art_covs.get(i) {
                                                    let uv = calc_cover_uv(tex.size_vec2(), pps, Vec2::ZERO);
                                                    ui.add(egui::Image::new((tex.id(), pps)).uv(uv).corner_radius(CornerRadius::same(ppr)));
                                                } else {
                                                    let (cr_av, _) = ui.allocate_exact_size(pps, egui::Sense::hover());
                                                    ui.painter().circle_filled(cr_av.center(), pps.x * 0.5, Color32::from_white_alpha(28));
                                                    let ch = art.artist.chars().next().unwrap_or('A').to_uppercase().to_string();
                                                    ui.painter().text(cr_av.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::proportional(11.0), Color32::WHITE);
                                                }
                                                ui.add_space(8.0);
                                                ui.add(egui::Label::new(RichText::new(&art.artist).size(13.0).strong().color(Color32::WHITE)).truncate());
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(RichText::new(format!("{}x", art.plays)).size(11.5).color(Color32::from_white_alpha(165)));
                                                });
                                            }
                                            ui.add_space(5.0);
                                        }
                                        if stats.top_artists.len() < 5 {
                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new("Putar lebih banyak artis berbeda untuk melengkapi Top 5.")
                                                    .size(11.0)
                                                    .color(Color32::from_white_alpha(110)),
                                            );
                                        }
                                    });

                                    ui.add_space(16.0);

                                    // KANAN: Top 10 Lagu (Lebih besar & lega)
                                    ui.allocate_ui_with_layout(Vec2::new(right_w, cols_h), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                        ui.label(RichText::new("TOP 10 LAGU").size(11.0).strong().color(Color32::from_white_alpha(150)));
                                        ui.add_space(6.0);
                                        egui::Frame::new()
                                            .fill(Color32::from_black_alpha(62))
                                            .corner_radius(CornerRadius::same(12))
                                            .stroke(Stroke::new(1.0, Color32::from_white_alpha(22)))
                                            .inner_margin(Margin::symmetric(12, 8))
                                            .show(ui, |ui| {
                                                ui.set_min_size(Vec2::new(right_w - 26.0, (cols_h - 36.0).max(140.0)));
                                                egui::ScrollArea::vertical().id_salt("wr_top10_scroll").auto_shrink([false, false]).show(ui, |ui| {
                                                    for (i, tr) in stats.top_tracks.iter().enumerate() {
                                                        let r_h = ((cols_h - 46.0) / 10.0).clamp(30.0, 38.0);
                                                        let (rr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), r_h), egui::Sense::hover());
                                                        if i == 0 {
                                                            ui.painter().rect_filled(rr, CornerRadius::same(7), Color32::from_white_alpha(18));
                                                        }
                                                        {
                                                            let mut cr = ui.new_child(UiBuilder::new().max_rect(rr.shrink2(Vec2::new(6.0, 2.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                                                            let ui = &mut cr;
                                                            ui.allocate_ui_with_layout(Vec2::new(24.0, r_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                                let rank_col = match i {
                                                                    0 => ACCENT_SOFT,
                                                                    1 => Color32::from_rgb(208, 214, 224),
                                                                    2 => Color32::from_rgb(198, 148, 114),
                                                                    _ => Color32::from_white_alpha(135),
                                                                };
                                                                ui.label(RichText::new(format!("{}.", i + 1)).size(12.5).strong().color(rank_col));
                                                            });
                                                            let csz = Vec2::splat((r_h - 6.0).clamp(22.0, 28.0));
                                                            if let Some(Some(tex)) = track_covs.get(i) {
                                                                let uv = calc_cover_uv(tex.size_vec2(), csz, Vec2::ZERO);
                                                                ui.add(egui::Image::new((tex.id(), csz)).uv(uv).corner_radius(CornerRadius::same(5)));
                                                            } else {
                                                                let (cr_cov, _) = ui.allocate_exact_size(csz, egui::Sense::hover());
                                                                ui.painter().rect_filled(cr_cov, CornerRadius::same(5), Color32::from_white_alpha(24));
                                                            }
                                                            ui.add_space(8.0);
                                                            let txt_w = (ui.available_width() - 48.0).max(110.0);
                                                            ui.allocate_ui_with_layout(Vec2::new(txt_w, r_h), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                                                ui.add(egui::Label::new(RichText::new(format!("{}  —  {}", tr.title, tr.artist)).size(12.5).strong().color(Color32::WHITE)).truncate());
                                                            });
                                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                ui.label(RichText::new(format!("{}x", tr.plays)).size(12.0).color(if i == 0 { ACCENT_SOFT } else { Color32::from_white_alpha(165) }));
                                                            });
                                                        }
                                                    }
                                                });
                                            });
                                    });
                                });

                                // BAWAH TENGAH: Total Menit (Tepat di tengah, kalem & bersih)
                                ui.add_space(8.0);
                                let tot_mins = stats.total_secs / 60;
                                let hrs = tot_mins / 60;
                                let rem_m = tot_mins % 60;
                                ui.vertical_centered(|ui| {
                                    let pill_w = (full_w * 0.54).clamp(300.0, 480.0);
                                    let (pr, _) = ui.allocate_exact_size(Vec2::new(pill_w, 46.0), egui::Sense::hover());
                                    ui.painter().rect_filled(pr, CornerRadius::same(14), Color32::from_white_alpha(15));
                                    ui.painter().rect_stroke(pr, CornerRadius::same(14), Stroke::new(1.0, Color32::from_white_alpha(30)), egui::StrokeKind::Inside);
                                    ui.painter().text(
                                        Pos2::new(pr.center().x, pr.center().y - 8.0),
                                        egui::Align2::CENTER_CENTER,
                                        format!("{} MENIT MENDENGARKAN", format_num(tot_mins)),
                                        egui::FontId::proportional(15.5),
                                        Color32::WHITE,
                                    );
                                    ui.painter().text(
                                        Pos2::new(pr.center().x, pr.center().y + 10.0),
                                        egui::Align2::CENTER_CENTER,
                                        format!("Setara {} jam {} menit  •  {} kali putar", hrs, rem_m, format_num(stats.total_plays as u64)),
                                        egui::FontId::proportional(11.0),
                                        ACCENT_SOFT,
                                    );
                                });
                            }
                            1 => {
                                let full_w = ui.available_width();
                                let top_h = (body_h * 0.36).clamp(108.0, 140.0);
                                let bot_h = (body_h - top_h - 14.0).max(150.0);

                                // ATAS: Jam Favorit & Persona + Kurva 24 Jam
                                let (tr, _) = ui.allocate_exact_size(Vec2::new(full_w, top_h), egui::Sense::hover());
                                paint_3d_shadow(ui.painter(), tr, 12, 8.0);
                                ui.painter().rect_filled(tr, CornerRadius::same(12), Color32::from_white_alpha(16));
                                ui.painter().rect_stroke(tr, CornerRadius::same(12), Stroke::new(1.0, Color32::from_white_alpha(32)), egui::StrokeKind::Inside);

                                {
                                    let mut c_ui = ui.new_child(
                                        UiBuilder::new()
                                            .max_rect(tr.shrink(14.0))
                                            .layout(egui::Layout::top_down(egui::Align::LEFT)),
                                    );
                                    let ui = &mut c_ui;
                                    ui.horizontal(|ui| {
                                        let left_pw = (ui.available_width() * 0.50).max(200.0);
                                        ui.allocate_ui_with_layout(Vec2::new(left_pw, tr.height() - 28.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                            ui.label(RichText::new("JAM FAVORIT & GAYA MENDENGARKAN").size(10.5).strong().color(Color32::from_white_alpha(150)));
                                            ui.add_space(2.0);
                                            ui.label(RichText::new(stats.persona_title).size(22.0).strong().color(Color32::WHITE));
                                            ui.label(RichText::new(stats.persona_desc).size(11.5).color(Color32::from_white_alpha(185)));
                                            ui.add_space(4.0);
                                            ui.label(RichText::new(format!("Jam puncak: {:02}:00 – {:02}:59", stats.peak_hour, stats.peak_hour)).size(11.5).strong().color(ACCENT_SOFT));
                                        });
                                        ui.add_space(12.0);
                                        let chart_r = Rect::from_min_max(ui.cursor().left_top(), Pos2::new(tr.right() - 16.0, tr.bottom() - 10.0));
                                        let max_h = stats.hour_secs.iter().copied().max().unwrap_or(1).max(1);
                                        let gap = 3.0;
                                        let bw = ((chart_r.width() - gap * 23.0) / 24.0).max(4.0);
                                        let bar_bot = chart_r.bottom() - 18.0;
                                        let bar_max_h = (chart_r.height() - 26.0).max(24.0);
                                        for h in 0..24usize {
                                            let frac = stats.hour_secs[h] as f32 / max_h as f32;
                                            let bh = (frac * bar_max_h).max(4.0);
                                            let x = chart_r.left() + h as f32 * (bw + gap);
                                            let br = Rect::from_min_max(Pos2::new(x, bar_bot - bh), Pos2::new(x + bw, bar_bot));
                                            let col = if h == stats.peak_hour { ACCENT_SOFT } else { Color32::from_white_alpha(55) };
                                            ui.painter().rect_filled(br, CornerRadius::same(2), col);
                                            if matches!(h, 0 | 6 | 12 | 18 | 23) {
                                                ui.painter().text(Pos2::new(br.center().x, chart_r.bottom() - 2.0), egui::Align2::CENTER_BOTTOM, format!("{:02}", h), egui::FontId::proportional(9.5), Color32::from_white_alpha(145));
                                            }
                                        }
                                    });
                                }

                                ui.add_space(10.0);

                                // BAWAH: Grafik Hari Teraktif (Kiri) & Bulan Teraktif (Kanan)
                                let day_w = (full_w * 0.41).floor().max(210.0);
                                let mon_w = (full_w - day_w - 14.0).floor().max(240.0);
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 14.0;
                                    for (bw_box, title_box, peak_lbl, vals, labels, peak_i) in [
                                        (day_w, "HARI PALING AKTIF", format!("Puncak: {}", wrapped::WEEKDAY_NAMES[stats.peak_weekday]), stats.weekday_secs.as_slice(), wrapped::WEEKDAY_NAMES.as_slice(), stats.peak_weekday),
                                        (mon_w, "BULAN PALING AKTIF", format!("Puncak: {}", wrapped::MONTH_NAMES[stats.peak_month]), stats.month_secs.as_slice(), wrapped::MONTH_NAMES.as_slice(), stats.peak_month),
                                    ] {
                                        let (br, _) = ui.allocate_exact_size(Vec2::new(bw_box, bot_h), egui::Sense::hover());
                                        ui.painter().rect_filled(br, CornerRadius::same(12), Color32::from_black_alpha(62));
                                        ui.painter().rect_stroke(br, CornerRadius::same(12), Stroke::new(1.0, Color32::from_white_alpha(24)), egui::StrokeKind::Inside);
                                        let inner = br.shrink(14.0);
                                        ui.painter().text(inner.left_top(), egui::Align2::LEFT_TOP, title_box, egui::FontId::proportional(11.0), Color32::from_white_alpha(150));
                                        ui.painter().text(inner.right_top(), egui::Align2::RIGHT_TOP, peak_lbl, egui::FontId::proportional(11.0), ACCENT_SOFT);

                                        let area = Rect::from_min_max(Pos2::new(inner.left(), inner.top() + 26.0), inner.right_bottom());
                                        let b_bot = area.bottom() - 18.0;
                                        let b_max_h = (area.height() - 28.0).max(30.0);
                                        for g in [0.25_f32, 0.5, 0.75] {
                                            let gy = b_bot - b_max_h * g;
                                            ui.painter().line_segment([Pos2::new(area.left(), gy), Pos2::new(area.right(), gy)], Stroke::new(0.6, Color32::from_white_alpha(14)));
                                        }
                                        let max_v = vals.iter().copied().max().unwrap_or(1).max(1);
                                        let n = vals.len() as f32;
                                        let gap = 6.0;
                                        let col_w = ((area.width() - gap * (n - 1.0)) / n).max(8.0);
                                        for (i, &v) in vals.iter().enumerate() {
                                            let frac = v as f32 / max_v as f32;
                                            let bh = (frac * b_max_h).max(5.0);
                                            let x = area.left() + i as f32 * (col_w + gap);
                                            let bar = Rect::from_min_max(Pos2::new(x, b_bot - bh), Pos2::new(x + col_w, b_bot));
                                            let is_p = i == peak_i;
                                            if is_p && bh > 8.0 {
                                                ui.painter().rect_filled(bar.expand(2.0), CornerRadius::same(4), Color32::from_rgba_unmultiplied(ACCENT_SOFT.r(), ACCENT_SOFT.g(), ACCENT_SOFT.b(), 28));
                                            }
                                            let top_c = if is_p { ACCENT_SOFT } else { Color32::from_white_alpha(95) };
                                            let bot_c = if is_p { lerp_color(ACCENT_SOFT, Color32::BLACK, 0.45) } else { Color32::from_white_alpha(28) };
                                            paint_gradient_rect(ui.painter(), bar, top_c, top_c, bot_c, bot_c);
                                            ui.painter().text(
                                                Pos2::new(bar.center().x, area.bottom() - 2.0),
                                                egui::Align2::CENTER_BOTTOM,
                                                labels[i],
                                                egui::FontId::proportional(10.0),
                                                if is_p { ACCENT_SOFT } else { Color32::from_white_alpha(150) },
                                            );
                                        }
                                    }
                                });
                            }
                            2 => {
                                let full_w = ui.available_width();
                                let cards_h = (body_h - 56.0).max(200.0);
                                let cw = ((full_w - 28.0) / 3.0).floor().max(160.0);

                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 14.0;

                                    // Kartu 3A: Lagu Unik + Rasio Eksplorasi Koleksi
                                    let (r1, _) = ui.allocate_exact_size(Vec2::new(cw, cards_h), egui::Sense::hover());
                                    paint_3d_shadow(ui.painter(), r1, 12, 6.0);
                                    ui.painter().rect_filled(r1, CornerRadius::same(12), Color32::from_black_alpha(62));
                                    ui.painter().rect_stroke(r1, CornerRadius::same(12), Stroke::new(1.0, Color32::from_white_alpha(24)), egui::StrokeKind::Inside);
                                    {
                                        let mut c1 = ui.new_child(UiBuilder::new().max_rect(r1.shrink(16.0)).layout(egui::Layout::top_down(egui::Align::LEFT)));
                                        let ui = &mut c1;
                                        ui.set_clip_rect(r1);
                                        ui.label(RichText::new("LAGU UNIK").size(11.0).strong().color(Color32::from_white_alpha(150)));
                                        ui.add_space(12.0);
                                        ui.label(RichText::new(format_num(stats.unique_tracks as u64)).size(42.0).strong().color(Color32::WHITE));
                                        ui.label(RichText::new("Judul lagu berbeda diputar").size(12.0).color(Color32::from_white_alpha(190)));
                                        ui.add_space(14.0);
                                        let cov_pct = if self.tracks.is_empty() { 0.0 } else { (stats.unique_tracks as f32 / self.tracks.len() as f32).clamp(0.0, 1.0) };
                                        ui.label(RichText::new(format!("Menjelajahi {:.0}% dari koleksimu", cov_pct * 100.0)).size(11.0).color(ACCENT_SOFT));
                                        ui.add_space(5.0);
                                        let (bar_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
                                        ui.painter().rect_filled(bar_r, CornerRadius::same(3), Color32::from_white_alpha(22));
                                        ui.painter().rect_filled(Rect::from_min_size(bar_r.left_top(), Vec2::new((bar_r.width() * cov_pct).max(6.0), 6.0)), CornerRadius::same(3), ACCENT_SOFT);
                                        ui.add_space(14.0);
                                        ui.label(RichText::new(format!("• {} artis berbeda", stats.unique_artists)).size(11.5).color(Color32::from_white_alpha(165)));
                                        ui.label(RichText::new(format!("• {} total pemutaran", format_num(stats.total_plays as u64))).size(11.5).color(Color32::from_white_alpha(165)));
                                    }

                                    // Kartu 3B: Koleksi Musik + Pill Badges
                                    let (r2, _) = ui.allocate_exact_size(Vec2::new(cw, cards_h), egui::Sense::hover());
                                    paint_3d_shadow(ui.painter(), r2, 12, 6.0);
                                    ui.painter().rect_filled(r2, CornerRadius::same(12), Color32::from_black_alpha(62));
                                    ui.painter().rect_stroke(r2, CornerRadius::same(12), Stroke::new(1.0, Color32::from_white_alpha(24)), egui::StrokeKind::Inside);
                                    {
                                        let mut c2 = ui.new_child(UiBuilder::new().max_rect(r2.shrink(16.0)).layout(egui::Layout::top_down(egui::Align::LEFT)));
                                        let ui = &mut c2;
                                        ui.set_clip_rect(r2);
                                        ui.label(RichText::new("KOLEKSI MUSIK").size(11.0).strong().color(Color32::from_white_alpha(150)));
                                        ui.add_space(12.0);
                                        ui.label(RichText::new(format_num(self.tracks.len() as u64)).size(42.0).strong().color(Color32::WHITE));
                                        ui.label(RichText::new("Lagu tersimpan di perpustakaan").size(12.0).color(Color32::from_white_alpha(190)));
                                        ui.add_space(16.0);
                                        for (lbl, val) in [
                                            ("Lagu Favorit", format!("{} lagu", self.favorites.len())),
                                            ("Playlist Pribadi", format!("{} daftar", self.playlists.len())),
                                        ] {
                                            let (pr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), egui::Sense::hover());
                                            ui.painter().rect_filled(pr, CornerRadius::same(8), Color32::from_white_alpha(12));
                                            ui.painter().text(Pos2::new(pr.left() + 10.0, pr.center().y), egui::Align2::LEFT_CENTER, lbl, egui::FontId::proportional(11.5), Color32::from_white_alpha(165));
                                            ui.painter().text(Pos2::new(pr.right() - 10.0, pr.center().y), egui::Align2::RIGHT_CENTER, val, egui::FontId::proportional(11.5), Color32::WHITE);
                                            ui.add_space(6.0);
                                        }
                                    }

                                    // Kartu 3C: Gaya Audio & Kurva DSP Sleek
                                    let (r3, _) = ui.allocate_exact_size(Vec2::new(cw, cards_h), egui::Sense::hover());
                                    paint_3d_shadow(ui.painter(), r3, 12, 6.0);
                                    ui.painter().rect_filled(r3, CornerRadius::same(12), Color32::from_white_alpha(14));
                                    ui.painter().rect_stroke(r3, CornerRadius::same(12), Stroke::new(1.0, Color32::from_white_alpha(38)), egui::StrokeKind::Inside);
                                    {
                                        let mut c3 = ui.new_child(UiBuilder::new().max_rect(r3.shrink(16.0)).layout(egui::Layout::top_down(egui::Align::LEFT)));
                                        let ui = &mut c3;
                                        ui.set_clip_rect(r3);
                                        ui.label(RichText::new("GAYA AUDIO (DSP)").size(11.0).strong().color(Color32::from_white_alpha(150)));
                                        ui.add_space(10.0);
                                        let preset_txt = if self.eq_enabled { self.active_preset } else { "Bypass (Mati)" };
                                        ui.label(RichText::new(preset_txt).size(26.0).strong().color(ACCENT_SOFT));
                                        ui.label(RichText::new(format!("Bass {:+.1} dB  •  Treble {:+.1} dB", self.bass_db, self.treble_db)).size(11.5).color(Color32::from_white_alpha(180)));
                                        ui.add_space(14.0);
                                        let eq_r = Rect::from_min_max(ui.cursor().left_top(), Pos2::new(r3.right() - 18.0, r3.bottom() - 18.0));
                                        let eq_mid_y = eq_r.center().y;
                                        ui.painter().line_segment([Pos2::new(eq_r.left(), eq_mid_y), Pos2::new(eq_r.right(), eq_mid_y)], Stroke::new(0.8, Color32::from_white_alpha(28)));
                                        let step_x = eq_r.width() / 10.0;
                                        let mut pts = Vec::with_capacity(10);
                                        for i in 0..10usize {
                                            let cx = eq_r.left() + step_x * (i as f32 + 0.5);
                                            let norm = ((self.bands_db[i] + 12.0) / 24.0).clamp(0.05, 0.95);
                                            let cy = eq_r.bottom() - eq_r.height() * norm;
                                            ui.painter().line_segment([Pos2::new(cx, eq_r.top() + 4.0), Pos2::new(cx, eq_r.bottom() - 4.0)], Stroke::new(1.5, Color32::from_white_alpha(26)));
                                            pts.push(Pos2::new(cx, cy));
                                        }
                                        ui.painter().add(Shape::line(pts.clone(), Stroke::new(2.0, ACCENT_SOFT)));
                                        for pt in pts {
                                            ui.painter().circle_filled(pt, 4.0, ACCENT_SOFT);
                                            ui.painter().circle_filled(pt, 1.8, Color32::WHITE);
                                        }
                                    }
                                });

                                ui.add_space(12.0);
                                ui.vertical_centered(|ui| {
                                    let sync_info = if !self.account_email.is_empty() {
                                        format!("Sinkronisasi Google Drive aktif ({})  •  {} perangkat tercatat", self.account_email, stats.device_count.max(1))
                                    } else {
                                        format!("Mode Lokal  •  {} perangkat tercatat", stats.device_count.max(1))
                                    };
                                    let pill_w = (full_w * 0.78).clamp(320.0, 640.0);
                                    let (pr, _) = ui.allocate_exact_size(Vec2::new(pill_w, 38.0), egui::Sense::hover());
                                    ui.painter().rect_filled(pr, CornerRadius::same(14), Color32::from_white_alpha(14));
                                    ui.painter().rect_stroke(pr, CornerRadius::same(14), Stroke::new(1.0, Color32::from_white_alpha(26)), egui::StrokeKind::Inside);
                                    ui.painter().text(pr.center(), egui::Align2::CENTER_CENTER, sync_info, egui::FontId::proportional(11.5), Color32::from_white_alpha(210));
                                });
                            }
                            3 => {
                                let full_w = ui.available_width();
                                let card_w = (full_w * 0.68).clamp(430.0, 620.0);
                                let card_h = (body_h - 46.0).clamp(250.0, 340.0);
                                let tot_mins = stats.total_secs / 60;

                                ui.vertical_centered(|ui| {
                                    let (cr, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), egui::Sense::hover());
                                    card4_capture_rect = Some(cr);
                                    paint_3d_shadow(ui.painter(), cr, 14, 14.0);
                                    let cp = ui.painter_at(cr);
                                    cp.rect_filled(cr, CornerRadius::same(14), Color32::from_rgb(16, 18, 25));
                                    if let Some(btex) = &self.backdrop_tex {
                                        let uv = calc_cover_uv(btex.size_vec2(), cr.size(), Vec2::ZERO);
                                        cp.image(btex.id(), cr, uv, Color32::from_white_alpha(58));
                                    }
                                    let c_tl = lerp_color(self.active_bg_color, Color32::from_rgb(24, 28, 42), 0.50);
                                    paint_gradient_rect(&cp, cr, Color32::from_rgba_unmultiplied(c_tl.r(), c_tl.g(), c_tl.b(), 205), Color32::from_rgba_unmultiplied(28, 28, 38, 220), Color32::from_rgba_unmultiplied(14, 15, 20, 242), Color32::from_rgba_unmultiplied(18, 20, 28, 232));
                                    cp.rect_stroke(cr, CornerRadius::same(14), Stroke::new(1.1, Color32::from_white_alpha(48)), egui::StrokeKind::Inside);

                                    {
                                        let mut c_card = ui.new_child(UiBuilder::new().max_rect(cr.shrink(18.0)).layout(egui::Layout::top_down(egui::Align::LEFT)));
                                        let ui = &mut c_card;
                                        ui.set_clip_rect(cr);

                                        ui.horizontal(|ui| {
                                            let (sr, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                                            draw_icon_sparkle(ui.painter(), sr.center(), 7.5, ACCENT_SOFT);
                                            ui.label(RichText::new(format!("DAE WRAPPED {}", stats.year)).size(14.0).strong().color(Color32::WHITE));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let av_sz = Vec2::splat(28.0);
                                                if let Some(tex) = &self.profile_avatar {
                                                    let uv = calc_cover_uv(tex.size_vec2(), av_sz, Vec2::ZERO);
                                                    ui.add(egui::Image::new((tex.id(), av_sz)).uv(uv).corner_radius(CornerRadius::same(14)));
                                                } else {
                                                    let (ar, _) = ui.allocate_exact_size(av_sz, egui::Sense::hover());
                                                    ui.painter().circle_filled(ar.center(), 14.0, ACCENT_SOFT);
                                                    let ch = self.username.chars().next().unwrap_or('U').to_uppercase().to_string();
                                                    ui.painter().text(ar.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::proportional(12.0), Color32::BLACK);
                                                }
                                                ui.add_space(6.0);
                                                ui.label(RichText::new(self.username.trim()).size(12.5).strong().color(Color32::from_white_alpha(225)));
                                            });
                                        });

                                        ui.add_space(12.0);
                                        let mid_h = (card_h - 128.0).max(116.0);
                                        let half_w = ((cr.width() - 48.0) * 0.5).floor().max(160.0);
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = 12.0;

                                            // #1 Artis (Poster Card Centered)
                                            let (ar, _) = ui.allocate_exact_size(Vec2::new(half_w, mid_h), egui::Sense::hover());
                                            ui.painter().rect_filled(ar, CornerRadius::same(10), Color32::from_white_alpha(15));
                                            ui.painter().rect_stroke(ar, CornerRadius::same(10), Stroke::new(0.8, Color32::from_white_alpha(24)), egui::StrokeKind::Inside);
                                            {
                                                let mut c_ar = ui.new_child(UiBuilder::new().max_rect(ar.shrink(10.0)).layout(egui::Layout::top_down(egui::Align::Center)));
                                                let ui = &mut c_ar;
                                                ui.set_clip_rect(ar);
                                                ui.label(RichText::new("#1 ARTIS TERATAS").size(9.5).strong().color(ACCENT_SOFT));
                                                ui.add_space(6.0);
                                                let csz = Vec2::splat((mid_h - 72.0).clamp(44.0, 68.0));
                                                let rad = (csz.x * 0.5).round() as u8;
                                                if let Some(Some(tex)) = art_covs.first() {
                                                    let uv = calc_cover_uv(tex.size_vec2(), csz, Vec2::ZERO);
                                                    ui.add(egui::Image::new((tex.id(), csz)).uv(uv).corner_radius(CornerRadius::same(rad)));
                                                } else {
                                                    draw_thumb_3d(ui, None, stats.top_artists.first().map(|a| a.artist.as_str()).unwrap_or("A"), csz, rad);
                                                }
                                                ui.add_space(6.0);
                                                if let Some(a1) = stats.top_artists.first() {
                                                    ui.add(egui::Label::new(RichText::new(&a1.artist).size(14.5).strong().color(Color32::WHITE)).truncate());
                                                    ui.label(RichText::new(format!("{}x putar", a1.plays)).size(10.5).color(Color32::from_white_alpha(175)));
                                                }
                                            }

                                            // #1 Lagu (Poster Card Centered)
                                            let (tr, _) = ui.allocate_exact_size(Vec2::new(half_w, mid_h), egui::Sense::hover());
                                            ui.painter().rect_filled(tr, CornerRadius::same(10), Color32::from_white_alpha(15));
                                            ui.painter().rect_stroke(tr, CornerRadius::same(10), Stroke::new(0.8, Color32::from_white_alpha(24)), egui::StrokeKind::Inside);
                                            {
                                                let mut c_tr = ui.new_child(UiBuilder::new().max_rect(tr.shrink(10.0)).layout(egui::Layout::top_down(egui::Align::Center)));
                                                let ui = &mut c_tr;
                                                ui.set_clip_rect(tr);
                                                ui.label(RichText::new("#1 LAGU TERATAS").size(9.5).strong().color(ACCENT_SOFT));
                                                ui.add_space(6.0);
                                                let csz = Vec2::splat((mid_h - 72.0).clamp(44.0, 68.0));
                                                if let Some(tex) = &top_song_cov {
                                                    let uv = calc_cover_uv(tex.size_vec2(), csz, Vec2::ZERO);
                                                    ui.add(egui::Image::new((tex.id(), csz)).uv(uv).corner_radius(CornerRadius::same(8)));
                                                } else {
                                                    draw_thumb_3d(ui, None, stats.top_tracks.first().map(|t| t.title.as_str()).unwrap_or("M"), csz, 8);
                                                }
                                                ui.add_space(6.0);
                                                if let Some(t1) = stats.top_tracks.first() {
                                                    ui.add(egui::Label::new(RichText::new(&t1.title).size(14.5).strong().color(Color32::WHITE)).truncate());
                                                    ui.add(egui::Label::new(RichText::new(&t1.artist).size(10.5).color(Color32::from_white_alpha(175))).truncate());
                                                }
                                            }
                                        });

                                        ui.add_space(12.0);
                                        let (fr, _) = ui.allocate_exact_size(Vec2::new(cr.width() - 36.0, 42.0), egui::Sense::hover());
                                        ui.painter().rect_filled(fr, CornerRadius::same(10), Color32::from_black_alpha(78));
                                        ui.painter().text(
                                            fr.center(),
                                            egui::Align2::CENTER_CENTER,
                                            format!("{} MENIT  •  {} PUTAR  •  {} LAGU UNIK  •  {}", format_num(tot_mins), format_num(stats.total_plays as u64), stats.unique_tracks, stats.persona_title.to_uppercase()),
                                            egui::FontId::proportional(11.5),
                                            Color32::WHITE,
                                        );
                                    }
                                });

                                ui.add_space(10.0);
                                ui.vertical_centered(|ui| {
                                    let save_b = egui::Button::new(RichText::new("Simpan Gambar (.png)").size(12.0).strong().color(Color32::from_rgb(20, 22, 28)))
                                        .fill(Color32::from_white_alpha(238))
                                        .corner_radius(CornerRadius::same(14));
                                    if ui.add_sized([172.0, 28.0], save_b).clicked() {
                                        ask_save_png = true;
                                    }
                                });
                            }
                            _ => {}
                        }
                    });

                    ui.add_space(6.0);
                    // Navigasi Bawah (< Kartu >)
                    ui.horizontal(|ui| {
                        let prev_b = egui::Button::new(RichText::new("< Sebelumnya").size(11.5).color(Color32::WHITE))
                            .fill(Color32::from_white_alpha(if self.wrapped_slide > 0 { 26 } else { 10 }))
                            .corner_radius(CornerRadius::same(13));
                        if ui.add_sized([104.0, 26.0], prev_b).clicked() && self.wrapped_slide > 0 {
                            next_slide = Some(self.wrapped_slide - 1);
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let nxt_lbl = if self.wrapped_slide < 3 { "Berikutnya >" } else { "Tutup" };
                            let nxt_b = egui::Button::new(RichText::new(nxt_lbl).size(11.5).strong().color(Color32::from_rgb(20, 22, 28)))
                                .fill(Color32::from_white_alpha(232))
                                .corner_radius(CornerRadius::same(13));
                            if ui.add_sized([104.0, 26.0], nxt_b).clicked() {
                                if self.wrapped_slide < 3 {
                                    next_slide = Some(self.wrapped_slide + 1);
                                } else {
                                    close_now = true;
                                }
                            }
                        });
                    });
                });
            });

        if self.wrapped_open && ctx.input(|i| i.pointer.primary_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !modal_rect.contains(pos) {
                    clicked_outside = true;
                }
            }
        }
        if close_now || clicked_outside {
            self.wrapped_open = false;
        }
        if let Some(yr) = switch_year {
            self.wrapped_year = yr;
            self.wrapped_stats = Some(wrapped::compute_for_year(&self.wrapped_events, yr));
            self.wrapped_slide = 0;
        }
        if let Some(s) = next_slide {
            self.wrapped_slide = s;
        }
        if toggle_preview {
            self.wrapped_preview_unlock = true;
        }
        if ask_save_png {
            if let Some(save_path) = rfd::FileDialog::new()
                .set_file_name(format!("DAE_Wrapped_{}.png", stats.year))
                .add_filter("PNG Image", &["png"])
                .save_file()
            {
                self.wrapped_shot_pending = Some(save_path);
                ctx.request_repaint();
            }
        } else if let (Some(save_path), Some(cap_rect)) = (self.wrapped_shot_pending.take(), card4_capture_rect) {
            let ppp = ctx.pixels_per_point();
            let msg_arc = Arc::clone(&self.wrapped_shot_msg);
            let ctx_cb = ctx.clone();
            ctx.request_screenshot(move |img| {
                let max_w = (img.width() as f32 / ppp).max(4.0);
                let max_h = (img.height() as f32 / ppp).max(4.0);
                let safe_r = Rect::from_min_max(
                    Pos2::new(cap_rect.left().clamp(0.0, max_w - 2.0), cap_rect.top().clamp(0.0, max_h - 2.0)),
                    Pos2::new(cap_rect.right().clamp(2.0, max_w), cap_rect.bottom().clamp(2.0, max_h)),
                );
                let cropped = img.region(&safe_r, Some(ppp));
                let res = image::save_buffer(
                    &save_path,
                    cropped.as_raw(),
                    cropped.width() as u32,
                    cropped.height() as u32,
                    image::ColorType::Rgba8,
                );
                if let Ok(mut g) = msg_arc.lock() {
                    *g = Some(match res {
                        Ok(_) => "Kartu Wrapped disimpan ke PNG!".to_string(),
                        Err(e) => format!("Gagal simpan PNG: {}", e),
                    });
                }
                ctx_cb.request_repaint();
            });
        }
    }
}