//! Screen cards and fades between cinema previews.

use super::*;

const BLACK_SECS: f64 = 3.0;
const CARD_SECS: f64 = 3.5;
const FADE_SECS: f64 = 0.6;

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
                let duration = p
                    .request
                    .preview_duration
                    .unwrap_or_else(|| p.player.duration());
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
