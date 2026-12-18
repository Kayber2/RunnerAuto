//! Per-installation disclosure. Only the current UI session owns the open state.
use super::*;

impl RunnerAutoApp {
    pub(super) fn installation_details(
        &self,
        ui: &mut egui::Ui,
        key: String,
        body: impl FnOnce(&mut egui::Ui),
    ) -> egui::Response {
        let pal = self.pal;
        let id = egui::Id::new(("installed-details", key));
        let mut state =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        // Never inherit an expanded state from persisted egui memory.
        let session = id.with("session");
        state.set_open(ui.data(|d| d.get_temp::<bool>(session)).unwrap_or(false));
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.), egui::Sense::click());
        if response.clicked() {
            state.toggle(ui);
            ui.data_mut(|d| d.insert_temp(session, state.is_open()));
        }
        let open = state.is_open();
        let label = self.tr(
            "Detalhes da instalação",
            "Installation details",
            "Detalles de la instalación",
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, open, label)
        });
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let amount = if self.config.reduce_motion {
            if open {
                1.
            } else {
                0.
            }
        } else {
            state.openness(ui.ctx())
        };
        let color = if response.hovered() || response.has_focus() {
            pal.text_display
        } else {
            pal.text_secondary
        };
        let painter = ui.painter();
        painter.text(
            rect.left_center() + egui::vec2(2., 0.),
            egui::Align2::LEFT_CENTER,
            label.to_uppercase(),
            style::mono(11.),
            color,
        );
        let center = rect.right_center() - egui::vec2(13., 0.);
        let rot = egui::emath::Rot2::from_angle(amount * std::f32::consts::PI);
        let points =
            [(-5., -2.5), (0., 2.5), (5., -2.5)].map(|(x, y)| center + rot * egui::vec2(x, y));
        painter.add(egui::Shape::line(points.to_vec(), Stroke::new(1.7_f32, color)));
        if self.config.reduce_motion {
            if open {
                ui.scope(body);
            }
        } else {
            state.show_body_unindented(ui, body);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collapsed_by_default_independent_and_reversible() {
        for reduced in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let ctx = egui::Context::default();
            let app = RunnerAutoApp::new_with_config(
                &ctx,
                UserConfig {
                    install_root: root.path().into(),
                    reduce_motion: reduced,
                    ..Default::default()
                },
                false,
            );
            let mut now = 0.;
            let mut frame = |click: bool, dt: f64| {
                now += dt;
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800., 600.),
                    )),
                    time: Some(now),
                    ..Default::default()
                };
                if click {
                    let pos = egui::pos2(45., 22.);
                    input.events.push(egui::Event::PointerMoved(pos));
                    for pressed in [true, false] {
                        input.events.push(egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        });
                    }
                }
                let mut visible = [false; 2];
                let mut height = 0.;
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        for (i, key) in ["larp-a", "engine-b"].into_iter().enumerate() {
                            let response = app.installation_details(ui, key.into(), |ui| {
                                visible[i] = true;
                                ui.allocate_space(egui::vec2(100., 100.));
                            });
                            if i == 1 {
                                height = response.rect.top();
                            }
                        }
                    });
                });
                (visible, height)
            };
            let (start, collapsed) = frame(false, 0.016);
            assert_eq!(start, [false, false]);
            let clicked = frame(true, 0.016);
            if reduced {
                assert_eq!(clicked.0, [true, false]);
            }
            let mid = frame(false, 0.025).1;
            let (visible, expanded) = frame(false, 0.5);
            assert_eq!(visible, [true, false]);
            assert!(expanded > collapsed);
            if !reduced {
                assert!(mid > collapsed && mid < expanded);
            }
            let closed = frame(true, 0.016);
            if reduced {
                assert_eq!(closed.0, [false, false]);
            }
            assert_eq!(frame(false, 0.5).0, [false, false]);
        }
    }
}
