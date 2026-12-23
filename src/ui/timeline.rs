use eframe::egui::{self, Align2, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use super::theme::Palette;
use nzn_trim::{models::Range, utils::time};

#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Start,
    End,
    Playhead,
}

#[derive(Default)]
pub struct Timeline {
    active: Option<Handle>,
}

impl Timeline {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        total: f64,
        range: &mut Range,
        seek: &mut f64,
        p: Palette,
    ) -> bool {
        let (area, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 63.0), Sense::click_and_drag());
        let track = Rect::from_min_max(
            pos2(area.left() + 12.0, area.top() + 16.0),
            pos2(area.right() - 12.0, area.top() + 30.0),
        );
        let x = |seconds: f64| egui::lerp(track.x_range(), (seconds / total) as f32);
        let previous = *seek;
        if response.drag_started() {
            // The pointer has already crossed the drag threshold. Use its down position.
            let origin = ui
                .input(|i| i.pointer.press_origin())
                .unwrap_or(track.center());
            let distance_start = (origin.x - x(range.start)).abs();
            let distance_end = (origin.x - x(range.end)).abs();
            self.active = Some(
                if distance_start <= 11.0 && distance_start <= distance_end {
                    Handle::Start
                } else if distance_end <= 11.0 {
                    Handle::End
                } else {
                    Handle::Playhead
                },
            );
        }
        if (response.dragged() || response.drag_stopped() || response.clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let at = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64 * total;
            let gap = 0.001_f64.min(total * 0.25);
            match self.active.unwrap_or(Handle::Playhead) {
                Handle::Start => {
                    range.start = at.min((range.end - gap).max(0.0));
                    *seek = range.start;
                }
                Handle::End => {
                    range.end = at.max((range.start + gap).min(total));
                    *seek = range.end;
                }
                Handle::Playhead => *seek = at,
            }
        }
        if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            self.active = None;
        }
        let painter = ui.painter();
        painter.rect_filled(track, 6, p.preview);
        let selected = Rect::from_min_max(
            pos2(x(range.start), track.top()),
            pos2(x(range.end), track.bottom()),
        );
        painter.rect_filled(selected, 4, p.selected);
        for index in 0..=12 {
            let tick = egui::lerp(track.x_range(), index as f32 / 12.0);
            painter.line_segment(
                [
                    pos2(tick, track.bottom() + 5.0),
                    pos2(tick, track.bottom() + 9.0),
                ],
                Stroke::new(1.0_f32, p.line),
            );
        }
        for timestamp in [range.start, range.end] {
            painter.rect_filled(
                Rect::from_center_size(pos2(x(timestamp), track.center().y), vec2(8.0, 26.0)),
                3,
                p.accent,
            );
        }
        let playhead = x(*seek);
        painter.line_segment(
            [
                pos2(playhead, track.top() - 10.0),
                pos2(playhead, track.bottom() + 4.0),
            ],
            Stroke::new(1.5_f32, p.text),
        );
        painter.circle_filled(Pos2::new(playhead, track.top() - 10.0), 3.0, p.text);
        painter.text(
            pos2(track.left(), area.bottom() - 2.0),
            Align2::LEFT_BOTTOM,
            time(0.0),
            FontId::monospace(11.0),
            p.muted,
        );
        painter.text(
            pos2(track.right(), area.bottom() - 2.0),
            Align2::RIGHT_BOTTOM,
            time(total),
            FontId::monospace(11.0),
            p.muted,
        );
        response
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text("Drag the purple handles to trim. Click to seek.\n← / →  Seek 1 second  •  Shift+← / →  Seek 5 seconds\nHome / End  Jump to source boundaries  •  I / O  Set trim boundaries");
        *seek != previous
    }
}
