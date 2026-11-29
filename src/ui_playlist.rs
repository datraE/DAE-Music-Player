use super::*;

impl SpatialPlayerApp {
    pub(crate) fn render_custom_playlists(&mut self, ui: &mut egui::Ui, content_rect: Rect) {
        let ctx = ui.ctx().clone();
        let pl_focus_id = ui.scope_id().with("pl_focus_req");
        let pl_draft_id = ui.scope_id().with("pl_draft_tracks");

        let mut pl_detail_open = self.pl_detail_open;
        let mut pl_creating = self.pl_creating;
        let mut pl_picking = self.pl_picking;
        let mut pl_focus_req = ctx.data_mut(|d| *d.get_temp_mut_or(pl_focus_id, false));
        let mut pl_draft_tracks: Vec<PathBuf> = ctx.data_mut(|d| d.get_temp::<Vec<PathBuf>>(pl_draft_id).unwrap_or_default());
        let mut thumb_budget = 1usize;

        if pl_creating {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Buat Playlist Baru").size(18.0).strong().color(text_ink()));
                ui.add_space(10.0);
                ui.label(RichText::new(format!("{} lagu dipilih", pl_draft_tracks.len())).size(11.5).color(ACCENT_WARM));
            });
            ui.add_space(12.0);

            egui::Frame::new()
                .fill(bg_card())
                .corner_radius(CornerRadius::same(10))
                .stroke(Stroke::new(1.0, border_line()))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.allocate_ui(Vec2::new(ui.available_width(), 32.0), |ui| {
                        ui.horizontal(|ui| {
                            let in_w = (ui.available_width() - 200.0).max(160.0);
                            let (in_rect, _) = ui.allocate_exact_size(Vec2::new(in_w, 30.0), egui::Sense::hover());
                            let in_id = ui.scope_id().with("new_pl_in");
                            let has_f = ctx.memory(|m| m.has_focus(in_id));
                            ui.painter().rect_filled(in_rect, CornerRadius::same(15), bg_input());
                            ui.painter().rect_stroke(
                                in_rect,
                                CornerRadius::same(15),
                                Stroke::new(1.0, if has_f { ACCENT_WARM } else { border_line() }),
                                egui::StrokeKind::Inside,
                            );
                            let t_rect = Rect::from_min_max(
                                Pos2::new(in_rect.left() + 14.0, in_rect.center().y - 8.0),
                                Pos2::new(in_rect.right() - 14.0, in_rect.center().y + 8.0),
                            );
                            ui.scope_builder(UiBuilder::new().max_rect(t_rect), |ui| {
                                let r = ui.add_sized(
                                    t_rect.size(),
                                    egui::TextEdit::singleline(&mut self.new_playlist_name)
                                        .id(in_id)
                                        .frame(egui::Frame::new())
                                        .font(egui::FontId::proportional(12.5))
                                        .hint_text(RichText::new("Ketik nama playlist...").size(12.5).color(text_muted())),
                                );
                                if pl_focus_req {
                                    r.request_focus();
                                    pl_focus_req = false;
                                }
                            });

                            ui.add_space(10.0);
                            let save_btn = egui::Button::new(RichText::new("Buat (Enter)").size(12.0).color(btn_primary_fg()))
                                .fill(btn_primary_bg())
                                .corner_radius(CornerRadius::same(15));
                            let mut do_create = ui.add_sized([96.0, 30.0], save_btn).clicked();

                            ui.add_space(6.0);
                            let cancel_btn = egui::Button::new(RichText::new("Batal (Esc)").size(12.0).color(text_muted()))
                                .fill(bg_pill())
                                .corner_radius(CornerRadius::same(15));
                            let mut do_cancel = ui.add_sized([82.0, 30.0], cancel_btn).clicked();

                            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                                do_cancel = true;
                            }
                            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                                do_create = true;
                            }

                            if do_cancel {
                                pl_creating = false;
                                self.new_playlist_name.clear();
                                pl_draft_tracks.clear();
                            } else if do_create {
                                let name = self.new_playlist_name.trim().to_string();
                                let final_name = if name.is_empty() {
                                    format!("Playlist {}", self.playlists.len() + 1)
                                } else {
                                    name
                                };
                                self.playlists.push((final_name, pl_draft_tracks.clone()));
                                self.selected_playlist = self.playlists.len() - 1;
                                self.new_playlist_name.clear();
                                pl_draft_tracks.clear();
                                pl_creating = false;
                                self.save_user_data();
                            }
                        });
                    });
                });

            ui.add_space(14.0);
            ui.label(RichText::new("Pilih lagu untuk langsung dimasukkan ke playlist ini:").size(12.5).color(text_muted()));
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("draft_pick_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let row_w = ui.available_width();
                    if self.tracks.is_empty() {
                        ui.add_space(18.0);
                        ui.label(RichText::new("Belum ada lagu di koleksi. Tambahkan lewat tombol + di kiri.").size(12.5).color(text_muted()));
                        return;
                    }

                    let scroll_clip = ui.clip_rect();
                    for ti in 0..self.tracks.len() {
                        let t = self.tracks[ti].clone();
                        let in_draft = pl_draft_tracks.contains(&t.path);
                        let thumb = self.get_or_load_thumb(&ctx, &t.path, &mut thumb_budget);
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(row_w, 52.0), egui::Sense::click());
                        if !r.intersects(scroll_clip) {
                            continue;
                        }
                        let row_anim = ctx.animate_bool_with_time(
                            ui.scope_id().with(("draft_pick_row", ti)),
                            in_draft,
                            0.18,
                        );
                        let row_ease = row_anim * row_anim * (3.0 - 2.0 * row_anim);

                        let rp = ui.painter();
                        if resp.hovered() && row_ease < 0.99 {
                            rp.rect_filled(
                                r,
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(bg_hover().r(), bg_hover().g(), bg_hover().b(), ((1.0 - row_ease) * 255.0) as u8),
                            );
                        }
                        if row_ease > 0.01 {
                            rp.rect_filled(
                                r,
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(bg_active_row().r(), bg_active_row().g(), bg_active_row().b(), (row_ease * 255.0) as u8),
                            );
                        }
                        rp.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(0.8, divider_line()));

                        let inner = r.shrink2(Vec2::new(8.0, 6.0));
                        let r_left = Rect::from_min_max(inner.left_top(), Pos2::new((inner.right() - 102.0).max(inner.left() + 120.0), inner.bottom()));
                        let r_right = Rect::from_min_max(Pos2::new(r_left.right() + 6.0, inner.top()), inner.right_bottom());

                        ui.scope_builder(UiBuilder::new().max_rect(r_left), |ui| {
                            ui.set_clip_rect(r_left.intersect(scroll_clip));
                            ui.horizontal_centered(|ui| {
                                let cov_sz = Vec2::splat(36.0);
                                if let Some(tex) = &thumb {
                                    let uv = calc_cover_uv(tex.size_vec2(), cov_sz, Vec2::ZERO);
                                    ui.add(egui::Image::new((tex.id(), cov_sz)).uv(uv).corner_radius(CornerRadius::same(6)));
                                } else {
                                    let (cr, _) = ui.allocate_exact_size(cov_sz, egui::Sense::hover());
                                    ui.painter().rect_filled(cr, CornerRadius::same(6), Color32::from_rgb(76, 78, 82));
                                }
                                ui.add_space(12.0);
                                ui.vertical(|ui| {
                                    ui.add(egui::Label::new(RichText::new(&t.title).size(13.0).strong().color(text_ink())).truncate());
                                    ui.add(egui::Label::new(RichText::new(format!("{}  •  {}", t.artist, format_duration(t.duration))).size(11.0).color(text_muted())).truncate());
                                });
                            });
                        });

                        let pill_r = Rect::from_center_size(
                            Pos2::new(r_right.right() - 44.0, r_right.center().y),
                            Vec2::new(82.0, 26.0),
                        );
                        let idle_pill = if resp.hovered() {
                            bg_hover()
                        } else {
                            bg_pill()
                        };
                        let pill_col = lerp_color(idle_pill, ACCENT_WARM, row_ease);
                        ui.painter().rect_filled(pill_r, CornerRadius::same(13), pill_col);

                        if row_ease < 0.42 {
                            let a = ((1.0 - row_ease / 0.42) * 255.0) as u8;
                            let txt_col = Color32::from_rgba_unmultiplied(text_ink().r(), text_ink().g(), text_ink().b(), a);
                            ui.painter().text(pill_r.center(), egui::Align2::CENTER_CENTER, "+ Pilih", egui::FontId::proportional(11.5), txt_col);
                        } else {
                            let t_ada = ((row_ease - 0.42) / 0.58).clamp(0.0, 1.0);
                            let w_col = Color32::from_white_alpha((t_ada * 255.0) as u8);
                            let ck = Pos2::new(pill_r.left() + 18.0, pill_r.center().y);
                            let p1 = ck + Vec2::new(-3.2, 0.0);
                            let p2 = ck + Vec2::new(-0.8, 2.6);
                            let p3 = ck + Vec2::new(3.8, -2.8);
                            let s1 = (t_ada / 0.45).clamp(0.0, 1.0);
                            if s1 > 0.01 {
                                ui.painter().line_segment([p1, p1 + (p2 - p1) * s1], Stroke::new(1.6, w_col));
                            }
                            let s2 = ((t_ada - 0.45) / 0.55).clamp(0.0, 1.0);
                            if s2 > 0.01 {
                                ui.painter().line_segment([p2, p2 + (p3 - p2) * s2], Stroke::new(1.6, w_col));
                            }
                            ui.painter().text(Pos2::new(pill_r.left() + 30.0, pill_r.center().y), egui::Align2::LEFT_CENTER, "Ada", egui::FontId::proportional(11.5), w_col);
                        }

                        if resp.hovered() {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            if let Some(pos) = pl_draft_tracks.iter().position(|p| p == &t.path) {
                                pl_draft_tracks.remove(pos);
                            } else {
                                pl_draft_tracks.push(t.path.clone());
                            }
                        }
                    }
                });
        } else {
            let detail_anim = ctx.animate_bool_with_time(
                ui.scope_id().with("pl_detail_zoom_anim"),
                pl_detail_open,
                0.25,
            );
            let ease = detail_anim * detail_anim * (3.0 - 2.0 * detail_anim);
            let animating = detail_anim > 0.005 && detail_anim < 0.995;

            if !animating {
                if !pl_detail_open {
                    self.render_playlist_grid(
                        ui,
                        &mut pl_detail_open,
                        &mut pl_creating,
                        &mut pl_picking,
                        &mut pl_focus_req,
                        &mut pl_draft_tracks,
                        &mut thumb_budget,
                    );
                } else {
                    self.render_playlist_detail(
                        ui,
                        content_rect,
                        &mut pl_detail_open,
                        &mut pl_picking,
                        &mut thumb_budget,
                    );
                }
            } else {
                let origin = ui.max_rect().center().to_vec2();
                let parent_clip = ui.clip_rect();

                let grid_alpha = (1.0 - ease).clamp(0.0, 1.0);
                if grid_alpha > 0.01 {
                    let grid_scale = 1.0 - 0.045 * ease;
                    let grid_layer = egui::LayerId::new(ui.layer_id().order, ui.scope_id().with("pl_grid_zoom"));
                    ctx.set_sublayer(ui.layer_id(), grid_layer);
                    ui.scope_builder(UiBuilder::new().layer_id(grid_layer).max_rect(ui.max_rect()), |ui| {
                        ui.set_clip_rect(parent_clip);
                        ui.set_opacity(grid_alpha);
                        self.render_playlist_grid(
                            ui,
                            &mut pl_detail_open,
                            &mut pl_creating,
                            &mut pl_picking,
                            &mut pl_focus_req,
                            &mut pl_draft_tracks,
                            &mut thumb_budget,
                        );
                    });
                    let xf = egui::emath::TSTransform::from_translation(origin - grid_scale * origin)
                        * egui::emath::TSTransform::from_scaling(grid_scale);
                    ctx.transform_layer_shapes(grid_layer, xf);
                }

                let det_alpha = ease.clamp(0.0, 1.0);
                if det_alpha > 0.01 {
                    let det_scale = 0.93 + 0.07 * ease;
                    let det_layer = egui::LayerId::new(ui.layer_id().order, ui.scope_id().with("pl_det_zoom"));
                    ctx.set_sublayer(ui.layer_id(), det_layer);
                    ui.scope_builder(UiBuilder::new().layer_id(det_layer).max_rect(ui.max_rect()), |ui| {
                        ui.set_clip_rect(parent_clip);
                        ui.set_opacity(det_alpha);
                        self.render_playlist_detail(
                            ui,
                            content_rect,
                            &mut pl_detail_open,
                            &mut pl_picking,
                            &mut thumb_budget,
                        );
                    });
                    let xf = egui::emath::TSTransform::from_translation(origin - det_scale * origin)
                        * egui::emath::TSTransform::from_scaling(det_scale);
                    ctx.transform_layer_shapes(det_layer, xf);
                }
            }
        }

        self.pl_detail_open = pl_detail_open;
        self.pl_creating = pl_creating;
        self.pl_picking = pl_picking;
        ctx.data_mut(|d| {
            d.insert_temp(pl_focus_id, pl_focus_req);
            d.insert_temp(pl_draft_id, pl_draft_tracks);
        });
    }

    fn render_playlist_grid(
        &mut self,
        ui: &mut egui::Ui,
        pl_detail_open: &mut bool,
        pl_creating: &mut bool,
        pl_picking: &mut bool,
        pl_focus_req: &mut bool,
        pl_draft_tracks: &mut Vec<PathBuf>,
        thumb_budget: &mut usize,
    ) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Playlist").size(18.0).strong().color(text_ink()));
            ui.add_space(8.0);
            ui.label(RichText::new(format!("{} playlist", self.playlists.len())).size(11.5).color(text_muted()));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let b_new = egui::Button::new(RichText::new("+ Playlist Baru").size(12.0).color(btn_primary_fg()))
                    .fill(btn_primary_bg())
                    .corner_radius(CornerRadius::same(14));
                if ui.add_sized([120.0, 28.0], b_new).clicked() && !*pl_detail_open {
                    *pl_creating = true;
                    *pl_focus_req = true;
                    self.new_playlist_name.clear();
                    pl_draft_tracks.clear();
                }
            });
        });
        ui.add_space(12.0);

        let mut open_pl_idx: Option<usize> = None;
        let mut delete_pl_idx: Option<usize> = None;
        let pl_snapshot: Vec<(String, Vec<PathBuf>)> = self.playlists.clone();

        egui::ScrollArea::vertical()
            .id_salt("pl_grid_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let scroll_clip = ui.clip_rect();
                let avail_w = (ui.available_width() - 12.0).max(200.0);
                let gap = 16.0;
                let cols = ((avail_w + gap) / (172.0 + gap)).floor().clamp(2.0, 5.0) as usize;
                let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
                let card_h = card_w + 54.0;

                let mut idx_i = 0usize;
                while idx_i < pl_snapshot.len() {
                    let (grid_row_r, _) = ui.allocate_exact_size(Vec2::new(avail_w, card_h), egui::Sense::hover());

                    for c in 0..cols {
                        let pi = idx_i + c;
                        if pi >= pl_snapshot.len() {
                            break;
                        }
                        let (pname, ppaths) = &pl_snapshot[pi];
                        let first_thumb = ppaths
                            .first()
                            .and_then(|p| self.get_or_load_thumb(&ctx, p, thumb_budget));
                        let pl_dur: Duration = ppaths
                            .iter()
                            .filter_map(|p| self.tracks.iter().find(|t| &t.path == p))
                            .map(|t| t.duration)
                            .sum();

                        let base_rect = Rect::from_min_size(
                            Pos2::new(grid_row_r.left() + c as f32 * (card_w + gap), grid_row_r.top()),
                            Vec2::new(card_w, card_h),
                        );
                        let card_resp = ui.interact(base_rect, ui.scope_id().with(("pl_card", pi)), egui::Sense::click());
                        let hovered = card_resp.hovered() && !*pl_detail_open;
                        let draw_rect = if hovered { base_rect.translate(Vec2::new(0.0, -2.0)) } else { base_rect };

                        paint_3d_shadow(ui.painter(), draw_rect, 8, if hovered { 8.0 } else { 4.0 });
                        ui.painter().rect_filled(draw_rect, CornerRadius::same(8), bg_card());
                        ui.painter().rect_stroke(draw_rect, CornerRadius::same(8), Stroke::new(0.8, Color32::from_rgb(225, 225, 220)), egui::StrokeKind::Inside);

                        let cov_sz = Vec2::splat(card_w - 16.0);
                        let cov_rect = Rect::from_min_size(draw_rect.left_top() + Vec2::splat(8.0), cov_sz);
                        if let Some(tex) = &first_thumb {
                            let uv = calc_cover_uv(tex.size_vec2(), cov_sz, Vec2::ZERO);
                            ui.put(cov_rect, egui::Image::new((tex.id(), cov_sz)).uv(uv).corner_radius(CornerRadius::same(6)));
                        } else {
                            ui.painter().rect_filled(cov_rect, CornerRadius::same(6), Color32::from_rgb(66, 68, 74));
                            draw_icon_disc(ui.painter(), cov_rect.center(), (cov_sz.x * 0.22).clamp(14.0, 26.0), Color32::from_white_alpha(150));
                        }

                        let mut del_clicked = false;
                        if pl_snapshot.len() > 1 && hovered {
                            let dr = Rect::from_center_size(Pos2::new(cov_rect.right() - 14.0, cov_rect.top() + 14.0), Vec2::splat(22.0));
                            let dresp = ui.interact(dr, ui.scope_id().with(("del_pl", pi)), egui::Sense::click());
                            ui.painter().circle_filled(dr.center(), 10.0, Color32::from_black_alpha(if dresp.hovered() { 180 } else { 120 }));
                            ui.painter().line_segment([dr.center() + Vec2::new(-3.2, -3.2), dr.center() + Vec2::new(3.2, 3.2)], Stroke::new(1.3, Color32::WHITE));
                            ui.painter().line_segment([dr.center() + Vec2::new(3.2, -3.2), dr.center() + Vec2::new(-3.2, 3.2)], Stroke::new(1.3, Color32::WHITE));
                            if dresp.on_hover_text("Hapus playlist").clicked() {
                                del_clicked = true;
                                delete_pl_idx = Some(pi);
                            }
                        }

                        let info_rect = Rect::from_min_max(
                            Pos2::new(draw_rect.left() + 10.0, cov_rect.bottom() + 6.0),
                            Pos2::new(draw_rect.right() - 10.0, draw_rect.bottom() - 6.0),
                        );
                        ui.scope_builder(UiBuilder::new().max_rect(info_rect), |ui| {
                            ui.set_clip_rect(info_rect.intersect(scroll_clip));
                            ui.vertical(|ui| {
                                ui.add(egui::Label::new(RichText::new(pname).size(13.0).strong().color(text_ink())).truncate());
                                let sub = if ppaths.is_empty() {
                                    "0 lagu".to_string()
                                } else {
                                    format!("{} lagu  •  {}", ppaths.len(), format_duration(pl_dur))
                                };
                                ui.add(egui::Label::new(RichText::new(sub).size(11.0).color(text_muted())).truncate());
                            });
                        });

                        if hovered {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if card_resp.clicked() && !del_clicked && !*pl_detail_open {
                            open_pl_idx = Some(pi);
                        }
                    }
                    ui.add_space(16.0);
                    idx_i += cols;
                }
            });

        if let Some(di) = delete_pl_idx {
            if self.playlists.len() > 1 && di < self.playlists.len() {
                self.playlists.remove(di);
                if self.selected_playlist >= self.playlists.len() {
                    self.selected_playlist = self.playlists.len() - 1;
                }
                self.save_user_data();
            }
        }
        if let Some(oi) = open_pl_idx {
            self.selected_playlist = oi;
            *pl_detail_open = true;
            *pl_picking = false;
        }
    }

    fn render_playlist_detail(
        &mut self,
        ui: &mut egui::Ui,
        content_rect: Rect,
        pl_detail_open: &mut bool,
        pl_picking: &mut bool,
        thumb_budget: &mut usize,
    ) {
        let ctx = ui.ctx().clone();
        let sel_idx = self.selected_playlist.min(self.playlists.len().saturating_sub(1));
        let (pl_name, current_pl_paths) = self
            .playlists
            .get(sel_idx)
            .cloned()
            .unwrap_or_else(|| ("Playlist".to_string(), Vec::new()));

        let pl_dur: Duration = current_pl_paths
            .iter()
            .filter_map(|p| self.tracks.iter().find(|t| &t.path == p))
            .map(|t| t.duration)
            .sum();

        let pl_queue: Vec<usize> = current_pl_paths
            .iter()
            .filter_map(|p| self.tracks.iter().position(|t| &t.path == p))
            .collect();

        let pick_anim = ctx.animate_bool_with_time(
            ui.scope_id().with(("pl_pick_anim", sel_idx)),
            *pl_picking,
            0.26,
        );
        let pick_ease = pick_anim * pick_anim * (3.0 - 2.0 * pick_anim);

        ui.horizontal(|ui| {
            let back_btn = egui::Button::new(RichText::new("< Semua Playlist").size(12.0).color(text_ink()))
                .fill(bg_pill())
                .corner_radius(CornerRadius::same(14));
            if ui.add_sized([126.0, 28.0], back_btn).clicked() && *pl_detail_open {
                *pl_detail_open = false;
                *pl_picking = false;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let bw = 114.0 + (86.0 - 114.0) * pick_ease;
                let base_bg = lerp_color(ACCENT_WARM, btn_primary_bg(), pick_ease);
                let (br, bresp) = ui.allocate_exact_size(Vec2::new(bw, 28.0), egui::Sense::click());
                let fill_bg = if bresp.hovered() { lerp_color(base_bg, Color32::WHITE, 0.12) } else { base_bg };
                ui.painter().rect_filled(br, CornerRadius::same(14), fill_bg);

                if pick_ease < 0.45 {
                    let a = ((1.0 - pick_ease / 0.45) * 255.0) as u8;
                    ui.painter().text(
                        br.center(),
                        egui::Align2::CENTER_CENTER,
                        "+ Tambah Lagu",
                        egui::FontId::proportional(12.0),
                        Color32::from_white_alpha(a),
                    );
                } else {
                    let a = (((pick_ease - 0.45) / 0.55) * 255.0) as u8;
                    ui.painter().text(
                        br.center(),
                        egui::Align2::CENTER_CENTER,
                        "Selesai",
                        egui::FontId::proportional(12.0),
                        {let fg=btn_primary_fg();Color32::from_rgba_unmultiplied(fg.r(),fg.g(),fg.b(),a)},
                    );
                }
                if bresp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if bresp.clicked() && *pl_detail_open {
                    *pl_picking = !*pl_picking;
                }

                if !current_pl_paths.is_empty() && pick_ease < 0.98 {
                    ui.add_space(8.0);
                    ui.scope(|ui| {
                        ui.set_opacity(1.0 - pick_ease);
                        let play_all = egui::Button::new(RichText::new("Putar Semua").size(12.0).color(btn_primary_fg()))
                            .fill(btn_primary_bg())
                            .corner_radius(CornerRadius::same(14));
                        if ui.add_sized([102.0, 28.0], play_all).clicked() && !*pl_picking && *pl_detail_open {
                            if let Some(&first_idx) = pl_queue.first() {
                                self.play_from_queue(&ctx, pl_queue.clone(), first_idx);
                            }
                        }
                    });
                }
            });
        });
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            let first_cov = current_pl_paths.first().and_then(|p| self.get_or_load_thumb(&ctx, p, thumb_budget));
            let csz = Vec2::splat(64.0);
            if let Some(tex) = &first_cov {
                let (cr, _) = ui.allocate_exact_size(csz, egui::Sense::hover());
                paint_3d_shadow(ui.painter(), cr, 8, 4.0);
                let uv = calc_cover_uv(tex.size_vec2(), csz, Vec2::ZERO);
                ui.put(cr, egui::Image::new((tex.id(), csz)).uv(uv).corner_radius(CornerRadius::same(8)));
            } else {
                draw_thumb_3d(ui, None, &pl_name, csz, 8);
            }
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(&pl_name).size(22.0).strong().color(text_ink()));
                ui.label(RichText::new(format!("{} lagu  •  {}", current_pl_paths.len(), format_duration(pl_dur))).size(12.0).color(text_muted()));
            });
        });
        ui.add_space(14.0);
        ui.painter().line_segment(
            [Pos2::new(content_rect.left(), ui.cursor().top()), Pos2::new(content_rect.right(), ui.cursor().top())],
            Stroke::new(1.0, border_line()),
        );
        ui.add_space(6.0);

        let body_rect = Rect::from_min_max(
            Pos2::new(ui.max_rect().left(), ui.cursor().top()),
            ui.max_rect().right_bottom(),
        );
        let parent_clip = ui.clip_rect().intersect(body_rect);

        if pick_anim <= 0.42 {
            let fade = if pick_anim <= 0.005 {
                1.0
            } else {
                let t = (pick_anim / 0.42).clamp(0.0, 1.0);
                1.0 - t * t * (3.0 - 2.0 * t)
            };
            let interactive = *pl_detail_open && pick_anim <= 0.005;
            ui.scope_builder(UiBuilder::new().max_rect(body_rect), |ui| {
                ui.set_clip_rect(parent_clip);
                if fade < 0.999 {
                    ui.set_opacity(fade);
                }
                let pl_table_id = ui.scope_id().with(("pl_table", sel_idx));
                self.render_track_table(
                    ui,
                    content_rect,
                    pl_queue.clone(),
                    pl_table_id,
                    interactive,
                    Some(sel_idx),
                    "Playlist ini masih kosong. Klik '+ Tambah Lagu' di kanan atas untuk memilih lagu.",
                    thumb_budget,
                );
            });
        } else {
            let t = ((pick_anim - 0.42) / 0.58).clamp(0.0, 1.0);
            let fade = t * t * (3.0 - 2.0 * t);
            let top_slide = 12.0 * (1.0 - fade);
            let interactive = *pl_detail_open && pick_anim >= 0.995;
            let mut zero_budget = 0usize;
            let use_budget = if pick_anim >= 0.995 { thumb_budget } else { &mut zero_budget };
            ui.scope_builder(UiBuilder::new().max_rect(body_rect), |ui| {
                ui.set_clip_rect(parent_clip);
                if fade < 0.999 {
                    ui.set_opacity(fade);
                }
                self.render_playlist_picker_scroll(ui, sel_idx, &current_pl_paths, interactive, top_slide, use_budget);
            });
        }
    }

    fn render_playlist_picker_scroll(
        &mut self,
        ui: &mut egui::Ui,
        sel_idx: usize,
        current_pl_paths: &[PathBuf],
        interactive: bool,
        top_slide: f32,
        thumb_budget: &mut usize,
    ) {
        let ctx = ui.ctx().clone();
        let mut toggle_pl_path: Option<PathBuf> = None;

        egui::ScrollArea::vertical()
            .id_salt(("pl_pick_scroll", sel_idx))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let scroll_clip = ui.clip_rect();
                let row_w = ui.available_width();
                if top_slide > 0.1 {
                    ui.add_space(top_slide);
                }
                ui.label(RichText::new("Klik lagu untuk memasukkan atau mengeluarkan dari playlist ini:").size(12.0).color(text_muted()));
                ui.add_space(8.0);

                for ti in 0..self.tracks.len() {
                    let t = self.tracks[ti].clone();
                    let in_pl = current_pl_paths.contains(&t.path);
                    let thumb = self.get_or_load_thumb(&ctx, &t.path, thumb_budget);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(row_w, 52.0), egui::Sense::click());
                    if !r.intersects(scroll_clip) {
                        continue;
                    }

                    let row_anim = ctx.animate_bool_with_time(
                        ui.scope_id().with(("pl_pick_row", sel_idx, ti)),
                        in_pl,
                        0.18,
                    );
                    let row_ease = row_anim * row_anim * (3.0 - 2.0 * row_anim);

                    let rp = ui.painter();
                    if resp.hovered() && row_ease < 0.99 {
                        rp.rect_filled(
                            r,
                            CornerRadius::same(4),
                            Color32::from_rgba_unmultiplied(bg_hover().r(), bg_hover().g(), bg_hover().b(), ((1.0 - row_ease) * 255.0) as u8),
                        );
                    }
                    if row_ease > 0.01 {
                        rp.rect_filled(
                            r,
                            CornerRadius::same(4),
                            Color32::from_rgba_unmultiplied(bg_active_row().r(), bg_active_row().g(), bg_active_row().b(), (row_ease * 255.0) as u8),
                        );
                    }
                    rp.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(0.8, divider_line()));

                    let inner = r.shrink2(Vec2::new(8.0, 6.0));
                    let r_left = Rect::from_min_max(inner.left_top(), Pos2::new((inner.right() - 102.0).max(inner.left() + 120.0), inner.bottom()));
                    let r_right = Rect::from_min_max(Pos2::new(r_left.right() + 6.0, inner.top()), inner.right_bottom());

                    ui.scope_builder(UiBuilder::new().max_rect(r_left), |ui| {
                        ui.set_clip_rect(r_left.intersect(scroll_clip));
                        ui.horizontal_centered(|ui| {
                            let cov_sz = Vec2::splat(36.0);
                            if let Some(tex) = &thumb {
                                let uv = calc_cover_uv(tex.size_vec2(), cov_sz, Vec2::ZERO);
                                ui.add(egui::Image::new((tex.id(), cov_sz)).uv(uv).corner_radius(CornerRadius::same(6)));
                            } else {
                                let (cr, _) = ui.allocate_exact_size(cov_sz, egui::Sense::hover());
                                ui.painter().rect_filled(cr, CornerRadius::same(6), Color32::from_rgb(76, 78, 82));
                            }
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.add(egui::Label::new(RichText::new(&t.title).size(13.0).strong().color(text_ink())).truncate());
                                ui.add(egui::Label::new(RichText::new(format!("{}  •  {}", t.artist, format_duration(t.duration))).size(11.0).color(text_muted())).truncate());
                            });
                        });
                    });

                    let pill_r = Rect::from_center_size(
                        Pos2::new(r_right.right() - 44.0, r_right.center().y),
                        Vec2::new(82.0, 26.0),
                    );
                    let idle_pill = if resp.hovered() {
                        bg_hover()
                    } else {
                        bg_pill()
                    };
                    let pill_col = lerp_color(idle_pill, ACCENT_WARM, row_ease);
                    ui.painter().rect_filled(pill_r, CornerRadius::same(13), pill_col);

                    if row_ease < 0.42 {
                        let a = ((1.0 - row_ease / 0.42) * 255.0) as u8;
                        let txt_col = Color32::from_rgba_unmultiplied(text_ink().r(), text_ink().g(), text_ink().b(), a);
                        ui.painter().text(pill_r.center(), egui::Align2::CENTER_CENTER, "+ Pilih", egui::FontId::proportional(11.5), txt_col);
                    } else {
                        let t_ada = ((row_ease - 0.42) / 0.58).clamp(0.0, 1.0);
                        let w_col = Color32::from_white_alpha((t_ada * 255.0) as u8);
                        let ck = Pos2::new(pill_r.left() + 18.0, pill_r.center().y);
                        let p1 = ck + Vec2::new(-3.2, 0.0);
                        let p2 = ck + Vec2::new(-0.8, 2.6);
                        let p3 = ck + Vec2::new(3.8, -2.8);
                        let s1 = (t_ada / 0.45).clamp(0.0, 1.0);
                        if s1 > 0.01 {
                            ui.painter().line_segment([p1, p1 + (p2 - p1) * s1], Stroke::new(1.6, w_col));
                        }
                        let s2 = ((t_ada - 0.45) / 0.55).clamp(0.0, 1.0);
                        if s2 > 0.01 {
                            ui.painter().line_segment([p2, p2 + (p3 - p2) * s2], Stroke::new(1.6, w_col));
                        }
                        ui.painter().text(Pos2::new(pill_r.left() + 30.0, pill_r.center().y), egui::Align2::LEFT_CENTER, "Ada", egui::FontId::proportional(11.5), w_col);
                    }

                    if resp.hovered() && interactive {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && interactive {
                        toggle_pl_path = Some(t.path.clone());
                    }
                }
            });

        if let Some(path) = toggle_pl_path {
            if let Some((_, list)) = self.playlists.get_mut(sel_idx) {
                if let Some(pos) = list.iter().position(|p| p == &path) {
                    list.remove(pos);
                } else {
                    list.push(path);
                }
                self.save_user_data();
            }
        }
    }
}