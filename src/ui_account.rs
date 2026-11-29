use super::*;

const LANG_OPTIONS: [(&str, &str); 12] = [
    ("romaji", "Romanisasi"),
    ("id", "Indonesia"),
    ("en", "English"),
    ("ja", "Jepang"),
    ("ko", "Korea"),
    ("zh-CN", "Mandarin"),
    ("ms", "Melayu"),
    ("ar", "Arab"),
    ("es", "Spanyol"),
    ("fr", "Prancis"),
    ("de", "Jerman"),
    ("th", "Thailand"),
];

fn normalize_lang_key(raw: &str) -> &str {
    match raw.trim() {
        "Romanji" | "Romaji" | "romaji" => "romaji",
        "Bahasa Indonesia" | "Indonesia" | "id" => "id",
        other => other,
    }
}

fn lang_label(raw: &str) -> String {
    let norm = normalize_lang_key(raw);
    for (code, name) in LANG_OPTIONS {
        if code.eq_ignore_ascii_case(norm) {
            return name.to_string();
        }
    }
    if norm.is_empty() {
        "Pilih Bahasa".to_string()
    } else {
        norm.to_uppercase()
    }
}

fn lang_sample(raw: &str) -> &'static str {
    match normalize_lang_key(raw) {
        "romaji" => "Chotto pinku no bara o",
        "id" => "Sedikit bunga mawar merah muda",
        "en" => "A little pink rose",
        "ja" => "ちょっとピンクのバラを",
        "ko" => "조금 핑크빛 장미를",
        "zh-CN" => "一朵小小的粉红玫瑰",
        "ms" => "Sedikit bunga mawar merah jambu",
        "ar" => "وردة وردية صغيرة",
        "es" => "Una pequeña rosa rosada",
        "fr" => "Une petite rose rose",
        "de" => "Eine kleine rosa Rose",
        "th" => "ดอกกุหลาบสีชมพูเล็กๆ",
        _ => "Contoh baris terjemahan",
    }
}

impl SpatialPlayerApp {
    pub(crate) fn render_account_modal(&mut self, ui: &mut egui::Ui, zone_rect: Rect) {
        let ctx = ui.ctx().clone();
        let modal_anim = ctx.animate_bool_with_time(
            ui.scope_id().with("account_modal_anim"),
            self.account_modal_open,
            0.24,
        );

        if !self.account_modal_open && modal_anim <= 0.01 {
            return;
        }

        let ease = 0.5 - 0.5 * (modal_anim * std::f32::consts::PI).cos();
        let mw = (zone_rect.width() - 48.0).clamp(380.0, 560.0) * (0.96 + 0.04 * ease);
        let mh = (zone_rect.height() - 48.0).clamp(300.0, 460.0) * (0.96 + 0.04 * ease);
        let y_slide = (1.0 - ease) * 18.0;
        let m_pos = Pos2::new(
            zone_rect.center().x - mw * 0.5,
            zone_rect.center().y - mh * 0.5 + y_slide,
        );

        let mut close_modal = false;
        let mut clicked_outside = false;
        let mut modal_rect = Rect::NOTHING;
        let mut pick_avatar: Option<PathBuf> = None;
        let mut clear_avatar = false;
        let mut save_profile = false;
        let mut pick_folder: Option<PathBuf> = None;
        let mut rescan_folder = false;
        let mut confirm_crop = false;
        let mut cancel_crop = false;
        let mut crop_uv: Option<(f32, f32, f32, f32)> = None;
        let mut settings_changed = false;
        let mut ai_key_changed = false;
        let mut do_google_login = false;
        let mut do_google_sync = false;
        let mut do_google_logout = false;
        let pick_lang_id = ui.scope_id().with("acc_lang_picker");
        let mut open_picker: u8 = ctx.data_mut(|d| *d.get_temp_mut_or(pick_lang_id, 0u8));

        egui::Area::new(ui.scope_id().with("account_modal_layer"))
            .order(egui::Order::Foreground)
            .fixed_pos(m_pos)
            .show(&ctx, |ui| {
                ui.set_opacity(ease);
                let (m_rect, _) = ui.allocate_exact_size(Vec2::new(mw, mh), egui::Sense::click());
                modal_rect = m_rect;

                let mut sh_p = ui.painter().clone();
                sh_p.set_opacity(ease);
                paint_3d_shadow(&sh_p, m_rect, 10, 16.0 * ease);
                ui.painter().rect_filled(m_rect, CornerRadius::same(10), bg_card());
                ui.painter().rect_stroke(
                    m_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.0, border_line()),
                    egui::StrokeKind::Inside,
                );

                ui.scope_builder(UiBuilder::new().max_rect(m_rect.shrink(18.0)), |ui| {
                    ui.set_clip_rect(m_rect);

                    // Header modal
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Akun & Pengaturan")
                                    .size(16.0)
                                    .strong()
                                    .color(text_ink()),
                            );
                            ui.label(
                                RichText::new("Kelola profil pengguna, tema aplikasi, dan terjemahan lirik")
                                    .size(11.5)
                                    .color(text_muted()),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (xb_r, xb_resp) =
                                ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
                            let xc = if xb_resp.hovered() { text_ink() } else { text_muted() };
                            ui.painter().line_segment(
                                [xb_r.center() + Vec2::new(-4.0, -4.0), xb_r.center() + Vec2::new(4.0, 4.0)],
                                Stroke::new(1.4, xc),
                            );
                            ui.painter().line_segment(
                                [xb_r.center() + Vec2::new(4.0, -4.0), xb_r.center() + Vec2::new(-4.0, 4.0)],
                                Stroke::new(1.4, xc),
                            );
                            if xb_resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if xb_resp.clicked() && self.account_modal_open {
                                close_modal = true;
                            }
                        });
                    });

                    ui.add_space(12.0);
                    if let Some(crop) = self.avatar_crop.as_mut() {
                        let img_w = crop.raw_img.width().max(1) as f32;
                        let img_h = crop.raw_img.height().max(1) as f32;
                        let box_s = (ui.available_height() - 108.0).clamp(130.0, 220.0);
                        let box_sz = Vec2::splat(box_s);
                        let base_scale = (box_s / img_w).max(box_s / img_h);

                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Potong Foto Profil (1:1) — Geser foto & atur zoom")
                                    .size(12.0)
                                    .strong()
                                    .color(text_ink()),
                            );
                            ui.add_space(10.0);

                            let (br, bresp) = ui.allocate_exact_size(box_sz, egui::Sense::click_and_drag());
                            if bresp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::Grab);
                                let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                                if scroll_y.abs() > 0.2 {
                                    let old_zoom = crop.zoom;
                                    crop.zoom = (crop.zoom * (1.0 + scroll_y * 0.002)).clamp(1.0, 4.0);
                                    crop.pan *= crop.zoom / old_zoom;
                                }
                            }
                            if bresp.dragged() {
                                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                crop.pan += bresp.drag_delta();
                            }

                            let scale = base_scale * crop.zoom;
                            let disp_w = img_w * scale;
                            let disp_h = img_h * scale;
                            let max_pan_x = ((disp_w - box_s) * 0.5).max(0.0);
                            let max_pan_y = ((disp_h - box_s) * 0.5).max(0.0);
                            crop.pan.x = crop.pan.x.clamp(-max_pan_x, max_pan_x);
                            crop.pan.y = crop.pan.y.clamp(-max_pan_y, max_pan_y);

                            let u0 = (0.5 - (box_s * 0.5 + crop.pan.x) / disp_w).clamp(0.0, 1.0);
                            let u1 = (0.5 + (box_s * 0.5 - crop.pan.x) / disp_w).clamp(0.0, 1.0);
                            let v0 = (0.5 - (box_s * 0.5 + crop.pan.y) / disp_h).clamp(0.0, 1.0);
                            let v1 = (0.5 + (box_s * 0.5 - crop.pan.y) / disp_h).clamp(0.0, 1.0);
                            crop_uv = Some((u0, v0, u1, v1));

                            let uv = Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1));
                            ui.painter().rect_filled(br, CornerRadius::same(8), Color32::from_rgb(28, 28, 30));
                            ui.put(
                                br,
                                egui::Image::new((crop.preview_tex.id(), box_sz))
                                    .uv(uv)
                                    .corner_radius(CornerRadius::same(8)),
                            );

                            let p = ui.painter();
                            let grid_col = Color32::from_white_alpha(if bresp.dragged() { 95 } else { 45 });
                            for frac in [1.0 / 3.0, 2.0 / 3.0] {
                                let gx = br.left() + br.width() * frac;
                                let gy = br.top() + br.height() * frac;
                                p.line_segment([Pos2::new(gx, br.top()), Pos2::new(gx, br.bottom())], Stroke::new(0.8, grid_col));
                                p.line_segment([Pos2::new(br.left(), gy), Pos2::new(br.right(), gy)], Stroke::new(0.8, grid_col));
                            }
                            p.circle_stroke(
                                br.center(),
                                box_s * 0.5 - 1.0,
                                Stroke::new(1.4, Color32::from_white_alpha(210)),
                            );
                            p.rect_stroke(
                                br,
                                CornerRadius::same(8),
                                Stroke::new(1.5, ACCENT_WARM),
                                egui::StrokeKind::Inside,
                            );

                            ui.add_space(10.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new((box_s + 70.0).min(ui.available_width()), 24.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(RichText::new("Zoom").size(11.5).color(text_muted())); // <-- YANG DIGANTI MULAI DARI SINI
                                    let old_z = crop.zoom;
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut crop.zoom, 1.0..=4.0)
                                                .show_value(false),
                                        )
                                        .changed()
                                    {
                                        crop.pan *= crop.zoom / old_z;
                                    }
                                    ui.label(RichText::new(format!("{:.1}x", crop.zoom)).size(11.0).color(text_muted()));
                                },
                            );
                        });

                        ui.add_space(10.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let ok_b = egui::Button::new(
                                RichText::new("Potong & Simpan").size(11.5).color(Color32::WHITE),
                            )
                            .fill(ACCENT_WARM)
                            .corner_radius(CornerRadius::same(13));
                            if ui.add_sized([122.0, 28.0], ok_b).clicked() {
                                confirm_crop = true;
                            }

                            ui.add_space(6.0);
                            let can_b = egui::Button::new(
                                RichText::new("Batal").size(11.5).color(text_muted()),
                            )
                            .fill(bg_pill())
                            .corner_radius(CornerRadius::same(13));
                            if ui.add_sized([72.0, 28.0], can_b).clicked() {
                                cancel_crop = true;
                            }

                            ui.add_space(6.0);
                            let rst_b = egui::Button::new(
                                RichText::new("Reset Posisi").size(11.5).color(text_ink()),
                            )
                            .fill(bg_pill())
                            .corner_radius(CornerRadius::same(13));
                            if ui.add_sized([92.0, 28.0], rst_b).clicked() {
                                crop.zoom = 1.0;
                                crop.pan = Vec2::ZERO;
                            }
                        });
                        return;
                    }
                    // Bar Tab (Tab 1: Profil & Akun | Tab 2: Tampilan & Terjemahan)
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let tabs = [(0u8, "Profil", 78.0), (1u8, "Akun & Sync", 104.0), (2u8, "Tampilan & Lirik", 136.0)];
                        for (tid, tlabel, tw) in tabs {
                            let active = self.account_tab == tid;
                            let (tr, tresp) = ui.allocate_exact_size(Vec2::new(tw, 30.0), egui::Sense::click());
                            let bg = if active {
                                btn_primary_bg()
                            } else if tresp.hovered() {
                                bg_hover()
                            } else {
                                bg_pill()
                            };
                            ui.painter().rect_filled(tr, CornerRadius::same(15), bg);
                            ui.painter().text(
                                tr.center(),
                                egui::Align2::CENTER_CENTER,
                                tlabel,
                                egui::FontId::proportional(12.0),
                                if active { btn_primary_fg() } else { text_ink() },
                            );
                            if tresp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if tresp.clicked() && self.account_modal_open {
                                self.account_tab = tid;
                            }
                        }
                    });

                    ui.add_space(10.0);
                    let div_y = ui.cursor().top();
                    ui.painter().line_segment(
                        [Pos2::new(m_rect.left() + 14.0, div_y), Pos2::new(m_rect.right() - 14.0, div_y)],
                        Stroke::new(1.0, border_line()),
                    );

                    // Isi Tab (Kerangka awal sebelum diisi fitur detail)
                    egui::ScrollArea::vertical()
                        .id_salt("account_modal_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if self.account_tab == 0 {
                                // Kartu Profil & Tombol Foto Profil
                                ui.horizontal(|ui| {
                                    let av_sz = Vec2::splat(62.0);
                                    let (av_r, _) = ui.allocate_exact_size(av_sz, egui::Sense::hover());
                                    if let Some(tex) = &self.profile_avatar {
                                        let uv = calc_cover_uv(tex.size_vec2(), av_sz, Vec2::ZERO);
                                        ui.put(
                                            av_r,
                                            egui::Image::new((tex.id(), av_sz))
                                                .uv(uv)
                                                .corner_radius(CornerRadius::same(31)),
                                        );
                                    } else {
                                        ui.painter().circle_filled(av_r.center(), 31.0, btn_primary_bg());
                                        let ch = self
                                            .username
                                            .chars()
                                            .next()
                                            .unwrap_or('U')
                                            .to_uppercase()
                                            .to_string();
                                        ui.painter().text(
                                            av_r.center(),
                                            egui::Align2::CENTER_CENTER,
                                            ch,
                                            egui::FontId::proportional(24.0),
                                            btn_primary_fg(),
                                        );
                                    }
                                    ui.painter().circle_stroke(
                                        av_r.center(),
                                        31.0,
                                        Stroke::new(1.2, border_line()),
                                    );

                                    ui.add_space(14.0);
                                    ui.vertical(|ui| {
                                        let disp_name = if self.username.trim().is_empty() {
                                            "Pengguna"
                                        } else {
                                            self.username.trim()
                                        };
                                        ui.label(
                                            RichText::new(disp_name)
                                                .size(16.0)
                                                .strong()
                                                .color(text_ink()),
                                        );
                                        if !self.user_bio.trim().is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(self.user_bio.trim())
                                                        .size(11.5)
                                                        .color(text_muted()),
                                                )
                                                .truncate(),
                                            );
                                        }
                                                                                if !self.account_email.is_empty() && !self.google_refresh_token.is_empty() {
                                            ui.label(RichText::new(format!("Sinkron akun: {}", self.account_email)).size(10.5).color(ACCENT_WARM));
                                        } else {
                                            ui.label(RichText::new("Profil Lokal (hubungkan di tab Akun & Sync)").size(10.5).color(text_muted()));
                                        }
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            let pick_btn = egui::Button::new(
                                                RichText::new("Ganti Foto").size(11.5).color(btn_primary_fg()),
                                            )
                                            .fill(btn_primary_bg())
                                            .corner_radius(CornerRadius::same(13));
                                            let pr = ui.add_sized([88.0, 26.0], pick_btn);
                                            if pr.hovered() {
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if pr.clicked() {
                                                if let Some(file) = rfd::FileDialog::new()
                                                    .add_filter("Gambar", &["jpg", "jpeg", "png", "webp"])
                                                    .pick_file()
                                                {
                                                    pick_avatar = Some(file);
                                                }
                                            }

                                            if self.profile_avatar.is_some() {
                                                let del_bg = if is_dark() { Color32::from_rgb(64, 34, 36) } else { Color32::from_rgb(252, 238, 238) };
                                                let del_fg = if is_dark() { Color32::from_rgb(240, 120, 120) } else { Color32::from_rgb(195, 58, 58) };
                                                let rst_btn = egui::Button::new(
                                                    RichText::new("Hapus Foto").size(11.5).color(del_fg),
                                                )
                                                .fill(del_bg)
                                                .corner_radius(CornerRadius::same(13));
                                                let rr = ui.add_sized([88.0, 26.0], rst_btn);
                                                if rr.hovered() {
                                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if rr.clicked() {
                                                    clear_avatar = true;
                                                }
                                            }
                                        });
                                    });
                                });

                                ui.add_space(14.0);

                                // Form Username & Status Bio
                                egui::Frame::new()
                                    .fill(bg_subcard())
                                    .corner_radius(CornerRadius::same(8))
                                    .stroke(Stroke::new(1.0, border_line()))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let box_w = (ui.available_width() - 86.0).max(160.0);

                                        ui.horizontal(|ui| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(78.0, 28.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.label(RichText::new("Username").size(12.0).color(text_muted()));
                                                },
                                            );
                                            let (ir, _) = ui.allocate_exact_size(Vec2::new(box_w, 28.0), egui::Sense::hover());
                                            let iid = ui.scope_id().with("acc_username_in");
                                            let hf = ctx.memory(|m| m.has_focus(iid));
                                            ui.painter().rect_filled(ir, CornerRadius::same(6), bg_input());
                                            ui.painter().rect_stroke(
                                                ir,
                                                CornerRadius::same(6),
                                                Stroke::new(1.0, if hf { ACCENT_WARM } else { border_line() }),
                                                egui::StrokeKind::Inside,
                                            );
                                            let tr = Rect::from_min_max(
                                                Pos2::new(ir.left() + 10.0, ir.center().y - 8.0),
                                                Pos2::new(ir.right() - 10.0, ir.center().y + 8.0),
                                            );
                                            ui.scope_builder(UiBuilder::new().max_rect(tr), |ui| {
                                                let resp = ui.add_sized(
                                                    tr.size(),
                                                    egui::TextEdit::singleline(&mut self.username)
                                                        .id(iid)
                                                        .frame(egui::Frame::new())
                                                        .font(egui::FontId::proportional(12.0))
                                                        .hint_text(RichText::new("Nama pengguna...").size(12.0).color(text_muted())),
                                                );
                                                if resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                    save_profile = true;
                                                }
                                            });
                                        });

                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(78.0, 28.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.label(RichText::new("Status / Bio").size(12.0).color(text_muted()));
                                                },
                                            );
                                            let (ir, _) = ui.allocate_exact_size(Vec2::new(box_w, 28.0), egui::Sense::hover());
                                            let iid = ui.scope_id().with("acc_bio_in");
                                            let hf = ctx.memory(|m| m.has_focus(iid));
                                            ui.painter().rect_filled(ir, CornerRadius::same(6), bg_input());
                                            ui.painter().rect_stroke(
                                                ir,
                                                CornerRadius::same(6),
                                                Stroke::new(1.0, if hf { ACCENT_WARM } else { border_line() }),
                                                egui::StrokeKind::Inside,
                                            );
                                            let tr = Rect::from_min_max(
                                                Pos2::new(ir.left() + 10.0, ir.center().y - 8.0),
                                                Pos2::new(ir.right() - 10.0, ir.center().y + 8.0),
                                            );
                                            ui.scope_builder(UiBuilder::new().max_rect(tr), |ui| {
                                                let resp = ui.add_sized(
                                                    tr.size(),
                                                    egui::TextEdit::singleline(&mut self.user_bio)
                                                        .id(iid)
                                                        .frame(egui::Frame::new())
                                                        .font(egui::FontId::proportional(12.0))
                                                        .hint_text(RichText::new("Tulis status atau mood...").size(12.0).color(text_muted())),
                                                );
                                                if resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                    save_profile = true;
                                                }
                                            });
                                        });

                                        ui.add_space(10.0);
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let sbtn = egui::Button::new(
                                                RichText::new("Simpan Profil").size(11.5).color(Color32::WHITE),
                                            )
                                            .fill(ACCENT_WARM)
                                            .corner_radius(CornerRadius::same(13));
                                            let sr = ui.add_sized([104.0, 26.0], sbtn);
                                            if sr.hovered() {
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if sr.clicked() {
                                                save_profile = true;
                                            }
                                        });
                                    }); 

                                ui.add_space(10.0);

                                // Statistik Koleksi Lokal
                                let total_dur: Duration = self.tracks.iter().map(|t| t.duration).sum();
                                ui.horizontal(|ui| {
                                    let card_w = ((ui.available_width() - 16.0) / 3.0).max(90.0);
                                    for (lbl, val) in [
                                        ("Total Lagu", format!("{} ({})", self.tracks.len(), format_duration(total_dur))),
                                        ("Favorit", format!("{} lagu", self.favorites.len())),
                                        ("Playlist", format!("{} daftar", self.playlists.len())),
                                    ] {
                                        egui::Frame::new()
                                            .fill(bg_subcard())
                                            .corner_radius(CornerRadius::same(8))
                                            .stroke(Stroke::new(1.0, border_line()))
                                            .inner_margin(Margin::symmetric(10, 8))
                                            .show(ui, |ui| {
                                                ui.set_min_width(card_w - 22.0);
                                                ui.label(RichText::new(lbl).size(10.5).color(text_muted()));
                                                ui.add(egui::Label::new(RichText::new(val).size(12.5).strong().color(text_ink())).truncate());
                                            });
                                    }
                                });

                                ui.add_space(10.0);

                                // Folder Musik Default & Scan Ulang
                                egui::Frame::new()
                                    .fill(bg_subcard())
                                    .corner_radius(CornerRadius::same(8))
                                    .stroke(Stroke::new(1.0, border_line()))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(RichText::new("Folder Koleksi Musik").size(12.0).strong().color(text_ink()));
                                        let dir_txt = self
                                            .music_folder
                                            .as_ref()
                                            .map(|p| p.to_string_lossy().to_string())
                                            .unwrap_or_else(|| "Belum diatur".to_string());
                                        ui.add(egui::Label::new(RichText::new(dir_txt).size(11.0).color(text_muted())).truncate());
                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            let b_dir = egui::Button::new(RichText::new("Ubah Folder").size(11.5).color(text_ink()))
                                                .fill(bg_pill())
                                                .corner_radius(CornerRadius::same(13));
                                            let dr = ui.add_sized([96.0, 26.0], b_dir);
                                            if dr.hovered() {
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if dr.clicked() {
                                                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                                    pick_folder = Some(folder);
                                                }
                                            }

                                            let b_scan = egui::Button::new(RichText::new("Scan Ulang").size(11.5).color(text_ink()))
                                                .fill(bg_pill())
                                                .corner_radius(CornerRadius::same(13));
                                            let scr = ui.add_sized([88.0, 26.0], b_scan);
                                            if scr.hovered() {
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if scr.clicked() {
                                                rescan_folder = true;
                                            }
                                        });
                                    });
                                                        } else if self.account_tab == 1 {
                                let is_logged_in = !self.account_email.is_empty() && !self.google_refresh_token.is_empty();
                                let (eff_cid, eff_csec) = self.effective_google_creds();
                                let has_creds = !eff_cid.is_empty() && !eff_csec.is_empty();

                                egui::Frame::new().fill(bg_subcard()).corner_radius(CornerRadius::same(8)).stroke(Stroke::new(1.0, border_line())).inner_margin(Margin::same(12)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(if is_logged_in { format!("Akun Google: {}", self.account_email) } else { "Akun Google Belum Terhubung".to_string() }).size(13.5).strong().color(text_ink()));
                                            ui.label(RichText::new(format!("Status: {}", self.cloud_status)).size(11.0).color(if is_logged_in { ACCENT_WARM } else { text_muted() }));
                                        });
                                        if is_logged_in {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let out_b = egui::Button::new(RichText::new("Keluar").size(11.0).color(Color32::from_rgb(220, 90, 90))).fill(bg_pill()).corner_radius(CornerRadius::same(12));
                                                if ui.add_sized([68.0, 26.0], out_b).clicked() && !self.cloud_busy { do_google_logout = true; }
                                            });
                                        }
                                    });
                                    ui.add_space(8.0);
                                    ui.label(RichText::new(format!("ID Perangkat: {}  •  Riwayat putar menunggu sync: {}", self.device_id, self.pending_events_cnt)).size(11.0).color(text_muted()));
                                    ui.add_space(10.0);
                                    if is_logged_in {
                                        ui.horizontal(|ui| {
                                            let sync_b = egui::Button::new(RichText::new(if self.cloud_busy { "Menyinkronkan..." } else { "Sinkronkan Sekarang" }).size(11.5).color(Color32::WHITE)).fill(ACCENT_WARM).corner_radius(CornerRadius::same(13));
                                            if ui.add_sized([150.0, 28.0], sync_b).clicked() && !self.cloud_busy { do_google_sync = true; }
                                            ui.add_space(6.0);
                                            let auto_b = egui::Button::new(RichText::new(if self.auto_sync_enabled { "Auto-Sync: Aktif" } else { "Auto-Sync: Mati" }).size(11.0).color(if self.auto_sync_enabled { btn_primary_fg() } else { text_muted() })).fill(if self.auto_sync_enabled { btn_primary_bg() } else { bg_pill() }).corner_radius(CornerRadius::same(13));
                                            if ui.add_sized([122.0, 28.0], auto_b).clicked() {
                                                self.auto_sync_enabled = !self.auto_sync_enabled;
                                                settings_changed = true;
                                            }
                                        });
                                    } else {
                                        let lb = egui::Button::new(RichText::new(if self.cloud_busy { "Membuka Browser..." } else { "Login dengan Google" }).size(12.0).color(btn_primary_fg())).fill(btn_primary_bg()).corner_radius(CornerRadius::same(14));
                                        if ui.add_sized([164.0, 30.0], lb).clicked() && !self.cloud_busy { do_google_login = true; }
                                    }
                                });
                                ui.add_space(10.0);

                                let show_oauth_id = ui.scope_id().with("show_oauth_cfg");
                                let show_oauth = ctx.data_mut(|d| *d.get_temp_mut_or(show_oauth_id, !has_creds && !is_logged_in));
                                if show_oauth {
                                    egui::Frame::new().fill(bg_subcard()).corner_radius(CornerRadius::same(8)).stroke(Stroke::new(1.0, border_line())).inner_margin(Margin::same(12)).show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let show_g_id = ui.scope_id().with("show_g_sec");
                                        let mut show_g = ctx.data_mut(|d| *d.get_temp_mut_or(show_g_id, false));
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("Kredensial OAuth Kustom (Opsional)").size(12.5).strong().color(text_ink()));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let eb = egui::Button::new(RichText::new(if show_g { "Tutup" } else { "Lihat" }).size(10.5).color(text_ink())).fill(bg_pill()).corner_radius(CornerRadius::same(11));
                                                if ui.add_sized([48.0, 22.0], eb).clicked() { show_g = !show_g; ctx.data_mut(|d| d.insert_temp(show_g_id, show_g)); }
                                            });
                                        });
                                        ui.label(RichText::new("Kosongkan untuk memakai OAuth bawaan aplikasi, atau isi Client ID & Client Secret sendiri.").size(11.0).color(text_muted()));
                                        ui.add_space(8.0);
                                        let bw = (ui.available_width() - 96.0).max(140.0);
                                        for (fid, lbl, val, mask) in [(0u8, "Client ID", &mut self.google_client_id, false), (1u8, "Client Secret", &mut self.google_client_secret, !show_g)] {
                                            ui.horizontal(|ui| {
                                                ui.allocate_ui_with_layout(Vec2::new(88.0, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| { ui.label(RichText::new(lbl).size(11.5).color(text_muted())); });
                                                let (ir, _) = ui.allocate_exact_size(Vec2::new(bw, 26.0), egui::Sense::hover());
                                                let iid = ui.scope_id().with(("g_oauth_in", fid));
                                                ui.painter().rect_filled(ir, CornerRadius::same(6), bg_input());
                                                ui.painter().rect_stroke(ir, CornerRadius::same(6), Stroke::new(1.0, if ctx.memory(|m| m.has_focus(iid)) { ACCENT_WARM } else { border_line() }), egui::StrokeKind::Inside);
                                                let tr = Rect::from_min_max(Pos2::new(ir.left() + 8.0, ir.center().y - 7.0), Pos2::new(ir.right() - 8.0, ir.center().y + 7.0));
                                                ui.scope_builder(UiBuilder::new().max_rect(tr), |ui| {
                                                    if ui.add_sized(tr.size(), egui::TextEdit::singleline(val).id(iid).password(mask).frame(egui::Frame::new()).font(egui::FontId::proportional(11.5))).changed() { settings_changed = true; }
                                                });
                                            });
                                            ui.add_space(6.0);
                                        }
                                    });
                                    ui.add_space(6.0);
                                }
                                let tog_lbl = if show_oauth { "Sembunyikan Kredensial OAuth" } else { "Atur Kredensial OAuth (Opsional)" };
                                if ui.add(egui::Button::new(RichText::new(tog_lbl).size(11.0).color(text_muted())).fill(Color32::TRANSPARENT)).clicked() {
                                    ctx.data_mut(|d| d.insert_temp(show_oauth_id, !show_oauth));
                                }
                                ui.add_space(10.0);
                                egui::Frame::new().fill(bg_subcard()).corner_radius(CornerRadius::same(8)).stroke(Stroke::new(1.0, border_line())).inner_margin(Margin::same(12)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(RichText::new("Cara Kerja Offline-First & 1 Akun = 1 Profil").size(12.0).strong().color(text_ink()));
                                    ui.label(RichText::new("• Riwayat lagu yang diputar (>=20 detik) dicatat lokal walau offline, lalu dikirim ke appDataFolder Google Drive saat online.\n• Perubahan profil (username, foto, bio) tersimpan dengan timestamp sehingga sinkron otomatis di semua perangkat pada akun Google yang sama.").size(11.0).color(text_muted()));
                                });
                            } else {
                                // 1. Pilihan Tema Cerah / Gelap
                                egui::Frame::new()
                                    .fill(bg_subcard())
                                    .corner_radius(CornerRadius::same(8))
                                    .stroke(Stroke::new(1.0, border_line()))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(RichText::new("Tema Tampilan Aplikasi").size(12.5).strong().color(text_ink()));
                                                ui.label(RichText::new("Pilih nuansa terang atau gelap untuk seluruh halaman").size(11.0).color(text_muted()));
                                            });
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                for (is_dark_opt, lbl) in [(true, "Gelap"), (false, "Cerah")] {
                                                    let sel = self.dark_mode == is_dark_opt;
                                                    let btn = egui::Button::new(
                                                        RichText::new(lbl).size(11.5).color(if sel { btn_primary_fg() } else { text_ink() }),
                                                    )
                                                    .fill(if sel { btn_primary_bg() } else { bg_pill() })
                                                    .corner_radius(CornerRadius::same(13));
                                                    let r = ui.add_sized([68.0, 26.0], btn);
                                                    if r.hovered() {
                                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if r.clicked() && self.dark_mode != is_dark_opt {
                                                        self.dark_mode = is_dark_opt;
                                                        settings_changed = true;
                                                    }
                                                }
                                            });
                                        });
                                    });

                                ui.add_space(10.0);

                                // 2. Pengaturan Susunan Terjemahan Lirik (1 Asli + 2 Baris Fleksibel)
                               egui::Frame::new()
                                    .fill(bg_subcard())
                                    .corner_radius(CornerRadius::same(8))
                                    .stroke(Stroke::new(1.0, border_line()))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("Susunan Baris Lirik (Maks. 3 Baris)").size(12.5).strong().color(text_ink()));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let swap_b = egui::Button::new(RichText::new("Tukar 1 <-> 2").size(11.0).color(text_ink()))
                                                    .fill(bg_pill())
                                                    .corner_radius(CornerRadius::same(12));
                                                let sr = ui.add_sized([92.0, 22.0], swap_b);
                                                if sr.hovered() {
                                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                if sr.clicked() {
                                                    std::mem::swap(&mut self.trans_line1_enabled, &mut self.trans_line2_enabled);
                                                    std::mem::swap(&mut self.trans_line1_mode, &mut self.trans_line2_mode);
                                                    settings_changed = true;
                                                }
                                            });
                                        });
                                        ui.add_space(8.0);

                                        // Baris Asli
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("Baris Utama").size(12.0).color(text_ink()));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let (br, _) = ui.allocate_exact_size(Vec2::new(112.0, 24.0), egui::Sense::hover());
                                                ui.painter().rect_filled(br, CornerRadius::same(12), bg_pill());
                                                ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, "Lirik Asli (Aktif)", egui::FontId::proportional(11.0), text_muted());
                                            });
                                        });
                                        ui.add_space(6.0);

                                        // Baris Terjemahan 1 & 2
                                        for row_num in [1u8, 2u8] {
                                            let (enabled, mode_str) = if row_num == 1 {
                                                (&mut self.trans_line1_enabled, &mut self.trans_line1_mode)
                                            } else {
                                                (&mut self.trans_line2_enabled, &mut self.trans_line2_mode)
                                            };

                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(format!("Terjemahan {}", row_num)).size(12.0).color(text_ink()));

                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;

                                                    let on_btn = egui::Button::new(
                                                        RichText::new(if *enabled { "Aktif" } else { "Mati" })
                                                            .size(11.0)
                                                            .color(if *enabled { Color32::WHITE } else { text_muted() }),
                                                    )
                                                    .fill(if *enabled { ACCENT_WARM } else { bg_pill() })
                                                    .corner_radius(CornerRadius::same(12));
                                                    let on_r = ui.add_sized([54.0, 24.0], on_btn);
                                                    if on_r.hovered() {
                                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if on_r.clicked() {
                                                        *enabled = !*enabled;
                                                        if !*enabled && open_picker == row_num {
                                                            open_picker = 0;
                                                        }
                                                        settings_changed = true;
                                                    }

                                                    let lbl_txt = format!("{}  v", lang_label(mode_str));
                                                    let lang_btn = egui::Button::new(
                                                        RichText::new(lbl_txt)
                                                            .size(11.0)
                                                            .color(if *enabled { text_ink() } else { text_muted() }),
                                                    )
                                                    .fill(if open_picker == row_num { bg_hover() } else { bg_input() })
                                                    .stroke(Stroke::new(1.0, border_line()))
                                                    .corner_radius(CornerRadius::same(12));
                                                    let lr = ui.add_sized([126.0, 24.0], lang_btn);
                                                    if lr.hovered() {
                                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if lr.clicked() {
                                                        open_picker = if open_picker == row_num { 0 } else { row_num };
                                                    }
                                                });
                                            });

                                            if open_picker == row_num {
                                                ui.add_space(6.0);
                                                egui::Frame::new()
                                                    .fill(bg_card())
                                                    .corner_radius(CornerRadius::same(6))
                                                    .stroke(Stroke::new(1.0, border_line()))
                                                    .inner_margin(Margin::same(8))
                                                    .show(ui, |ui| {
                                                        ui.set_width(ui.available_width());
                                                        ui.horizontal_wrapped(|ui| {
                                                            ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                                                            let cur_norm = normalize_lang_key(mode_str).to_string();
                                                            for (code, name) in LANG_OPTIONS {
                                                                let is_sel = cur_norm.eq_ignore_ascii_case(code);
                                                                let chip = egui::Button::new(
                                                                    RichText::new(name).size(11.0).color(if is_sel { btn_primary_fg() } else { text_ink() }),
                                                                )
                                                                .fill(if is_sel { btn_primary_bg() } else { bg_pill() })
                                                                .corner_radius(CornerRadius::same(11));
                                                                let cr = ui.add_sized([82.0, 22.0], chip);
                                                                if cr.hovered() {
                                                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                                                }
                                                                if cr.clicked() {
                                                                    *mode_str = code.to_string();
                                                                    *enabled = true;
                                                                    open_picker = 0;
                                                                    settings_changed = true;
                                                                }
                                                            }
                                                        });
                                                        ui.add_space(6.0);
                                                        ui.horizontal(|ui| {
                                                            ui.label(RichText::new("Kode lain:").size(11.0).color(text_muted()));
                                                            let te = ui.add_sized(
                                                                [90.0, 22.0],
                                                                egui::TextEdit::singleline(mode_str)
                                                                    .font(egui::FontId::proportional(11.0))
                                                                    .hint_text("mis. vi / ru"),
                                                            );
                                                            if te.changed() {
                                                                *enabled = true;
                                                                settings_changed = true;
                                                            }
                                                            let done_b = egui::Button::new(RichText::new("Selesai").size(10.5).color(Color32::WHITE))
                                                                .fill(ACCENT_WARM)
                                                                .corner_radius(CornerRadius::same(10));
                                                            if ui.add_sized([60.0, 22.0], done_b).clicked() {
                                                                open_picker = 0;
                                                            }
                                                        });
                                                    });
                                            }
                                            ui.add_space(6.0);
                                        }

                                        ui.add_space(4.0);
                                        ui.label(RichText::new("Pratinjau Susunan (otomatis merapat tanpa jarak kosong):").size(11.0).color(text_muted()));
                                        ui.add_space(4.0); 

                                        // Kotak Pratinjau
                                        egui::Frame::new()
                                            .fill(Color32::from_rgb(38, 44, 52))
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(12, 10))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.spacing_mut().item_spacing.y = 3.0;
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("ちょっとピンクのバラを").size(13.5).strong().color(Color32::WHITE));
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        ui.label(RichText::new("Asli").size(10.0).color(Color32::from_white_alpha(120)));
                                                    });
                                                });
                                                if self.trans_line1_enabled {
                                                    ui.horizontal(|ui| {
                                                        ui.label(RichText::new(lang_sample(&self.trans_line1_mode)).size(12.0).color(Color32::from_white_alpha(205)));
                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            ui.label(RichText::new(format!("Baris 1 • {}", lang_label(&self.trans_line1_mode))).size(10.0).color(Color32::from_white_alpha(110)));
                                                        });
                                                    });
                                                }
                                                if self.trans_line2_enabled {
                                                    ui.horizontal(|ui| {
                                                        ui.label(RichText::new(lang_sample(&self.trans_line2_mode)).size(12.0).color(Color32::from_white_alpha(175)));
                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            ui.label(RichText::new(format!("Baris 2 • {}", lang_label(&self.trans_line2_mode))).size(10.0).color(Color32::from_white_alpha(110)));
                                                        });
                                                    });
                                                }
                                            });
                                    });

                                ui.add_space(10.0);

                                // 3. API Key AI (Opsional - Hybrid A + B)
                                egui::Frame::new()
                                    .fill(bg_subcard())
                                    .corner_radius(CornerRadius::same(8))
                                    .stroke(Stroke::new(1.0, border_line()))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let show_key_id = ui.scope_id().with("show_ai_key");
                                        let mut show_key = ctx.data_mut(|d| *d.get_temp_mut_or(show_key_id, false));
                                        let mode_txt = if self.ai_api_key.trim().is_empty() {
                                            "Aktif: Google Translate Cepat"
                                        } else if self.ai_api_key.trim().starts_with("AIza") { "Aktif: AI Gemini + Fallback Google" } else if self.ai_api_key.trim().starts_with("sk-or-") { "Aktif: AI OpenRouter + Fallback Google" } else if self.ai_api_key.trim().starts_with("sk-") { "Aktif: AI OpenAI + Fallback Google" } else { "Aktif: AI Groq + Fallback Google" };

                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("Terjemahan AI (Opsional)").size(12.5).strong().color(text_ink()));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.label(RichText::new(mode_txt).size(10.5).color(ACCENT_WARM));
                                            });
                                        });
                                        ui.label(
                                            RichText::new("Kosongkan untuk Google Translate cepat. Isi API Key Groq (gsk_...), Gemini (AIza...), OpenRouter (sk-or-...), atau OpenAI (sk-...).")
                                                .size(11.0)
                                                .color(text_muted()),
                                        );
                                        ui.add_space(8.0);

                                        ui.horizontal(|ui| {
                                            let has_txt = !self.ai_api_key.trim().is_empty();
                                            let btns_w = if has_txt { 182.0 } else { 126.0 };
                                            let in_w = (ui.available_width() - btns_w).max(120.0);
                                            let (ir, _) = ui.allocate_exact_size(Vec2::new(in_w, 28.0), egui::Sense::hover());
                                            let iid = ui.scope_id().with("acc_ai_key_in");
                                            let hf = ctx.memory(|m| m.has_focus(iid));
                                            ui.painter().rect_filled(ir, CornerRadius::same(6), bg_input());
                                            ui.painter().rect_stroke(
                                                ir,
                                                CornerRadius::same(6),
                                                Stroke::new(1.0, if hf { ACCENT_WARM } else { border_line() }),
                                                egui::StrokeKind::Inside,
                                            );
                                            let tr = Rect::from_min_max(
                                                Pos2::new(ir.left() + 10.0, ir.center().y - 8.0),
                                                Pos2::new(ir.right() - 10.0, ir.center().y + 8.0),
                                            );
                                            ui.scope_builder(UiBuilder::new().max_rect(tr), |ui| {
                                                let resp = ui.add_sized(
                                                    tr.size(),
                                                    egui::TextEdit::singleline(&mut self.ai_api_key)
                                                        .id(iid)
                                                        .password(!show_key)
                                                        .frame(egui::Frame::new())
                                                        .font(egui::FontId::proportional(11.5))
                                                        .hint_text(RichText::new("Tempel gsk_... / AIza... / sk-or-...").size(11.5).color(text_muted())),
                                                );
                                                if resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                    self.ai_api_key = self.ai_api_key.trim().to_string();
                                                    ai_key_changed = true;
                                                    settings_changed = true;
                                                }
                                            });

                                            let eye_b = egui::Button::new(
                                                RichText::new(if show_key { "Tutup" } else { "Lihat" }).size(11.0).color(text_ink()),
                                            )
                                            .fill(bg_pill())
                                            .corner_radius(CornerRadius::same(13));
                                            if ui.add_sized([48.0, 26.0], eye_b).clicked() {
                                                show_key = !show_key;
                                                ctx.data_mut(|d| d.insert_temp(show_key_id, show_key));
                                            }

                                            let apply_b = egui::Button::new(
                                                RichText::new("Terapkan").size(11.0).color(Color32::WHITE),
                                            )
                                            .fill(ACCENT_WARM)
                                            .corner_radius(CornerRadius::same(13));
                                            if ui.add_sized([68.0, 26.0], apply_b).clicked() {
                                                self.ai_api_key = self.ai_api_key.trim().to_string();
                                                ai_key_changed = true;
                                                settings_changed = true;
                                            }

                                            if has_txt {
                                                let clr_b = egui::Button::new(
                                                    RichText::new("Hapus").size(11.0).color(Color32::from_rgb(220, 90, 90)),
                                                )
                                                .fill(bg_pill())
                                                .corner_radius(CornerRadius::same(13));
                                                if ui.add_sized([52.0, 26.0], clr_b).clicked() {
                                                    self.ai_api_key.clear();
                                                    ai_key_changed = true;
                                                    settings_changed = true;
                                                }
                                            }
                                        });
                                    });
                            }
                        });
                });
            });

        if self.account_modal_open && ctx.input(|i| i.pointer.primary_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !modal_rect.contains(pos) {
                    clicked_outside = true;
                }
            }
        }
        if close_modal || clicked_outside {
            self.account_modal_open = false;
        }

        if !self.account_modal_open || cancel_crop {
            self.avatar_crop = None;
        }
        if confirm_crop {
            if let (Some(crop), Some((u0, v0, u1, v1))) = (self.avatar_crop.take(), crop_uv) {
                let iw = crop.raw_img.width().max(1) as f32;
                let ih = crop.raw_img.height().max(1) as f32;
                let cx = (u0 * iw).round().clamp(0.0, iw - 1.0) as u32;
                let cy = (v0 * ih).round().clamp(0.0, ih - 1.0) as u32;
                let cw = ((u1 - u0) * iw).round().max(1.0).min(iw - cx as f32) as u32;
                let ch = ((v1 - v0) * ih).round().max(1.0).min(ih - cy as f32) as u32;
                let side = cw.min(ch).max(1);
                let cropped = crop.raw_img.crop_imm(cx, cy, side, side);
                self.save_cropped_avatar(&ctx, cropped);
            }
        }
        ctx.data_mut(|d| d.insert_temp(pick_lang_id, if self.account_modal_open { open_picker } else { 0 }));
        if settings_changed {
            self.save_user_data();
        }
        if ai_key_changed {
            self.trans_cache.clear();
            self.trans_in_flight.clear();
            self.push_toast(if self.ai_api_key.is_empty() {
                "Mode terjemahan: Google Translate".to_string()
            } else {
                "API Key AI disimpan — menerjemahkan ulang...".to_string()
            });
        }
        if do_google_login {
            self.save_user_data();
            self.trigger_google_login();
        } else if do_google_sync {
            self.flush_listen_event();
            self.trigger_drive_sync(false);
        } else if do_google_logout {
            self.logout_google_account();
        }
        if let Some(src) = pick_avatar {
            self.open_avatar_crop(&ctx, &src);
        }
        if clear_avatar {
            self.clear_profile_avatar();
        }
        if save_profile {
            if self.username.trim().is_empty() {
                self.username = "Pengguna".to_string();
            } else {
                self.username = self.username.trim().to_string();
            }
            self.user_bio = self.user_bio.trim().to_string();
            self.profile_updated_at = cloud_sync::now_secs();
            self.save_user_data();
            self.push_toast("Profil berhasil disimpan".to_string());
        }
        if let Some(folder) = pick_folder {
            let cur_p = self.current_index.and_then(|i| self.tracks.get(i)).map(|t| t.path.clone());
            self.music_folder = Some(folder.clone());
            self.scan_folder(&folder);
            self.tracks.retain(|t| !self.hidden_tracks.contains(&t.path));
            self.current_index = cur_p.and_then(|cp| self.tracks.iter().position(|t| t.path == cp));
            self.play_queue = (0..self.tracks.len()).collect();
            self.refresh_missing_metadata();
            self.save_user_data();
        } else if rescan_folder {
            if let Some(folder) = self.music_folder.clone() {
                let cur_p = self.current_index.and_then(|i| self.tracks.get(i)).map(|t| t.path.clone());
                self.scan_folder(&folder);
                self.tracks.retain(|t| !self.hidden_tracks.contains(&t.path));
                self.current_index = cur_p.and_then(|cp| self.tracks.iter().position(|t| t.path == cp));
                self.play_queue = (0..self.tracks.len()).collect();
                self.refresh_missing_metadata();
            }
        }
    }
}