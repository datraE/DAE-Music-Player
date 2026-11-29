use super::*;

impl SpatialPlayerApp {
    pub(crate) fn render_download_modal(
        &mut self,
        ui: &mut egui::Ui,
        content_rect: Rect,
        dl_modal_open: &mut bool,
        thumb_budget: &mut usize,
    ) {
        let ctx = ui.ctx().clone();
        let row_dt = ctx.input(|i| i.stable_dt).min(0.04);
        for prog in self.just_finished_rows.values_mut() {
            *prog += row_dt;
        }
        self.just_finished_rows.retain(|_, prog| *prog < 0.55);

        let modal_anim = ctx.animate_bool_with_time(
            ui.scope_id().with("dl_modal_anim"),
            *dl_modal_open,
            0.24,
        );

        if *dl_modal_open || modal_anim > 0.01 {
            let ease = 0.5 - 0.5 * (modal_anim * std::f32::consts::PI).cos();
            let mw = (content_rect.width() - 48.0).clamp(380.0, 560.0) * (0.96 + 0.04 * ease);
            let mh = (content_rect.height() - 48.0).clamp(260.0, 440.0) * (0.96 + 0.04 * ease);
            let y_slide = (1.0 - ease) * 18.0;
            let m_pos = Pos2::new(
                content_rect.center().x - mw * 0.5,
                content_rect.center().y - mh * 0.5 + y_slide,
            );

            let mut queue_one_idx: Option<usize> = None;
            let mut queue_artist: Option<String> = None;
            let mut trigger_all = false;
            let mut stop_all = false;
            let mut close_dl = false;

            let is_busy = !self.scrape_in_flight.is_empty() || !self.artist_in_flight.is_empty();
            let has_missing = !self.missing_map.is_empty() || !self.missing_artists.is_empty();
            let stop_anim = ctx.animate_bool_with_time(
                ui.scope_id().with("dl_stop_btn_anim"),
                is_busy,
                0.25,
            );
            let btn_vis = ctx.animate_bool_with_time(
                ui.scope_id().with("dl_action_vis"),
                is_busy || has_missing,
                0.22,
            );

            let target_batch_pct = if is_busy && self.scrape_batch_total > 0 {
                let in_flight_sum: f32 = self
                    .scrape_in_flight
                    .iter()
                    .map(|p| *self.scrape_progress.get(p).unwrap_or(&0) as f32 / 100.0)
                    .sum();
                ((self.scrape_batch_done as f32 + in_flight_sum)
                    / self.scrape_batch_total as f32)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dt = ctx.input(|i| i.stable_dt).min(0.05);
            let batch_smooth_id = ui.scope_id().with("dl_batch_pct_smooth");
            let mut smooth_batch_pct = ctx.data_mut(|d| *d.get_temp_mut_or(batch_smooth_id, 0.0_f32));
            if is_busy {
                smooth_batch_pct += (target_batch_pct - smooth_batch_pct) * (1.0 - (-dt * 10.0).exp());
            } else {
                smooth_batch_pct = 0.0;
            }
            ctx.data_mut(|d| d.insert_temp(batch_smooth_id, smooth_batch_pct));

            egui::Area::new(ui.scope_id().with("dl_modal_layer"))
                .order(egui::Order::Foreground)
                .fixed_pos(m_pos)
                .show(&ctx, |ui| {
                    ui.set_opacity(ease);
                    let (m_rect, _) = ui.allocate_exact_size(Vec2::new(mw, mh), egui::Sense::click());
                    let mut sh_p = ui.painter().clone();
                    sh_p.set_opacity(ease);
                    paint_3d_shadow(&sh_p, m_rect, 10, 16.0 * ease);
                    ui.painter().rect_filled(m_rect, CornerRadius::same(10), bg_card());
                    ui.painter().rect_stroke(m_rect, CornerRadius::same(10), Stroke::new(1.0, border_line()), egui::StrokeKind::Inside);

                    ui.scope_builder(UiBuilder::new().max_rect(m_rect.shrink(18.0)), |ui| {
                        ui.set_clip_rect(m_rect);

                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Lengkapi Metadata & Lirik").size(16.0).strong().color(text_ink()));
                                let sub_txt = if is_busy {
                                    format!(
                                        "Mengunduh {} lagu & {} artis ({:.0}%)...",
                                        self.scrape_in_flight.len(),
                                        self.artist_in_flight.len(),
                                        smooth_batch_pct * 100.0
                                    )
                                } else if !has_missing {
                                    "Semua lagu, lirik, dan info artis sudah lengkap!".to_string()
                                } else {
                                    format!("{} lagu & {} artis belum lengkap", self.missing_map.len(), self.missing_artists.len())
                                };
                                ui.label(RichText::new(sub_txt).size(11.5).color(if is_busy { ACCENT_WARM } else { text_muted() }));
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (xb_r, xb_resp) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                                let xc = if xb_resp.hovered() { text_ink() } else { text_muted() };
                                ui.painter().line_segment([xb_r.center() + Vec2::new(-4.0, -4.0), xb_r.center() + Vec2::new(4.0, 4.0)], Stroke::new(1.4, xc));
                                ui.painter().line_segment([xb_r.center() + Vec2::new(4.0, -4.0), xb_r.center() + Vec2::new(-4.0, 4.0)], Stroke::new(1.4, xc));
                                if xb_resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if xb_resp.clicked() && *dl_modal_open {
                                    close_dl = true;
                                }

                                ui.add_space(6.0);
                                if btn_vis > 0.01 {
                                    let bw = 124.0 + (76.0 - 124.0) * stop_anim;
                                    let base_bg = lerp_color(ACCENT_WARM, Color32::from_rgb(195, 58, 58), stop_anim);
                                    let (br, bresp) = ui.allocate_exact_size(Vec2::new(bw, 28.0), egui::Sense::click());
                                    let fill_bg = if bresp.hovered() { lerp_color(base_bg, Color32::WHITE, 0.12) } else { base_bg };
                                    let mut bp = ui.painter().clone();
                                    bp.set_opacity(ease * btn_vis);
                                    bp.rect_filled(br, CornerRadius::same(14), fill_bg);
                                    if stop_anim < 0.5 {
                                        let a = ((1.0 - stop_anim * 2.0) * ease * btn_vis * 255.0) as u8;
                                        bp.text(
                                            br.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "Download Semua",
                                            egui::FontId::proportional(11.5),
                                            Color32::from_rgba_unmultiplied(255, 255, 255, a),
                                        );
                                    } else {
                                        let a = ((stop_anim - 0.5) * 2.0 * ease * btn_vis * 255.0) as u8;
                                        bp.text(
                                            br.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "Stop",
                                            egui::FontId::proportional(11.5),
                                            Color32::from_rgba_unmultiplied(255, 255, 255, a),
                                        );
                                    }
                                    if bresp.hovered() {
                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if bresp.clicked() && *dl_modal_open {
                                        if is_busy {
                                            stop_all = true;
                                        } else if has_missing {
                                            trigger_all = true;
                                        }
                                    }
                                }
                            });
                        });

                        ui.add_space(10.0);
                        let div_y = ui.cursor().top();
                        let div_l = Pos2::new(m_rect.left() + 14.0, div_y);
                        let div_r = Pos2::new(m_rect.right() - 14.0, div_y);
                        ui.painter().line_segment([div_l, div_r], Stroke::new(1.0, border_line()));
                        if is_busy && smooth_batch_pct > 0.005 {
                            let prog_x = div_l.x + (div_r.x - div_l.x) * smooth_batch_pct;
                            ui.painter().line_segment(
                                [div_l, Pos2::new(prog_x, div_y)],
                                Stroke::new(2.2, ACCENT_WARM),
                            );
                        }
                        ui.add_space(8.0);

                        let missing_indices: Vec<usize> = self
                            .tracks
                            .iter()
                            .enumerate()
                            .filter(|(_, t)| {
                                self.missing_map.contains_key(&t.path)
                                    || self.scrape_in_flight.contains(&t.path)
                                    || self.just_finished_rows.contains_key(&t.path)
                            })
                            .map(|(i, _)| i)
                            .collect();

                        let mut missing_arts = self.missing_artists.clone();
                        for a in &self.artist_in_flight {
                            if !missing_arts.iter().any(|x| x.eq_ignore_ascii_case(a)) {
                                missing_arts.push(a.clone());
                            }
                        }

                        if missing_indices.is_empty() && missing_arts.is_empty() {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new("Semua metadata, lirik, dan info artis sudah lengkap!").size(13.0).color(text_muted()));
                            });
                            return;
                        }

                        egui::ScrollArea::vertical()
                            .id_salt("dl_modal_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let scroll_clip = ui.clip_rect();
                                let row_w = ui.available_width();
                                for idx in missing_indices {
                                    let t = self.tracks[idx].clone();
                                    let info = self.missing_map.get(&t.path).cloned();
                                    let note = self.scrape_notes.get(&t.path).cloned();
                                    let in_flight = self.scrape_in_flight.contains(&t.path);
                                    let fin_elapsed = self.just_finished_rows.get(&t.path).copied();
                                    let is_finishing = fin_elapsed.is_some();

                                    let collapse = match fin_elapsed {
                                        Some(el) if el > 0.22 => (1.0 - (el - 0.22) / 0.33).clamp(0.0, 1.0),
                                        _ => 1.0,
                                    };
                                    let row_h = (52.0 * collapse).max(1.0);

                                    let (r, _) = ui.allocate_exact_size(Vec2::new(row_w, row_h), egui::Sense::hover());
                                    if !r.intersects(scroll_clip) || collapse < 0.04 {
                                        continue;
                                    }

                                    let row_alpha = ease * collapse;
                                    let thumb = self.get_or_load_thumb(&ctx, &t.path, thumb_budget);

                                    ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                                        ui.set_opacity(row_alpha);
                                        ui.set_clip_rect(r.intersect(scroll_clip));
                                        ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(0.8, divider_line()));

                                        let inner = r.shrink2(Vec2::new(4.0, 6.0 * collapse));
                                        let r_left = Rect::from_min_max(inner.left_top(), Pos2::new((inner.right() - 114.0).max(inner.left() + 118.0), inner.bottom()));
                                        let r_right = Rect::from_min_max(Pos2::new(r_left.right() + 6.0, inner.top()), inner.right_bottom());

                                        ui.scope_builder(UiBuilder::new().max_rect(r_left), |ui| {
                                            ui.set_clip_rect(r_left.intersect(scroll_clip));
                                            ui.horizontal_centered(|ui| {
                                                let cov_sz = Vec2::splat(34.0);
                                                if let Some(tex) = &thumb {
                                                    let uv = calc_cover_uv(tex.size_vec2(), cov_sz, Vec2::ZERO);
                                                    ui.add(egui::Image::new((tex.id(), cov_sz)).uv(uv).corner_radius(CornerRadius::same(6)));
                                                } else {
                                                    let (cr, _) = ui.allocate_exact_size(cov_sz, egui::Sense::hover());
                                                    ui.painter().rect_filled(cr, CornerRadius::same(6), Color32::from_rgb(76, 78, 82));
                                                    let ch = t.title.chars().next().unwrap_or('M').to_uppercase().to_string();
                                                    ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::proportional(13.0), Color32::WHITE);
                                                }
                                                ui.add_space(10.0);
                                                ui.vertical(|ui| {
                                                    ui.add(egui::Label::new(RichText::new(&t.title).size(12.5).strong().color(text_ink())).truncate());
                                                    let status_txt = if is_finishing {
                                                        "Lengkap! (100%)".to_string()
                                                    } else if let Some(n) = &note {
                                                        n.clone()
                                                    } else if let Some(inf) = &info {
                                                        format!("Kurang: {}", inf.summary())
                                                    } else {
                                                        "Siap diperbarui".to_string()
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(status_txt)
                                                                .size(10.5)
                                                                .color(if in_flight || is_finishing { ACCENT_WARM } else { text_muted() }),
                                                        )
                                                        .truncate(),
                                                    );
                                                });
                                            });
                                        });

                                        ui.scope_builder(UiBuilder::new().max_rect(r_right), |ui| {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.add_space(14.0);

                                                let active_proc = in_flight || is_finishing;
                                                let row_btn_anim = ctx.animate_bool_with_time(
                                                    ui.scope_id().with(("dl_row_btn_anim", idx)),
                                                    active_proc,
                                                    0.22,
                                                );
                                                let target_pct = if is_finishing {
                                                    100.0
                                                } else if in_flight {
                                                    *self.scrape_progress.get(&t.path).unwrap_or(&0) as f32
                                                } else {
                                                    0.0
                                                };
                                                let pct_id = ui.scope_id().with(("dl_row_pct", idx));
                                                let mut disp_pct = ctx.data_mut(|d| *d.get_temp_mut_or(pct_id, 0.0_f32));
                                                if active_proc {
                                                    disp_pct += (target_pct - disp_pct) * (1.0 - (-dt * 12.0).exp());
                                                } else {
                                                    disp_pct = 0.0;
                                                }
                                                ctx.data_mut(|d| d.insert_temp(pct_id, disp_pct));

                                                let bw = 86.0 + 10.0 * row_btn_anim;
                                                let (br, bresp) = ui.allocate_exact_size(Vec2::new(bw, 26.0), egui::Sense::click());
                                                let pill_bg = lerp_color(btn_primary_bg(), if is_dark() { Color32::from_rgb(56, 48, 38) } else { Color32::from_rgb(245, 240, 232) }, row_btn_anim);
                                                let pill_bg = if !active_proc && bresp.hovered() {
                                                    lerp_color(pill_bg, ACCENT_WARM, 0.35)
                                                } else {
                                                    pill_bg
                                                };

                                                let mut bp = ui.painter().clone();
                                                bp.set_opacity(row_alpha);
                                                bp.rect_filled(br, CornerRadius::same(13), pill_bg);

                                                if row_btn_anim > 0.05 {
                                                    let clip_p = bp.with_clip_rect(br);
                                                    if disp_pct > 1.0 {
                                                        let fill_w = (br.width() * (disp_pct / 100.0)).clamp(0.0, br.width());
                                                        let fill_rect = Rect::from_min_size(br.left_top(), Vec2::new(fill_w, br.height()));
                                                        clip_p.rect_filled(
                                                            fill_rect,
                                                            CornerRadius::same(13),
                                                            Color32::from_rgba_unmultiplied(205, 132, 62, (52.0 * row_btn_anim * row_alpha) as u8),
                                                        );
                                                    } else if in_flight {
                                                        let phase = ((ctx.input(|i| i.time) as f32) * 1.1).fract();
                                                        let sx = br.left() - 28.0 + (br.width() + 56.0) * phase;
                                                        let shim_rect = Rect::from_min_size(Pos2::new(sx, br.top()), Vec2::new(28.0, br.height()));
                                                        clip_p.rect_filled(
                                                            shim_rect,
                                                            CornerRadius::same(8),
                                                            Color32::from_rgba_unmultiplied(205, 132, 62, (28.0 * row_btn_anim * row_alpha) as u8),
                                                        );
                                                    }
                                                }

                                                if row_btn_anim < 0.5 {
                                                    let a = ((1.0 - row_btn_anim * 2.0) * row_alpha * 255.0) as u8;
                                                    let fg = btn_primary_fg();
                                                    bp.text(
                                                        br.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        "Download",
                                                        egui::FontId::proportional(11.0),
                                                        Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), a),
                                                    );
                                                } else {
                                                    let a = ((row_btn_anim - 0.5) * 2.0 * row_alpha * 255.0) as u8;
                                                    let lbl = if is_finishing {
                                                        "Selesai 100%".to_string()
                                                    } else {
                                                        format!("Proses {:.0}%", disp_pct)
                                                    };
                                                    bp.text(
                                                        br.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        lbl,
                                                        egui::FontId::proportional(11.0),
                                                        Color32::from_rgba_unmultiplied(ACCENT_WARM.r(), ACCENT_WARM.g(), ACCENT_WARM.b(), a),
                                                    );
                                                }

                                                if !active_proc && bresp.hovered() {
                                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if !active_proc && bresp.clicked() && *dl_modal_open {
                                                    queue_one_idx = Some(idx);
                                                }
                                            });
                                        });
                                    });
                                }

                                if !missing_arts.is_empty() {
                                    ui.add_space(6.0);
                                    ui.label(RichText::new("Info & Foto Profil Artis").size(11.5).strong().color(ACCENT_WARM));
                                    ui.add_space(4.0);
                                    for art_name in missing_arts {
                                        let in_flight = self.artist_in_flight.iter().any(|a| a.eq_ignore_ascii_case(&art_name));
                                        let (r, _) = ui.allocate_exact_size(Vec2::new(row_w, 50.0), egui::Sense::hover());
                                        if !r.intersects(scroll_clip) {
                                            continue;
                                        }
                                        ui.painter().line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(0.8, divider_line()));
                                        let inner = r.shrink2(Vec2::new(4.0, 6.0));
                                        let r_left = Rect::from_min_max(inner.left_top(), Pos2::new((inner.right() - 114.0).max(inner.left() + 118.0), inner.bottom()));
                                        let r_right = Rect::from_min_max(Pos2::new(r_left.right() + 6.0, inner.top()), inner.right_bottom());

                                        ui.scope_builder(UiBuilder::new().max_rect(r_left), |ui| {
                                            ui.set_clip_rect(r_left.intersect(scroll_clip));
                                            ui.horizontal_centered(|ui| {
                                                let (cr, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                                                ui.painter().circle_filled(cr.center(), 17.0, Color32::from_rgb(76, 78, 86));
                                                let ch = art_name.chars().next().unwrap_or('A').to_uppercase().to_string();
                                                ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::proportional(13.0), Color32::WHITE);
                                                ui.add_space(10.0);
                                                ui.vertical(|ui| {
                                                    ui.add(egui::Label::new(RichText::new(&art_name).size(12.5).strong().color(text_ink())).truncate());
                                                    let st = if in_flight { "Mengunduh PP & info artis..." } else { "Kurang: Foto Profil & Info Artis" };
                                                    ui.label(RichText::new(st).size(10.5).color(if in_flight { ACCENT_WARM } else { text_muted() }));
                                                });
                                            });
                                        });

                                        ui.scope_builder(UiBuilder::new().max_rect(r_right), |ui| {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.add_space(14.0);
                                                let (br, bresp) = ui.allocate_exact_size(Vec2::new(88.0, 26.0), egui::Sense::click());
                                                let bg = if in_flight {
                                                    if is_dark() { Color32::from_rgb(56, 48, 38) } else { Color32::from_rgb(245, 240, 232) }
                                                } else if bresp.hovered() {
                                                    lerp_color(btn_primary_bg(), ACCENT_WARM, 0.35)
                                                } else {
                                                    btn_primary_bg()
                                                };
                                                ui.painter().rect_filled(br, CornerRadius::same(13), bg);
                                                let fg = if in_flight { ACCENT_WARM } else { btn_primary_fg() };
                                                ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, if in_flight { "Proses..." } else { "Download" }, egui::FontId::proportional(11.0), fg);
                                                if !in_flight && bresp.hovered() {
                                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if !in_flight && bresp.clicked() && *dl_modal_open {
                                                    queue_artist = Some(art_name.clone());
                                                }
                                            });
                                        });
                                    }
                                }
                            });
                    });
                });

            if *dl_modal_open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                close_dl = true;
            }
            if close_dl {
                *dl_modal_open = false;
            }
            if stop_all {
                self.scrape_cancel.store(true, Ordering::Relaxed);
                self.scrape_in_flight.clear();
                self.artist_in_flight.clear();
                self.scrape_progress.clear();
                self.scrape_batch_total = 0;
                self.scrape_batch_done = 0;
            } else if trigger_all {
                self.queue_scrape_all();
            } else if let Some(qi) = queue_one_idx {
                self.queue_scrape_track(qi);
            } else if let Some(art_n) = queue_artist {
                self.queue_scrape_artist(art_n);
            }
        }
    }
}