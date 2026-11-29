use super::*;

impl SpatialPlayerApp {
    pub(crate) fn render_equalizer(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Equalizer & Audio DSP").size(20.0).strong().color(text_ink()));
            ui.add_space(16.0);
            if ui.checkbox(&mut self.eq_enabled, RichText::new("Aktifkan DSP").color(text_ink())).changed() {
                self.sync_eq_to_audio();
            }
        });
        ui.add_space(12.0);

        ui.horizontal_wrapped(|ui| {
            let presets: [(&'static str, [f32; 10], f32, f32); 6] = [
                ("Flat", [0.0; 10], 0.0, 0.0),
                ("Bass", [6.0, 5.5, 4.0, 1.5, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0], 6.0, 1.5),
                ("Rock", [4.5, 3.5, 1.5, -1.0, -1.5, 0.5, 2.5, 4.0, 5.0, 5.0], 2.5, 2.5),
                ("Pop", [-1.0, 1.5, 3.5, 4.0, 2.5, 0.0, -1.0, 1.0, 2.5, 3.0], 1.5, 1.0),
                ("Jazz", [3.0, 2.0, 1.0, 2.0, -1.5, -1.5, 0.0, 1.5, 3.0, 3.5], 1.0, 1.5),
                ("Vocal", [-2.0, -1.5, 0.0, 2.5, 4.5, 4.5, 3.0, 1.5, 0.0, -1.0], -1.0, 1.0),
            ];
            for (name, bands, bass, treble) in presets {
                let sel = self.active_preset == name;
                let btn = egui::Button::new(
                    RichText::new(name).color(if sel { btn_primary_fg() } else { text_ink() }),
                )
                .fill(if sel { btn_primary_bg() } else { bg_card() });
                if ui.add(btn).clicked() {
                    self.apply_preset(name, bands, bass, treble);
                }
            }
        });
        ui.add_space(14.0);

        egui::Frame::new()
            .fill(bg_card())
            .corner_radius(CornerRadius::same(6))
            .stroke(Stroke::new(1.0, border_line()))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Preamp").size(12.0).color(text_muted()));
                    if ui.add(egui::Slider::new(&mut self.preamp_db, -12.0..=12.0).suffix(" dB")).changed() {
                        self.sync_eq_to_audio();
                    }
                    ui.add_space(14.0);
                    ui.label(RichText::new("Bass").size(12.0).color(text_muted()));
                    if ui.add(egui::Slider::new(&mut self.bass_db, -12.0..=12.0).suffix(" dB")).changed() {
                        self.active_preset = "Custom";
                        self.sync_eq_to_audio();
                    }
                    ui.add_space(14.0);
                    ui.label(RichText::new("Treble").size(12.0).color(text_muted()));
                    if ui.add(egui::Slider::new(&mut self.treble_db, -12.0..=12.0).suffix(" dB")).changed() {
                        self.active_preset = "Custom";
                        self.sync_eq_to_audio();
                    }
                });
            });

        ui.add_space(16.0);

        egui::Frame::new()
            .fill(bg_card())
            .corner_radius(CornerRadius::same(6))
            .stroke(Stroke::new(1.0, border_line()))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let band_w = ((ui.available_width() - 18.0) / 10.0).max(36.0);
                    for i in 0..10 {
                        ui.allocate_ui_with_layout(
                            Vec2::new(band_w, 210.0),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                ui.label(RichText::new(format!("{:+.0}", self.bands_db[i])).size(10.5).color(text_muted()));
                                ui.style_mut().spacing.slider_width = 160.0;
                                if ui.add(egui::Slider::new(&mut self.bands_db[i], -12.0..=12.0).vertical().show_value(false)).changed() {
                                    self.active_preset = "Custom";
                                    self.sync_eq_to_audio();
                                }
                                ui.label(RichText::new(EQ_LABELS[i]).size(11.0).strong().color(text_ink()));
                            },
                        );
                    }
                });
            });
    }
}