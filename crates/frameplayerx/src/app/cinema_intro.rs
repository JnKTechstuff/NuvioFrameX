//! Screen cards and fades between cinema previews.

use super::*;

const BLACK_SECS: f64 = 3.0;
const CARD_SECS: f64 = 3.5;
const FADE_SECS: f64 = 0.6;

/// The room and seat stay the same throughout a pre-show and its feature.
#[derive(Clone, Copy)]
pub(super) struct Scene {
    environment: BackgroundEnvironment,
    row: Option<u8>,
    seat: Option<i8>,
    curvature: Option<f32>,
}

impl Scene {
    pub(super) fn new(view: fp_core::view::ViewSettings) -> Self {
        Self {
            environment: view.environment,
            row: view.cinema_row,
            seat: view.cinema_seat,
            curvature: view.cinema_curvature,
        }
    }

    pub(super) fn apply(self, view: &mut fp_core::view::ViewSettings) {
        view.environment = self.environment;
        view.cinema_row = self.row;
        view.cinema_seat = self.seat;
        view.cinema_curvature = self.curvature;
    }
}

/// Remove the final YouTube end screen from longer trailers.
pub(super) fn preview_end(duration: f64) -> Option<f64> {
    (duration.is_finite() && duration >= 60.0)
        .then(|| duration - (duration * 0.08).clamp(5.0, 12.0))
}

impl App {
    pub(super) fn advance_cinema_intro(&mut self) {
        let (Some(start), Some(p)) = (self.cinema_intro, &self.playback) else {
            return;
        };
        let length = if p.request.intro_black {
            BLACK_SECS
        } else {
            0.0
        } + if p.request.preview_rating.is_some() {
            CARD_SECS
        } else {
            0.0
        };
        if start.elapsed().as_secs_f64() >= length {
            p.player.play();
            self.cinema_intro = None;
        }
    }

    pub(super) fn paint_cinema_card(
        &mut self,
        renderer: &mut Renderer,
        time: f64,
        video: VideoParams,
    ) {
        let mut opacity = 0.0_f32;
        let mut rating = None;
        if self.cinema_waiting
            || (self.playback.is_none() && self.ui.opening.is_some() && self.cinema_hold.is_some())
        {
            opacity = 1.0;
        } else if let Some(p) = &self.playback {
            if let Some(start) = self.cinema_intro {
                let elapsed = start.elapsed().as_secs_f64();
                let black = if p.request.intro_black {
                    BLACK_SECS
                } else {
                    0.0
                };
                let length = black
                    + if p.request.preview_rating.is_some() {
                        CARD_SECS
                    } else {
                        0.0
                    };
                if elapsed >= black && p.request.preview_rating.is_some() {
                    rating = p.request.preview_rating.clone();
                    opacity = ((elapsed - black) / FADE_SECS).clamp(0.0, 1.0) as f32;
                    opacity = opacity.min(((length - elapsed) / FADE_SECS).clamp(0.0, 1.0) as f32);
                } else {
                    opacity = 1.0;
                }
            } else if p.request.pre_show {
                let duration = p.request.preview_end.unwrap_or_else(|| {
                    p.request
                        .preview_duration
                        .unwrap_or_else(|| p.player.duration())
                });
                let remaining = duration - p.player.position();
                if duration > 0.0 {
                    opacity = ((FADE_SECS - remaining) / FADE_SECS).clamp(0.0, 1.0) as f32;
                }
            } else if p.request.cinema_reveal {
                opacity = (1.0 - p.player.position() / FADE_SECS).clamp(0.0, 1.0) as f32;
            }
        }
        self.cinema_card.visible = opacity > 0.001;
        if !self.cinema_card.visible {
            return;
        }
        let size = video.cinema.map_or(
            Vec2::new(
                video.settings.screen_width,
                video.settings.screen_width * 9.0 / 16.0,
            ),
            |c| c.room.picture(16.0 / 9.0),
        );
        self.cinema_card.pose =
            video.screen_pose * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.03));
        self.cinema_card.size = size * 1.015;
        self.cinema_card.opacity = opacity;
        self.cinema_card.update_fade(1.0);
        let key = rating.clone().unwrap_or_else(|| "black".into());
        if self.cinema_card_painted.as_ref() == Some(&key) {
            return;
        }
        match self.cinema_card.paint(renderer, time, |ctx| {
            let rect = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Background,
                egui::Id::new("cinema-card"),
            ));
            let Some(rating) = rating.as_deref() else {
                painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
                return;
            };
            let green = egui::Color32::from_rgb(0, 83, 36);
            let white = egui::Color32::WHITE;
            painter.rect_filled(rect, 0.0, green);
            let at = |x: f32, y: f32| {
                egui::pos2(
                    rect.left() + rect.width() * x,
                    rect.top() + rect.height() * y,
                )
            };
            let text = |x, y, text: &str, size| {
                painter.text(
                    at(x, y),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(size),
                    white,
                );
            };
            text(
                0.5,
                0.17,
                "THE FOLLOWING PREVIEW HAS BEEN APPROVED FOR",
                34.0,
            );
            text(0.5, 0.27, "APPROPRIATE AUDIENCES", 55.0);
            let box_rect = egui::Rect::from_min_max(at(0.33, 0.48), at(0.67, 0.76));
            painter.rect_stroke(box_rect, 0.0, (4.0, white), egui::StrokeKind::Inside);
            text(0.5, 0.53, "FEATURE RATING", 24.0);
            text(0.5, 0.65, rating, 76.0);
            text(0.5, 0.87, "FRAMEPLAYERX  •  CINEMA PREVIEW", 24.0);
        }) {
            Err(error) => log::warn!("Cinema card could not be drawn: {error}"),
            Ok(()) => self.cinema_card_painted = Some(key),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_end_skips_the_usual_end_screen() {
        assert_eq!(preview_end(120.0), Some(110.4));
        assert_eq!(preview_end(300.0), Some(288.0));
        assert_eq!(preview_end(45.0), None);
        assert_eq!(preview_end(f64::NAN), None);
    }

    #[test]
    fn scene_preserves_room_and_seat_without_changing_picture() {
        let view = fp_core::view::ViewSettings {
            environment: BackgroundEnvironment::Luxe,
            cinema_row: Some(4),
            cinema_seat: Some(-2),
            cinema_curvature: Some(0.5),
            ..Default::default()
        };
        let mut next = fp_core::view::ViewSettings {
            zoom: 1.5,
            ..Default::default()
        };
        Scene::new(view).apply(&mut next);
        assert_eq!(next.environment, view.environment);
        assert_eq!(next.cinema_row, view.cinema_row);
        assert_eq!(next.cinema_seat, view.cinema_seat);
        assert_eq!(next.cinema_curvature, view.cinema_curvature);
        assert_eq!(next.zoom, 1.5);
    }
}
