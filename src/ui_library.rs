use super::*;

impl SpatialPlayerApp {
    pub(crate) fn render_library_page(&mut self, ui: &mut egui::Ui, content_rect: Rect) {
        let ctx = ui.ctx().clone();
        let mut thumb_budget = 3usize;
        let dl_modal_id = ui.scope_id().with("dl_meta_modal");
        let mut dl_modal_open = ctx.data_mut(|d| *d.get_temp_mut_or(dl_modal_id, false));
        let show_search = self.page != Page::Home;
        let q = if show_search { self.search_query.to_lowercase() } else { String::new() };
        let mut visible: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                if self.page == Page::Favorites && !self.favorites.contains(&t.path) {
                    return false;
                }
                if q.is_empty() {
                    true
                } else {
                    t.title.to_lowercase().contains(&q)
                        || t.artist.to_lowercase().contains(&q)
                        || t.album.to_lowercase().contains(&q)
                }
            })
            .map(|(i, _)| i)
            .collect();

        let total_dur: Duration = visible.iter().map(|&i| self.tracks[i].duration).sum();
        let sel_id = egui::Id::from(egui::ViewportId::ROOT).with("all_songs_selected");
        let mut selected: HashSet<PathBuf> = if self.page == Page::Playlist {
            ctx.data_mut(|d| d.get_temp::<HashSet<PathBuf>>(sel_id).unwrap_or_default())
        } else {
            HashSet::new()
        };
        selected.retain(|p| self.tracks.iter().any(|t| &t.path == p));
        if self.page == Page::Playlist && !ctx.egui_wants_keyboard_input() {
            if !visible.is_empty()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::A))
            {
                for &idx in &visible {
                    selected.insert(self.tracks[idx].path.clone());
                }
            }
            if !selected.is_empty()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                selected.clear();
            }
        }

        ui.horizontal(|ui| {
            let heading = match self.page {
                Page::Home => "Playlist",
                Page::Favorites => "Favorit",
                _ => "Semua Lagu",
            };
            ui.label(RichText::new(heading).size(17.0).strong().color(text_ink()));
            ui.add_space(10.0);
            ui.label(
                RichText::new(format!("{} lagu  •  {}", visible.len(), format_duration(total_dur)))
                    .size(11.5)
                    .color(text_muted()),
            );

            if self.page == Page::Home {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (wr, wresp) = ui.allocate_exact_size(Vec2::new(124.0, 28.0), egui::Sense::click());
                    let hov = wresp.hovered();
                    let fill_bg = if hov {
                        ACCENT_WARM
                    } else {
                        lerp_color(bg_pill(), ACCENT_WARM, 0.16)
                    };
                    ui.painter().rect_filled(wr, CornerRadius::same(14), fill_bg);
                    ui.painter().rect_stroke(
                        wr,
                        CornerRadius::same(14),
                        Stroke::new(1.0, if hov { ACCENT_WARM } else { Color32::from_rgba_unmultiplied(ACCENT_WARM.r(), ACCENT_WARM.g(), ACCENT_WARM.b(), 120) }),
                        egui::StrokeKind::Inside,
                    );
                    let star_c = Pos2::new(wr.left() + 17.0, wr.center().y);
                    let fg = if hov { Color32::WHITE } else { text_ink() };
                    ui_wrapped::draw_icon_sparkle(ui.painter(), star_c, 5.8, if hov { Color32::WHITE } else { ACCENT_WARM });
                    ui.painter().text(
                        Pos2::new(wr.left() + 28.0, wr.center().y),
                        egui::Align2::LEFT_CENTER,
                        "DAE Wrapped",
                        egui::FontId::proportional(11.5),
                        fg,
                    );
                    if hov { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
                    if wresp.on_hover_text("Kilas Balik Tahunan DAE Wrapped").clicked() {
                        self.open_wrapped();
                    }
                });
            }

            if show_search {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.allocate_ui(Vec2::new(225.0, 30.0), |ui| {
                        let (s_rect, _) = ui.allocate_exact_size(Vec2::new(225.0, 30.0), egui::Sense::hover());
                        let focus_id = ui.scope_id().with("main_search");
                        let focused = ctx.memory(|m| m.has_focus(focus_id));
                        ui.painter().rect_filled(s_rect, CornerRadius::same(15), bg_input());
                        ui.painter().rect_stroke(
                            s_rect,
                            CornerRadius::same(15),
                            Stroke::new(1.0, if focused { ACCENT_WARM } else { border_line() }),
                            egui::StrokeKind::Inside,
                        );

                        let mc = Pos2::new(s_rect.left() + 15.0, s_rect.center().y - 1.0);
                        let mcol = if focused { ACCENT_WARM } else { text_muted() };
                        ui.painter().circle_stroke(mc, 4.2, Stroke::new(1.3, mcol));
                        ui.painter().line_segment([mc + Vec2::new(3.0, 3.0), mc + Vec2::new(6.0, 6.0)], Stroke::new(1.4, mcol));

                        let clear_w = if self.search_query.is_empty() { 8.0 } else { 24.0 };
                        let text_rect = Rect::from_min_max(
                            Pos2::new(s_rect.left() + 28.0, s_rect.center().y - 8.0),
                            Pos2::new(s_rect.right() - clear_w, s_rect.center().y + 8.0),
                        );
                        ui.scope_builder(UiBuilder::new().max_rect(text_rect), |ui| {
                            ui.add_sized(
                                text_rect.size(),
                                egui::TextEdit::singleline(&mut self.search_query)
                                    .id(focus_id)
                                    .frame(egui::Frame::new())
                                    .font(egui::FontId::proportional(12.0))
                                    .hint_text(RichText::new("Cari lagu, artis...").size(12.0).color(text_muted())),
                            );
                        });

                        if !self.search_query.is_empty() {
                            let xr = Rect::from_center_size(Pos2::new(s_rect.right() - 14.0, s_rect.center().y), Vec2::splat(18.0));
                            let xresp = ui.interact(xr, ui.scope_id().with("clr_search"), egui::Sense::click());
                            let xcol = if xresp.hovered() { text_ink() } else { text_muted() };
                            ui.painter().line_segment([xr.center() + Vec2::new(-3.0, -3.0), xr.center() + Vec2::new(3.0, 3.0)], Stroke::new(1.2, xcol));
                            ui.painter().line_segment([xr.center() + Vec2::new(3.0, -3.0), xr.center() + Vec2::new(-3.0, 3.0)], Stroke::new(1.2, xcol));
                            if xresp.clicked() {
                                self.search_query.clear();
                            }
                        }
                    });

                    if self.page == Page::Playlist {
                        ui.add_space(8.0);
                        let miss_cnt = self.missing_map.len() + self.missing_artists.len();
                        let busy_cnt = self.scrape_in_flight.len() + self.artist_in_flight.len();
                        let count = if busy_cnt > 0 { busy_cnt } else { miss_cnt };
                        let bw = if count > 0 {
                            if count >= 10 { 48.0 } else { 42.0 }
                        } else {
                            30.0
                        };

                        ui.allocate_ui(Vec2::new(bw, 30.0), |ui| {
                            let (br, bresp) = ui.allocate_exact_size(Vec2::new(bw, 30.0), egui::Sense::click());
                            let hovered = bresp.hovered();
                            if hovered || dl_modal_open {
                                ui.painter().rect_filled(br, CornerRadius::same(15), if is_dark(){Color32::from_white_alpha(16)}else{Color32::from_black_alpha(10)});
                            }
                            if hovered {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }

                            let col = if busy_cnt > 0 {
                                ACCENT_WARM
                            } else if hovered || dl_modal_open {
                                text_ink()
                            } else if miss_cnt > 0 {
                                text_muted()
                            } else {
                                if is_dark(){Color32::from_rgb(100,102,110)}else{Color32::from_rgb(172,172,168)}
                            };

                            let cy = br.center().y - 1.5;
                            let ic = if count > 0 {
                                Pos2::new(br.left() + 13.5, cy)
                            } else {
                                Pos2::new(br.center().x, cy)
                            };
                            let p = ui.painter();
                            p.line_segment([ic + Vec2::new(0.0, -5.0), ic + Vec2::new(0.0, 2.0)], Stroke::new(1.3, col));
                            p.line_segment([ic + Vec2::new(-3.2, -1.0), ic + Vec2::new(0.0, 2.3)], Stroke::new(1.3, col));
                            p.line_segment([ic + Vec2::new(3.2, -1.0), ic + Vec2::new(0.0, 2.3)], Stroke::new(1.3, col));
                            p.line_segment([ic + Vec2::new(-5.0, 2.6), ic + Vec2::new(-5.0, 4.8)], Stroke::new(1.3, col));
                            p.line_segment([ic + Vec2::new(-5.0, 4.8), ic + Vec2::new(5.0, 4.8)], Stroke::new(1.3, col));
                            p.line_segment([ic + Vec2::new(5.0, 4.8), ic + Vec2::new(5.0, 2.6)], Stroke::new(1.3, col));

                            if count > 0 {
                                p.text(
                                    Pos2::new(br.left() + 23.5, cy),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{}", count),
                                    egui::FontId::proportional(11.5),
                                    col,
                                );
                            }

                            let tip = if busy_cnt > 0 {
                                "Mengunduh metadata..."
                            } else if miss_cnt > 0 {
                                "Lengkapi Metadata & Lirik"
                            } else {
                                "Semua metadata & lirik sudah lengkap"
                            };
                            if bresp.on_hover_text(tip).clicked() {
                                dl_modal_open = !dl_modal_open;
                            }
                        });
                        if !visible.is_empty() {
                            ui.add_space(6.0);
                            let all_vis_sel = visible.iter().all(|&i| selected.contains(&self.tracks[i].path));
                            let sel_lbl = if !selected.is_empty() && all_vis_sel {
                                "Batal Pilih"
                            } else {
                                "Pilih Semua"
                            };
                            let sel_bg = if !selected.is_empty() && all_vis_sel {
                                ACCENT_WARM
                            } else {
                                bg_pill()
                            };
                            let sel_fg = if !selected.is_empty() && all_vis_sel {
                                Color32::WHITE
                            } else {
                                text_ink()
                            };
                            let sel_btn = egui::Button::new(RichText::new(sel_lbl).size(11.5).color(sel_fg))
                                .fill(sel_bg)
                                .corner_radius(CornerRadius::same(14));
                            let sr = ui.add_sized([86.0, 28.0], sel_btn);
                            if sr.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if sr.on_hover_text("Pilih semua lagu (Ctrl+A)").clicked() {
                                if !selected.is_empty() && all_vis_sel {
                                    selected.clear();
                                } else {
                                    for &idx in &visible {
                                        selected.insert(self.tracks[idx].path.clone());
                                    }
                                }
                            }
                        }
                    }
                });
            }
        });
        ui.add_space(12.0);

        let bulk_pl_id = ui.scope_id().with("bulk_pl_popup_open");
        let bulk_del_id = ui.scope_id().with("bulk_del_confirm");
        let mut bulk_pl_open = ctx.data_mut(|d| *d.get_temp_mut_or(bulk_pl_id, false));
        let mut bulk_del_confirm: Option<bool> =
            ctx.data_mut(|d| d.get_temp::<Option<bool>>(bulk_del_id).flatten());
        let mut add_to_pl: Option<usize> = None;
        let mut do_bulk_del: Option<bool> = None;

        if self.page == Page::Playlist && !selected.is_empty() {
            let mut pl_btn_rect = Rect::NOTHING;
            egui::Frame::new()
                .fill(bg_subcard())
                .corner_radius(CornerRadius::same(8))
                .stroke(Stroke::new(1.0, border_line()))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} lagu dipilih", selected.len()))
                                .size(12.0)
                                .strong()
                                .color(ACCENT_WARM),
                        );
                        ui.add_space(6.0);
                        let all_vis_sel = visible.iter().all(|&i| selected.contains(&self.tracks[i].path));
                        if !all_vis_sel {
                            let all_b = egui::Button::new(RichText::new("Pilih Semua").size(11.0).color(text_ink()))
                                .fill(bg_pill())
                                .corner_radius(CornerRadius::same(12));
                            if ui.add_sized([82.0, 24.0], all_b).clicked() {
                                for &idx in &visible {
                                    selected.insert(self.tracks[idx].path.clone());
                                }
                            }
                        }
                        let clr_b = egui::Button::new(RichText::new("Batal").size(11.0).color(text_muted()))
                            .fill(bg_pill())
                            .corner_radius(CornerRadius::same(12));
                        if ui.add_sized([54.0, 24.0], clr_b).clicked() {
                            selected.clear();
                            bulk_pl_open = false;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let del_bg = if is_dark() { Color32::from_rgb(64, 34, 36) } else { Color32::from_rgb(252, 238, 238) };
                            let del_fg = if is_dark() { Color32::from_rgb(240, 120, 120) } else { Color32::from_rgb(195, 58, 58) };
                            let del_b = egui::Button::new(RichText::new("Hapus").size(11.5).color(del_fg))
                                .fill(del_bg)
                                .corner_radius(CornerRadius::same(12));
                            let dr = ui.add_sized([68.0, 24.0], del_b);
                            if dr.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if dr.clicked() {
                                bulk_del_confirm = Some(false);
                                bulk_pl_open = false;
                            }

                            let pl_b = egui::Button::new(RichText::new("+ Playlist").size(11.5).color(btn_primary_fg()))
                                .fill(btn_primary_bg())
                                .corner_radius(CornerRadius::same(12));
                            let pr = ui.add_sized([86.0, 24.0], pl_b);
                            pl_btn_rect = pr.rect;
                            if pr.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if pr.clicked() {
                                bulk_pl_open = !bulk_pl_open;
                            }
                        });
                    });
                });
            ui.add_space(8.0);

            if bulk_pl_open && pl_btn_rect != Rect::NOTHING {
                let pop_w = 196.0;
                let pop_h = (self.playlists.len() as f32 * 28.0 + 16.0).clamp(44.0, 170.0);
                let px = (pl_btn_rect.right() - pop_w).clamp(content_rect.left() + 8.0, content_rect.right() - pop_w - 8.0);
                let py = pl_btn_rect.bottom() + 6.0;
                let pop_r = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pop_w, pop_h));

                egui::Area::new(ui.scope_id().with("bulk_pl_area"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(pop_r.left_top())
                    .show(&ctx, |ui| {
                        let (ar, _) = ui.allocate_exact_size(pop_r.size(), egui::Sense::click());
                        paint_3d_shadow(ui.painter(), ar, 8, 10.0);
                        ui.painter().rect_filled(ar, CornerRadius::same(8), bg_card());
                        ui.painter().rect_stroke(ar, CornerRadius::same(8), Stroke::new(1.0, border_line()), egui::StrokeKind::Inside);

                        ui.scope_builder(UiBuilder::new().max_rect(ar.shrink(6.0)), |ui| {
                            egui::ScrollArea::vertical().id_salt("bulk_pl_scroll").show(ui, |ui| {
                                for (pi, (pname, _)) in self.playlists.iter().enumerate() {
                                    let (rr, rresp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), egui::Sense::click());
                                    if rresp.hovered() {
                                        ui.painter().rect_filled(rr, CornerRadius::same(5), bg_hover());
                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    let tr = Rect::from_min_max(rr.left_top() + Vec2::new(10.0, 2.0), rr.right_bottom() - Vec2::new(10.0, 2.0));
                                    ui.scope_builder(UiBuilder::new().max_rect(tr), |ui| {
                                        ui.horizontal_centered(|ui| {
                                            ui.add(egui::Label::new(RichText::new(pname.as_str()).size(11.5).color(text_ink())).truncate());
                                        });
                                    });
                                    if rresp.clicked() {
                                        add_to_pl = Some(pi);
                                        bulk_pl_open = false;
                                    }
                                }
                            });
                        });
                    });

                if ctx.input(|i| i.pointer.primary_pressed()) {
                    if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                        if !pop_r.contains(pos) && !pl_btn_rect.contains(pos) {
                            bulk_pl_open = false;
                        }
                    }
                }
            }

            if let Some(mut del_file) = bulk_del_confirm {
                let mut close_bdel = false;
                let sel_cnt = selected.len();
                egui::Area::new(ui.scope_id().with("bulk_del_area"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(content_rect.left_top())
                    .show(&ctx, |ui| {
                        let (bg_r, _) = ui.allocate_exact_size(content_rect.size(), egui::Sense::click());
                        ui.painter().rect_filled(bg_r, CornerRadius::ZERO, Color32::from_black_alpha(65));
                        let dlg_rect = Rect::from_center_size(bg_r.center(), Vec2::new(370.0, 176.0));
                        paint_3d_shadow(ui.painter(), dlg_rect, 10, 14.0);
                        ui.painter().rect_filled(dlg_rect, CornerRadius::same(10), bg_card());
                        ui.painter().rect_stroke(dlg_rect, CornerRadius::same(10), Stroke::new(1.0, border_line()), egui::StrokeKind::Inside);

                        ui.scope_builder(UiBuilder::new().max_rect(dlg_rect.shrink(18.0)), |ui| {
                            ui.label(RichText::new(format!("Hapus {} Lagu?", sel_cnt)).size(15.5).strong().color(text_ink()));
                            ui.add_space(6.0);
                            ui.label(RichText::new("Semua lagu yang dipilih akan dihapus dari daftar aplikasi (beserta cache liriknya).").size(11.5).color(text_muted()));
                            ui.add_space(10.0);

                            let del_col = if del_file { Color32::from_rgb(195, 58, 58) } else { text_ink() };
                            ui.checkbox(
                                &mut del_file,
                                RichText::new("Hapus sekalian file aslinya dari komputer").size(11.5).color(del_col),
                            );
                            ui.add_space(14.0);

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let del_b = egui::Button::new(RichText::new("Hapus Semua").size(12.0).color(Color32::WHITE))
                                    .fill(Color32::from_rgb(195, 58, 58))
                                    .corner_radius(CornerRadius::same(14));
                                if ui.add_sized([102.0, 28.0], del_b).clicked() {
                                    do_bulk_del = Some(del_file);
                                    close_bdel = true;
                                }
                                ui.add_space(6.0);
                                let cancel_b = egui::Button::new(RichText::new("Batal").size(12.0).color(text_muted()))
                                    .fill(bg_pill())
                                    .corner_radius(CornerRadius::same(14));
                                if ui.add_sized([72.0, 28.0], cancel_b).clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                                    close_bdel = true;
                                }
                            });
                        });
                    });
                bulk_del_confirm = if close_bdel { None } else { Some(del_file) };
            }
        } else {
            bulk_pl_open = false;
            bulk_del_confirm = None;
        }

        if let Some(pi) = add_to_pl {
            let mut added_cnt = 0usize;
            let mut pl_name = String::new();
            if let Some((pname, list)) = self.playlists.get_mut(pi) {
                pl_name = pname.clone();
                for t in &self.tracks {
                    if selected.contains(&t.path) && !list.contains(&t.path) {
                        list.push(t.path.clone());
                        added_cnt += 1;
                    }
                }
            }
            self.save_user_data();
            selected.clear();
            self.push_toast(format!("{} lagu ditambahkan ke {}", added_cnt, pl_name));
        }
        if let Some(del_file) = do_bulk_del {
            let idxs: Vec<usize> = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| selected.contains(&t.path))
                .map(|(i, _)| i)
                .collect();
            let cnt = idxs.len();
            self.remove_tracks_batch(&idxs, del_file);
            visible = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    if self.page == Page::Favorites && !self.favorites.contains(&t.path) {
                        return false;
                    }
                    if q.is_empty() {
                        true
                    } else {
                        t.title.to_lowercase().contains(&q)
                            || t.artist.to_lowercase().contains(&q)
                            || t.album.to_lowercase().contains(&q)
                    }
                })
                .map(|(i, _)| i)
                .collect();
            selected.clear();
            self.push_toast(format!("{} lagu berhasil dihapus", cnt));
        }

        if self.page == Page::Playlist {
            ctx.data_mut(|d| {
                d.insert_temp(sel_id, selected);
                d.insert_temp(bulk_pl_id, bulk_pl_open);
                d.insert_temp(bulk_del_id, bulk_del_confirm);
            });
        }

        let table_id = ui.scope_id().with("lib_table");
        self.render_track_table(
            ui,
            content_rect,
            visible,
            table_id,
            true,
            None,
            "Belum ada lagu. Klik tombol + di kiri untuk menambah musik.",
            &mut thumb_budget,
        );

        self.render_download_modal(ui, content_rect, &mut dl_modal_open, &mut thumb_budget);

        ctx.data_mut(|d| d.insert_temp(dl_modal_id, dl_modal_open));
    }

    pub(crate) fn render_track_table(
        &mut self,
        ui: &mut egui::Ui,
        content_rect: Rect,
        mut visible: Vec<usize>,
        table_id: egui::Id,
        interactive: bool,
        playlist_ctx: Option<usize>,
        empty_msg: &str,
        thumb_budget: &mut usize,
    ) {
        let ctx = ui.ctx().clone();
        let mut clicked_play: Option<usize> = None;
        let mut toggled_fav: Option<PathBuf> = None;

        let sort_id = table_id.with("track_sort");
        let dur_x_id = table_id.with("dur_right_x");
        let pick_pl_id = table_id.with("row_pl_popup");
        let sub_pl_id = table_id.with("ctx_sub_pl");
        let edit_meta_id = table_id.with("edit_meta_modal");
        let del_conf_id = table_id.with("del_confirm_modal");

        let (mut sort_col, mut sort_asc) = ctx.data_mut(|d| *d.get_temp_mut_or(sort_id, (0u8, true)));
        let mut row_pl_popup: Option<(PathBuf, Pos2)> = ctx.data_mut(|d| {
            d.get_temp::<Option<(PathBuf, Pos2)>>(pick_pl_id).flatten()
        });

        visible.retain(|&i| i < self.tracks.len());
        visible.sort_by(|&a, &b| {
            let ta = &self.tracks[a];
            let tb = &self.tracks[b];
            let ord = match sort_col {
                1 => ta.artist.to_lowercase().cmp(&tb.artist.to_lowercase()),
                2 => ta.album.to_lowercase().cmp(&tb.album.to_lowercase()),
                3 => ta.duration.cmp(&tb.duration),
                _ => ta.title.to_lowercase().cmp(&tb.title.to_lowercase()),
            };
            if sort_asc { ord } else { ord.reverse() }
        });

        let list_w = ui.available_width();
        let inner_w = (list_w - 16.0).max(200.0);
        let show_album = list_w >= 540.0;
        let col_right_w = 136.0;
        let col_artist_w = (inner_w * 0.21).clamp(90.0, 190.0);
        let col_album_w = if show_album { (inner_w * 0.22).clamp(95.0, 210.0) } else { 0.0 };
        let col_title_w = (inner_w - col_artist_w - col_album_w - col_right_w).max(140.0);

        let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(list_w, 28.0), egui::Sense::hover());
        let hdr_inner = hdr_rect.shrink2(Vec2::new(8.0, 0.0));
        let mut clicked_sort: Option<u8> = None;

        let h_title = Rect::from_min_size(hdr_inner.left_top(), Vec2::new(col_title_w, 28.0));
        let h_artist = Rect::from_min_size(Pos2::new(h_title.right(), hdr_inner.top()), Vec2::new(col_artist_w, 28.0));
        let h_album = Rect::from_min_size(Pos2::new(h_artist.right(), hdr_inner.top()), Vec2::new(col_album_w, 28.0));
        let h_right = Rect::from_min_max(
            Pos2::new(if show_album { h_album.right() } else { h_artist.right() }, hdr_inner.top()),
            hdr_inner.right_bottom(),
        );

        let cols: [(u8, &str, Rect, bool); 4] = [
            (0, "Lagu", h_title, false),
            (1, "Artis", h_artist, false),
            (2, "Album", h_album, false),
            (3, "Durasi", h_right, true),
        ];

        for (cid, label, cr, align_right) in cols {
            if cid == 2 && !show_album {
                continue;
            }
            let resp = ui.interact(cr, table_id.with(("hdr_col", cid)), egui::Sense::click());
            let hovered = resp.hovered() && interactive;
            let is_active = sort_col == cid;
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if interactive && resp.clicked() {
                clicked_sort = Some(cid);
            }

            let txt_col = if hovered || is_active { text_ink() } else { text_muted() };
            let galley = ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(11.5), txt_col);
            let tw = galley.size().x;
            let th = galley.size().y;

            let anim = ctx.animate_bool_with_time(table_id.with(("hdr_anim", cid)), hovered, 0.20);
            let dur_right_x = ctx.data_mut(|d| *d.get_temp_mut_or(dur_x_id, cr.right() - 52.0));
            let text_x = if align_right { dur_right_x - tw } else { cr.left() };
            ui.painter().galley(Pos2::new(text_x, cr.center().y - th * 0.5), galley, txt_col);

            if anim > 0.01 {
                let alpha = (anim * 235.0) as u8;
                let y_off = (1.0 - anim) * 5.0;
                let base_col = if is_active { ACCENT_WARM } else { text_ink() };
                let acol = Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), alpha);
                let arrow_x = if align_right { text_x - 10.0 } else { text_x + tw + 10.0 };
                let ac = Pos2::new(arrow_x, cr.center().y + y_off);
                let up = if is_active { sort_asc } else { true };
                if up {
                    ui.painter().line_segment([ac + Vec2::new(-3.5, 1.5), ac + Vec2::new(0.0, -2.0)], Stroke::new(1.4, acol));
                    ui.painter().line_segment([ac + Vec2::new(0.0, -2.0), ac + Vec2::new(3.5, 1.5)], Stroke::new(1.4, acol));
                } else {
                    ui.painter().line_segment([ac + Vec2::new(-3.5, -1.5), ac + Vec2::new(0.0, 2.0)], Stroke::new(1.4, acol));
                    ui.painter().line_segment([ac + Vec2::new(0.0, 2.0), ac + Vec2::new(3.5, -1.5)], Stroke::new(1.4, acol));
                }
            }
        }

        if let Some(c) = clicked_sort {
            if sort_col == c { sort_asc = !sort_asc; } else { sort_col = c; sort_asc = true; }
        }
        ctx.data_mut(|d| d.insert_temp(sort_id, (sort_col, sort_asc)));

        ui.painter().line_segment(
            [hdr_rect.left_bottom(), hdr_rect.right_bottom()],
            Stroke::new(1.0, border_line()),
        );

        let visible_queue = visible.clone();
        let allow_select = playlist_ctx.is_none() && self.page == Page::Playlist;
        let sel_id = egui::Id::from(egui::ViewportId::ROOT).with("all_songs_selected");
        let mut selected: HashSet<PathBuf> = if allow_select {
            ctx.data_mut(|d| d.get_temp::<HashSet<PathBuf>>(sel_id).unwrap_or_default())
        } else {
            HashSet::new()
        };
        let in_sel_mode = allow_select && !selected.is_empty();

        egui::ScrollArea::vertical()
            .id_salt(table_id.with("tracks_scroll"))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if visible.is_empty() {
                    ui.add_space(28.0);
                    ui.label(RichText::new(empty_msg).size(12.5).color(text_muted()));
                    return;
                }

                let row_h = 54.0;
                let row_w = ui.available_width();
                let total_rows = visible.len();
                let scroll_clip = ui.clip_rect();

                for (pos_i, idx) in visible.into_iter().enumerate() {
                    let t = self.tracks[idx].clone();
                    let thumb = self.get_or_load_thumb(&ctx, &t.path, thumb_budget);
                    let is_cur = self.current_index == Some(idx);
                    let is_fav = self.favorites.contains(&t.path);

                    let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), egui::Sense::click());
                    let hovered = row_resp.hovered() && interactive;
                    let rp = ui.painter();

                    if !row_rect.intersects(scroll_clip) {
                        continue;
                    }

                    if is_cur {
                        rp.rect_filled(row_rect, CornerRadius::same(4), bg_active_row());
                        rp.rect_filled(
                            Rect::from_min_size(row_rect.left_top() + Vec2::new(0.0, 12.0), Vec2::new(3.0, row_h - 24.0)),
                            CornerRadius::same(2),
                            ACCENT_WARM,
                        );
                    } else if hovered {
                        rp.rect_filled(row_rect, CornerRadius::same(4), bg_hover());
                    }

                    if pos_i + 1 < total_rows {
                        rp.line_segment(
                            [row_rect.left_bottom(), row_rect.right_bottom()],
                            Stroke::new(0.8, divider_line()),
                        );
                    }

                    let inner = row_rect.shrink2(Vec2::new(8.0, 6.0));
                    let r_title = Rect::from_min_size(inner.left_top(), Vec2::new(col_title_w, inner.height()));
                    let r_artist = Rect::from_min_size(Pos2::new(r_title.right(), inner.top()), Vec2::new(col_artist_w, inner.height()));
                    let r_album = Rect::from_min_size(Pos2::new(r_artist.right(), inner.top()), Vec2::new(col_album_w, inner.height()));
                    let r_right = Rect::from_min_max(
                        Pos2::new(if show_album { r_album.right() } else { r_artist.right() }, inner.top()),
                        Pos2::new(row_rect.right() - 22.0, inner.bottom()),
                    );
                    ctx.data_mut(|d| d.insert_temp(dur_x_id, r_right.right() - 42.0));

                    ui.scope_builder(UiBuilder::new().max_rect(r_title), |ui| {
                        ui.set_clip_rect(r_title.intersect(scroll_clip));
                        ui.horizontal_centered(|ui| {
                            if in_sel_mode {
                                let checked = selected.contains(&t.path);
                                let (ckr, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                if checked {
                                    ui.painter().rect_filled(ckr, CornerRadius::same(4), ACCENT_WARM);
                                    let c = ckr.center();
                                    ui.painter().line_segment([c + Vec2::new(-3.2, 0.2), c + Vec2::new(-0.8, 2.8)], Stroke::new(1.6, Color32::WHITE));
                                    ui.painter().line_segment([c + Vec2::new(-0.8, 2.8), c + Vec2::new(3.6, -2.6)], Stroke::new(1.6, Color32::WHITE));
                                } else {
                                    ui.painter().rect_stroke(ckr, CornerRadius::same(4), Stroke::new(1.3, border_line()), egui::StrokeKind::Inside);
                                }
                                ui.add_space(8.0);
                            }
                            let cov_sz = Vec2::splat(38.0);
                            if let Some(tex) = &thumb {
                                let uv = calc_cover_uv(tex.size_vec2(), cov_sz, Vec2::ZERO);
                                ui.add(egui::Image::new((tex.id(), cov_sz)).uv(uv).corner_radius(CornerRadius::same(6)));
                            } else {
                                let (cr, _) = ui.allocate_exact_size(cov_sz, egui::Sense::hover());
                                ui.painter().rect_filled(cr, CornerRadius::same(6), Color32::from_rgb(76, 78, 82));
                                let ch = t.title.chars().next().unwrap_or('M').to_uppercase().to_string();
                                ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::proportional(14.0), Color32::WHITE);
                            }
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.add_space(3.0);
                                ui.add(egui::Label::new(RichText::new(&t.title).size(13.0).strong().color(if is_cur { ACCENT_WARM } else { text_ink() })).truncate());
                                let ext_only = t.format_info.split(" • ").next().unwrap_or("AUDIO");
                                ui.add(egui::Label::new(RichText::new(format!("{}  •  {}", ext_only, format_duration(t.duration))).size(10.5).color(text_muted())).truncate());
                            });
                        });
                    });

                    ui.scope_builder(UiBuilder::new().max_rect(r_artist), |ui| {
                        ui.set_clip_rect(r_artist.intersect(scroll_clip));
                        ui.horizontal_centered(|ui| {
                            ui.add(egui::Label::new(RichText::new(&t.artist).size(12.0).color(text_muted())).truncate());
                        });
                    });

                    if show_album {
                        ui.scope_builder(UiBuilder::new().max_rect(r_album), |ui| {
                            ui.set_clip_rect(r_album.intersect(scroll_clip));
                            ui.horizontal_centered(|ui| {
                                ui.add(egui::Label::new(RichText::new(&t.album).size(12.0).color(text_muted())).truncate());
                            });
                        });
                    }

                    let mut row_action = false;
                    let is_ctx_this = row_pl_popup
                        .as_ref()
                        .map(|(p, _)| p == &t.path)
                        .unwrap_or(false);
                    let pointer_in_row = interactive
                        && ctx
                            .input(|i| i.pointer.hover_pos())
                            .map(|p| row_rect.contains(p) && scroll_clip.contains(p))
                            .unwrap_or(false);
                    let show_dots = hovered || pointer_in_row || is_ctx_this;
                    let dots_anim = ctx.animate_bool_with_time(
                        table_id.with(("dots_anim", idx)),
                        show_dots,
                        0.20,
                    );

                    ui.scope_builder(UiBuilder::new().max_rect(r_right), |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;

                            let (dr, dresp) = ui.allocate_exact_size(Vec2::new(14.0, 22.0), egui::Sense::click());
                            if interactive && dresp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if dots_anim > 0.01 {
                                let alpha = (dots_anim * 235.0) as u8;
                                let y_off = (1.0 - dots_anim) * 5.0;
                                let base_col = if dresp.hovered() || is_ctx_this { text_ink() } else { text_muted() };
                                let dcol = Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), alpha);
                                if dresp.hovered() && interactive {
                                    ui.painter().circle_filled(
                                        dr.center(),
                                        10.5,
                                        {let hc=if is_dark(){255}else{0};Color32::from_rgba_unmultiplied(hc,hc,hc,(dots_anim*14.0) as u8)},
                                    );
                                }
                                let dc = dr.center() + Vec2::new(0.0, y_off);
                                for dy in [-4.0_f32, 0.0, 4.0] {
                                    ui.painter().circle_filled(dc + Vec2::new(0.0, dy), 1.35, dcol);
                                }
                            }
                            if interactive && dresp.clicked() {
                                row_action = true;
                                row_pl_popup = Some((t.path.clone(), Pos2::new(dr.right() - 200.0, dr.bottom() + 4.0)));
                            }

                            ui.add_space(2.0);
                            let (hr, hresp) = ui.allocate_exact_size(Vec2::new(20.0, 22.0), egui::Sense::click());
                            draw_icon_heart(ui.painter(), hr.center(), if is_fav { ACCENT_WARM } else { text_muted() }, is_fav);
                            if interactive && hresp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if interactive && hresp.clicked() {
                                row_action = true;
                                toggled_fav = Some(t.path.clone());
                            }

                            ui.add_space(6.0);
                            ui.label(RichText::new(format_duration(t.duration)).size(11.5).color(text_muted()));
                        });
                    });

                    if hovered {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if interactive && row_resp.secondary_clicked() {
                        let pos = ctx.input(|i| i.pointer.interact_pos()).unwrap_or(row_rect.center());
                        row_pl_popup = Some((t.path.clone(), pos));
                    }
                    if interactive && row_resp.clicked() && !row_action {
                        let ctrl_held = ctx.input(|i| i.modifiers.ctrl);
                        if in_sel_mode || (allow_select && ctrl_held) {
                            if !selected.remove(&t.path) {
                                selected.insert(t.path.clone());
                            }
                        } else {
                            clicked_play = Some(idx);
                        }
                    }

                }
            });

            if allow_select {
            ctx.data_mut(|d| d.insert_temp(sel_id, selected));
        }


        let mut sub_pl_open = ctx.data_mut(|d| *d.get_temp_mut_or(sub_pl_id, false));
        let mut edit_meta: Option<(usize, String, String, String, Option<PathBuf>)> = ctx.data_mut(|d| {
            d.get_temp::<Option<(usize, String, String, String, Option<PathBuf>)>>(edit_meta_id).flatten()
        });
        let mut del_confirm: Option<(usize, bool)> = ctx.data_mut(|d| {
            d.get_temp::<Option<(usize, bool)>>(del_conf_id).flatten()
        });

        let mut pl_changed = false;
        let mut remove_from_pl: Option<(usize, PathBuf)> = None;
        if let Some((target_path, anchor)) = row_pl_popup.clone() {
            let target_idx = self.tracks.iter().position(|t| t.path == target_path);
            let pl_extra_h = if sub_pl_open {
                (self.playlists.len() as f32 * 26.0 + 10.0).min(130.0)
            } else {
                0.0
            };
            let pl_rm_h = if playlist_ctx.is_some() { 28.0 } else { 0.0 };
            let pop_w = 212.0;
            let pop_h = 104.0 + pl_rm_h + pl_extra_h;
            let px = anchor.x.clamp(content_rect.left() + 8.0, content_rect.right() - pop_w - 8.0);
            let py = anchor.y.clamp(content_rect.top() + 8.0, (content_rect.bottom() - pop_h - 8.0).max(content_rect.top() + 8.0));
            let pop_rect = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pop_w, pop_h));

            egui::Area::new(table_id.with("row_pl_area"))
                .order(egui::Order::Foreground)
                .fixed_pos(pop_rect.left_top())
                .show(&ctx, |ui| {
                    let (area_r, _) = ui.allocate_exact_size(pop_rect.size(), egui::Sense::click());
                    paint_3d_shadow(ui.painter(), area_r, 8, 10.0);
                    ui.painter().rect_filled(area_r, CornerRadius::same(8), bg_card());
                    ui.painter().rect_stroke(area_r, CornerRadius::same(8), Stroke::new(1.0, border_line()), egui::StrokeKind::Inside);

                    ui.scope_builder(UiBuilder::new().max_rect(area_r.shrink(6.0)), |ui| {
                        ui.set_clip_rect(area_r);
                        let (r1, resp1) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), egui::Sense::click());
                        if resp1.hovered() {
                            ui.painter().rect_filled(r1, CornerRadius::same(5), bg_hover());
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().text(Pos2::new(r1.left() + 10.0, r1.center().y), egui::Align2::LEFT_CENTER, "Masukkan ke Playlist", egui::FontId::proportional(12.0), text_ink());
                        ui.painter().text(Pos2::new(r1.right() - 10.0, r1.center().y), egui::Align2::RIGHT_CENTER, if sub_pl_open { "v" } else { ">" }, egui::FontId::proportional(11.0), text_muted());
                        if resp1.clicked() {
                            sub_pl_open = !sub_pl_open;
                        }

                        if sub_pl_open {
                            egui::ScrollArea::vertical()
                                .id_salt(table_id.with("ctx_pl_sub_scroll"))
                                .max_height(122.0)
                                .show(ui, |ui| {
                                    for (pname, list) in &mut self.playlists {
                                        let exists = list.contains(&target_path);
                                        let (rp, respp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 25.0), egui::Sense::click());
                                        if respp.hovered() {
                                            ui.painter().rect_filled(rp, CornerRadius::same(4), bg_input());
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        let r_txt = Rect::from_min_max(rp.left_top() + Vec2::new(16.0, 2.0), rp.right_bottom() - Vec2::new(22.0, 2.0));
                                        ui.scope_builder(UiBuilder::new().max_rect(r_txt), |ui| {
                                            ui.horizontal_centered(|ui| {
                                                ui.add(egui::Label::new(RichText::new(pname.as_str()).size(11.5).color(if exists { ACCENT_WARM } else { text_muted() })).truncate());
                                            });
                                        });
                                        if exists {
                                            let ck = Pos2::new(rp.right() - 12.0, rp.center().y);
                                            ui.painter().line_segment([ck + Vec2::new(-3.2, 0.0), ck + Vec2::new(-0.8, 2.6)], Stroke::new(1.5, ACCENT_WARM));
                                            ui.painter().line_segment([ck + Vec2::new(-0.8, 2.6), ck + Vec2::new(3.8, -2.8)], Stroke::new(1.5, ACCENT_WARM));
                                        }
                                        if respp.clicked() {
                                            pl_changed = true;
                                            if let Some(p) = list.iter().position(|x| x == &target_path) {
                                                list.remove(p);
                                            } else {
                                                list.push(target_path.clone());
                                            }
                                        }
                                    }
                                });
                            ui.add_space(4.0);
                        }

                        let (r2, resp2) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), egui::Sense::click());
                        if resp2.hovered() {
                            ui.painter().rect_filled(r2, CornerRadius::same(5), bg_hover());
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().text(Pos2::new(r2.left() + 10.0, r2.center().y), egui::Align2::LEFT_CENTER, "Ubah Metadata", egui::FontId::proportional(12.0), text_ink());
                        if resp2.clicked() {
                            if let Some(ti) = target_idx {
                                let tr = &self.tracks[ti];
                                edit_meta = Some((ti, tr.title.clone(), tr.artist.clone(), tr.album.clone(), None));
                            }
                            row_pl_popup = None;
                            sub_pl_open = false;
                        }

                        if let Some(pl_idx) = playlist_ctx {
                            let (r_rm, resp_rm) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), egui::Sense::click());
                            if resp_rm.hovered() {
                                ui.painter().rect_filled(r_rm, CornerRadius::same(5), bg_hover());
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            ui.painter().text(Pos2::new(r_rm.left() + 10.0, r_rm.center().y), egui::Align2::LEFT_CENTER, "Keluarkan dari Playlist", egui::FontId::proportional(12.0), text_ink());
                            if resp_rm.clicked() {
                                remove_from_pl = Some((pl_idx, target_path.clone()));
                                row_pl_popup = None;
                                sub_pl_open = false;
                            }
                        }

                        ui.add_space(2.0);
                        ui.painter().line_segment(
                            [Pos2::new(area_r.left() + 8.0, ui.cursor().top()), Pos2::new(area_r.right() - 8.0, ui.cursor().top())],
                            Stroke::new(0.8, divider_line()),
                        );
                        ui.add_space(2.0);

                        let (r3, resp3) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), egui::Sense::click());
                        if resp3.hovered() {
                            ui.painter().rect_filled(r3, CornerRadius::same(5), if is_dark(){Color32::from_rgb(64,34,36)}else{Color32::from_rgb(252,238,238)});
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().text(Pos2::new(r3.left() + 10.0, r3.center().y), egui::Align2::LEFT_CENTER, "Hapus Lagu", egui::FontId::proportional(12.0), Color32::from_rgb(195, 58, 58));
                        if resp3.clicked() {
                            if let Some(ti) = target_idx {
                                del_confirm = Some((ti, false));
                            }
                            row_pl_popup = None;
                            sub_pl_open = false;
                        }
                    });
                });

            if ctx.input(|i| i.pointer.primary_pressed() || i.key_pressed(egui::Key::Escape)) {
                let outside = ctx.input(|i| i.pointer.interact_pos()).map(|p| !pop_rect.contains(p)).unwrap_or(true);
                if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    row_pl_popup = None;
                    sub_pl_open = false;
                }
            }
        }
        if let Some((pl_idx, rpath)) = remove_from_pl {
            if let Some((_, list)) = self.playlists.get_mut(pl_idx) {
                list.retain(|p| p != &rpath);
                pl_changed = true;
            }
        }
        if pl_changed {
            self.save_user_data();
        }

        let mut do_save_meta: Option<(usize, String, String, String, Option<PathBuf>)> = None;
        let mut do_reset_meta: Option<usize> = None;
        if let Some((idx, mut ti, mut ar, mut al, mut cov_path)) = edit_meta.clone() {
            let mut close_meta = false;
            egui::Area::new(table_id.with("meta_modal_area"))
                .order(egui::Order::Foreground)
                .fixed_pos(content_rect.left_top())
                .show(&ctx, |ui| {
                    let (bg_r, _) = ui.allocate_exact_size(content_rect.size(), egui::Sense::click());
                    ui.painter().rect_filled(bg_r, CornerRadius::ZERO, Color32::from_black_alpha(65));
                    let dlg_rect = Rect::from_center_size(bg_r.center(), Vec2::new(392.0, 262.0));
                    paint_3d_shadow(ui.painter(), dlg_rect, 10, 14.0);
                    ui.painter().rect_filled(dlg_rect, CornerRadius::same(10), bg_card());
                    ui.painter().rect_stroke(dlg_rect, CornerRadius::same(10), Stroke::new(1.0, border_line()), egui::StrokeKind::Inside);

                    ui.scope_builder(UiBuilder::new().max_rect(dlg_rect.shrink(18.0)), |ui| {
                        ui.label(RichText::new("Ubah Metadata Lagu").size(15.0).strong().color(text_ink()));
                        ui.add_space(12.0);

                        for (fid, lbl, val) in [
                            (0u8, "Judul", &mut ti),
                            (1u8, "Artis", &mut ar),
                            (2u8, "Album", &mut al),
                        ] {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(Vec2::new(52.0, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(lbl).size(12.0).color(text_muted()));
                                });
                                let (ir, _) = ui.allocate_exact_size(Vec2::new(294.0, 28.0), egui::Sense::hover());
                                let iid = table_id.with(("meta_in", fid));
                                let hf = ctx.memory(|m| m.has_focus(iid));
                                ui.painter().rect_filled(ir, CornerRadius::same(6), bg_input());
                                ui.painter().rect_stroke(ir, CornerRadius::same(6), Stroke::new(1.0, if hf { ACCENT_WARM } else { border_line() }), egui::StrokeKind::Inside);
                                let tr = Rect::from_min_max(Pos2::new(ir.left() + 10.0, ir.center().y - 8.0), Pos2::new(ir.right() - 10.0, ir.center().y + 8.0));
                                ui.scope_builder(UiBuilder::new().max_rect(tr), |ui| {
                                    ui.add_sized(tr.size(), egui::TextEdit::singleline(val).id(iid).frame(egui::Frame::new()).font(egui::FontId::proportional(12.0)));
                                });
                            });
                            ui.add_space(6.0);
                        }

                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(Vec2::new(52.0, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.label(RichText::new("Cover").size(12.0).color(text_muted()));
                            });
                            let pick_w = 104.0;
                            let clr_w = if cov_path.is_some() { 26.0 } else { 0.0 };
                            let name_w = (294.0_f32 - pick_w - clr_w - if cov_path.is_some() { 10.0 } else { 6.0 }).max(80.0_f32);
                            
                            ui.allocate_ui_with_layout(Vec2::new(name_w, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let (cov_lbl, cov_col) = if let Some(cp) = &cov_path {
                                    (cp.file_name().unwrap_or_default().to_string_lossy().to_string(), ACCENT_WARM)
                                } else {
                                    ("Tetap cover saat ini".to_string(), text_muted())
                                };
                                ui.add(egui::Label::new(RichText::new(cov_lbl).size(11.5).color(cov_col)).truncate());
                            });

                            if cov_path.is_some() {
                                let clr_b = egui::Button::new(RichText::new("x").size(11.5).color(text_muted()))
                                    .fill(bg_pill())
                                    .corner_radius(CornerRadius::same(12));
                                if ui.add_sized([24.0, 24.0], clr_b).on_hover_text("Batalkan pilihan gambar").clicked() {
                                    cov_path = None;
                                }
                            }

                            let pick_b = egui::Button::new(RichText::new("Pilih Gambar...").size(11.5).color(text_ink()))
                                .fill(bg_pill())
                                .corner_radius(CornerRadius::same(14));
                            let pick_resp = ui.add_sized([pick_w, 26.0], pick_b);
                            if pick_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if pick_resp.clicked() {
                                if let Some(img_file) = rfd::FileDialog::new()
                                    .add_filter("Gambar", &["jpg", "jpeg", "png", "webp"])
                                    .pick_file()
                                {
                                    cov_path = Some(img_file);
                                }
                            }
                        });

                        ui.add_space(12.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let save_b = egui::Button::new(RichText::new("Simpan").size(12.0).color(btn_primary_fg())).fill(btn_primary_bg()).corner_radius(CornerRadius::same(14));
                            if ui.add_sized([82.0, 28.0], save_b).clicked() || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                                do_save_meta = Some((idx, ti.clone(), ar.clone(), al.clone(), cov_path.clone()));
                                close_meta = true;
                            }
                            ui.add_space(6.0);
                            let cancel_b = egui::Button::new(RichText::new("Batal").size(12.0).color(text_muted())).fill(bg_pill()).corner_radius(CornerRadius::same(14));
                            if ui.add_sized([72.0, 28.0], cancel_b).clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                                close_meta = true;
                            }
                            ui.add_space(6.0);
                            let reset_b = egui::Button::new(RichText::new("Reset Tag & Cover").size(11.5).color(Color32::from_rgb(195, 58, 58)))
                                .fill(if is_dark(){Color32::from_rgb(64,34,36)}else{Color32::from_rgb(252,238,238)})
                                .corner_radius(CornerRadius::same(14));
                            if ui.add_sized([122.0, 28.0], reset_b).clicked() {
                                do_reset_meta = Some(idx);
                                close_meta = true;
                            }
                        });
                    });
                });
            edit_meta = if close_meta { None } else { Some((idx, ti, ar, al, cov_path)) };
        }

        let mut do_delete: Option<(usize, bool)> = None;
        if let Some((idx, mut del_file)) = del_confirm {
            let mut close_del = false;
            let t_name = self.tracks.get(idx).map(|t| t.title.clone()).unwrap_or_else(|| "Lagu ini".to_string());
            egui::Area::new(table_id.with("del_modal_area"))
                .order(egui::Order::Foreground)
                .fixed_pos(content_rect.left_top())
                .show(&ctx, |ui| {
                    let (bg_r, _) = ui.allocate_exact_size(content_rect.size(), egui::Sense::click());
                    ui.painter().rect_filled(bg_r, CornerRadius::ZERO, Color32::from_black_alpha(65));
                    let dlg_rect = Rect::from_center_size(bg_r.center(), Vec2::new(370.0, 176.0));
                    paint_3d_shadow(ui.painter(), dlg_rect, 10, 14.0);
                    ui.painter().rect_filled(dlg_rect, CornerRadius::same(10), bg_card());
                    ui.painter().rect_stroke(dlg_rect, CornerRadius::same(10), Stroke::new(1.0, border_line()), egui::StrokeKind::Inside);

                    ui.scope_builder(UiBuilder::new().max_rect(dlg_rect.shrink(18.0)), |ui| {
                        ui.label(RichText::new("Hapus Lagu?").size(15.5).strong().color(text_ink()));
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(&t_name).size(12.5).strong().color(ACCENT_WARM)).truncate());
                        ui.label(RichText::new("Lagu ini akan dihapus dari daftar aplikasi.").size(11.5).color(text_muted()));
                        ui.add_space(10.0);

                        let del_col = if del_file { Color32::from_rgb(195, 58, 58) } else { text_ink() };
                        ui.checkbox(
                            &mut del_file,
                            RichText::new("Hapus sekalian file aslinya dari komputer").size(11.5).color(del_col),
                        );
                        ui.add_space(14.0);

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let del_b = egui::Button::new(RichText::new("Hapus").size(12.0).color(Color32::WHITE))
                                .fill(Color32::from_rgb(195, 58, 58))
                                .corner_radius(CornerRadius::same(14));
                            if ui.add_sized([80.0, 28.0], del_b).clicked() {
                                do_delete = Some((idx, del_file));
                                close_del = true;
                            }
                            ui.add_space(6.0);
                            let cancel_b = egui::Button::new(RichText::new("Batal").size(12.0).color(text_muted()))
                                .fill(bg_pill())
                                .corner_radius(CornerRadius::same(14));
                            if ui.add_sized([72.0, 28.0], cancel_b).clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                                close_del = true;
                            }
                        });
                    });
                });
            del_confirm = if close_del { None } else { Some((idx, del_file)) };
        }

        if let Some((idx, ti, ar, al, cov_path)) = do_save_meta {
            self.update_track_metadata(&ctx, idx, ti, ar, al, cov_path);
        }
        if let Some(idx) = do_reset_meta {
            self.reset_track_metadata(&ctx, idx);
        }
        if let Some((idx, del_file)) = do_delete {
            let file_path = self.tracks.get(idx).map(|t| t.path.clone());
            self.remove_track(idx);
            if del_file {
                if let Some(p) = file_path {
                    let _ = fs::remove_file(p);
                }
            }
        }

        ctx.data_mut(|d| {
            d.insert_temp(pick_pl_id, row_pl_popup);
            d.insert_temp(sub_pl_id, sub_pl_open);
            d.insert_temp(edit_meta_id, edit_meta);
            d.insert_temp(del_conf_id, del_confirm);
        });

        if let Some(p) = toggled_fav {
            self.toggle_favorite(&p);
        }
        if let Some(idx) = clicked_play {
            self.play_from_queue(&ctx, visible_queue, idx);
        }
    }
}