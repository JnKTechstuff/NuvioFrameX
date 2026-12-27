//! Sports landing page. Event data stays absent until a real provider is
//! connected; IPTV inventory alone cannot establish a live fixture.

use super::page;
use super::widgets::{self, Kind};
use super::{Screen, View, icons};

pub fn page(ui: &mut egui::Ui, v: &mut View) {
    page::scroll(ui, "sports-home", |ui| {
        ui.add_space(20.0);
        ui.heading(tr!("sports-title"));
        ui.add_space(12.0);
        page::empty_state(
            ui,
            icons::BROADCAST,
            tr!("sports-setup-title"),
            tr!("sports-setup-desc"),
            |ui| {
                if widgets::button(
                    ui,
                    Some(icons::HARD_DRIVES),
                    tr!("sports-open-sources"),
                    Kind::Primary,
                )
                .clicked()
                {
                    v.state.press_tab(Screen::Sources);
                }
                if widgets::button(ui, None, tr!("sports-hide"), Kind::Secondary).clicked() {
                    v.settings.sports_visible = false;
                    v.state.press_tab(Screen::Nuvio);
                }
            },
        );
    });
}
