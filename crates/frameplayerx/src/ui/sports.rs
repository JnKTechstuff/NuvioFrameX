//! Sports hub shell. The app only shows provider-backed fixtures when a
//! sports adapter is configured. The deterministic preview below is enabled
//! by the preview harness and is visibly labeled as sample data.

use super::page;
use super::theme::{self, Weight};
use super::widgets::{self, Kind};
use super::{Screen, View, icons};
use egui::{Align, Color32, Layout, RichText, Sense, Vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    MySports,
    Events,
    Tables,
    Networks,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Day {
    #[default]
    Today,
    Tomorrow,
    Week,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SportFilter {
    #[default]
    All,
    Football,
    Hockey,
    Basketball,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DetailTab {
    #[default]
    Overview,
    Stats,
    Lineups,
    Timeline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PanelTab {
    Table,
    #[default]
    Events,
    Stats,
    Lineups,
}

/// Screen-local selections. `preview` is set by preview scripts only; it is
/// never populated by the running app or treated as live sports data.
#[derive(Default)]
pub struct SportsState {
    pub(super) preview: bool,
    tab: Tab,
    day: Day,
    sport: SportFilter,
    detail_tab: DetailTab,
    panel_tab: PanelTab,
    selected: usize,
    selected_channel: usize,
    table_competition: usize,
    live_only: bool,
    available_only: bool,
    hide_scores: bool,
    followed: [bool; 6],
    reminder: bool,
    goal_notice: bool,
    details_open: bool,
    picker_open: bool,
    feed_picker_open: bool,
    panel_open: bool,
    team_search: String,
}

impl SportsState {
    pub(crate) fn enable_preview(&mut self) {
        self.preview = true;
        self.tab = Tab::MySports;
        self.selected = 0;
        self.selected_channel = 0;
        self.followed = [true, true, false, false, false, false];
        self.goal_notice = true;
    }

    pub(crate) fn enable_live_preview(&mut self) {
        self.enable_preview();
        self.panel_open = true;
    }
}

#[derive(Clone, Copy)]
struct SampleEvent {
    league: &'static str,
    sport: SportFilter,
    day: Day,
    start: &'static str,
    home: &'static str,
    away: &'static str,
    score: &'static str,
    state: &'static str,
    channel: &'static str,
    quality: &'static str,
}

const EVENTS: [SampleEvent; 5] = [
    SampleEvent {
        league: "North Coast League",
        sport: SportFilter::Football,
        day: Day::Today,
        start: "LIVE · 62′",
        home: "Harbor FC",
        away: "Northline",
        score: "2 — 1",
        state: "Live",
        channel: "Arena One",
        quality: "1080p · 50 fps",
    },
    SampleEvent {
        league: "Continental Cup",
        sport: SportFilter::Football,
        day: Day::Today,
        start: "Today · 8:30 PM",
        home: "Redwood",
        away: "Blue Peak",
        score: "—",
        state: "Scheduled",
        channel: "Possible channel",
        quality: "Guide match",
    },
    SampleEvent {
        league: "North Coast League",
        sport: SportFilter::Hockey,
        day: Day::Today,
        start: "Today · 9:00 PM",
        home: "East Borough",
        away: "Westhaven",
        score: "—",
        state: "Scheduled",
        channel: "No match yet",
        quality: "—",
    },
    SampleEvent {
        league: "North Coast League",
        sport: SportFilter::Basketball,
        day: Day::Tomorrow,
        start: "Tomorrow · 7:00 PM",
        home: "Summit",
        away: "Valley Athletic",
        score: "—",
        state: "Scheduled",
        channel: "Arena Two",
        quality: "720p · 25 fps",
    },
    SampleEvent {
        league: "Continental Cup",
        sport: SportFilter::Football,
        day: Day::Week,
        start: "Final",
        home: "Summit",
        away: "Valley Athletic",
        score: "1 — 0",
        state: "Final",
        channel: "Replay unavailable",
        quality: "—",
    },
];

pub fn page(ui: &mut egui::Ui, v: &mut View<'_>) {
    if v.state.sports.preview {
        preview_page(ui, v);
    } else {
        setup_page(ui, v);
    }
}

/// Optional game panel during playback. It is only reachable from explicit
/// preview fixtures until a real sports provider supplies an active event.
pub(crate) fn live_panel(ctx: &egui::Context, v: &mut View<'_>) {
    if !v.state.sports.preview || !v.state.sports.panel_open {
        return;
    }
    egui::Area::new(egui::Id::new("sports-live-game-panel"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_CENTER, Vec2::new(-28.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(ctx.screen_rect().width().min(430.0).max(280.0));
            egui::Frame::new()
                .fill(theme::SURFACE)
                .stroke(egui::Stroke::new(1.0_f32, theme::STROKE))
                .corner_radius(16)
                .inner_margin(egui::Margin::same(16))
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_black_alpha(150),
                })
                .show(ui, |ui| {
                    let event = EVENTS[v.state.sports.selected.min(EVENTS.len() - 1)];
                    game_panel(ui, v, event);
                });
        });
}

fn setup_page(ui: &mut egui::Ui, v: &mut View<'_>) {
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

fn preview_page(ui: &mut egui::Ui, v: &mut View<'_>) {
    page::scroll(ui, "sports-preview", |ui| {
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("My Sports")
                        .font(theme::font(Weight::Bold, 34.0))
                        .color(theme::TEXT),
                );
                ui.label(
                    RichText::new("Your followed teams, fixtures and channels")
                        .color(theme::TEXT_2),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("PREVIEW DATA · NOT LIVE")
                        .font(theme::font(Weight::SemiBold, 13.0))
                        .color(theme::WARN),
                );
                ui.add_space(18.0);
                if widgets::chip_icon(
                    ui,
                    Some(icons::EYE_SLASH),
                    "Hide scores",
                    v.state.sports.hide_scores,
                )
                .on_hover_text("Hide scores throughout Sports preview")
                .clicked()
                {
                    v.state.sports.hide_scores = !v.state.sports.hide_scores;
                }
            });
        });
        ui.add_space(16.0);
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (Tab::MySports, "My Sports"),
                (Tab::Events, "All Events"),
                (Tab::Tables, "Tables"),
                (Tab::Networks, "League Networks"),
            ] {
                if widgets::chip(ui, label, v.state.sports.tab == tab).clicked() {
                    v.state.sports.tab = tab;
                }
            }
            ui.add_space(12.0);
            if widgets::button(ui, Some(icons::PLUS), "Pick teams", Kind::Secondary).clicked() {
                v.state.sports.picker_open = true;
            }
        });
        ui.add_space(16.0);
        if v.state.sports.goal_notice && !v.state.sports.hide_scores {
            egui::Frame::new()
                .fill(theme::SURFACE_2)
                .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT))
                .corner_radius(12)
                .inner_margin(egui::Margin::symmetric(14, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("PREVIEW ALERT · 62′ · Harbor FC goal")
                                .color(theme::TEXT),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::button(ui, Some(icons::X), "Dismiss", Kind::Ghost).clicked()
                            {
                                v.state.sports.goal_notice = false;
                            }
                        });
                    });
                });
            ui.add_space(10.0);
        }
        match v.state.sports.tab {
            Tab::MySports => my_sports(ui, v),
            Tab::Events => all_events(ui, v),
            Tab::Tables => tables(ui, v),
            Tab::Networks => networks(ui, v),
        }
        if v.state.sports.details_open {
            event_details(ui, v, EVENTS[v.state.sports.selected.min(EVENTS.len() - 1)]);
        }
        if v.state.sports.picker_open {
            team_picker(ui, v);
        }
        if v.state.sports.feed_picker_open {
            feed_picker(ui, v);
        }
    });
}

fn my_sports(ui: &mut egui::Ui, v: &mut View<'_>) {
    if !v.state.sports.followed.iter().any(|followed| *followed) {
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Your Sports hub is ready")
                    .font(theme::font(Weight::SemiBold, 22.0))
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(
                    "Follow a team or league to see its fixtures, standings and channels here.",
                )
                .color(theme::TEXT_2),
            );
            ui.add_space(8.0);
            if widgets::button(ui, Some(icons::PLUS), "Pick teams", Kind::Primary).clicked() {
                v.state.sports.picker_open = true;
            }
        });
        return;
    }
    let featured_index = v.state.sports.selected.min(EVENTS.len() - 1);
    let featured = if is_followed(&EVENTS[featured_index], &v.state.sports.followed) {
        EVENTS[featured_index]
    } else {
        EVENTS
            .iter()
            .find(|event| is_followed(event, &v.state.sports.followed))
            .copied()
            .unwrap_or(EVENTS[featured_index])
    };
    if ui.available_width() < 960.0 {
        ui.vertical(|ui| {
            featured_match(ui, v, featured);
            ui.add_space(10.0);
            table_card(
                ui,
                v.state.sports.hide_scores,
                v.state.sports.table_competition,
            );
        });
    } else {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let width = ui.available_width();
            ui.allocate_ui_with_layout(
                Vec2::new(width * 0.57, 316.0),
                Layout::top_down(Align::Min),
                |ui| featured_match(ui, v, featured),
            );
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 316.0),
                Layout::top_down(Align::Min),
                |ui| {
                    table_card(
                        ui,
                        v.state.sports.hide_scores,
                        v.state.sports.table_competition,
                    )
                },
            );
        });
    }
    ui.add_space(20.0);
    let today_count = EVENTS
        .iter()
        .filter(|event| event.day == Day::Today && is_followed(event, &v.state.sports.followed))
        .count();
    page::section_title(ui, "Live & upcoming", Some(today_count));
    ui.add_space(6.0);
    let upcoming: Vec<_> = EVENTS
        .iter()
        .enumerate()
        .filter(|(_, event)| is_followed(event, &v.state.sports.followed))
        .take(4)
        .map(|(index, event)| (index, *event))
        .collect();
    if upcoming.is_empty() {
        ui.label(
            RichText::new("Follow a team or league to see its events here.").color(theme::TEXT_2),
        );
    } else if ui.available_width() < 860.0 {
        for (index, event) in &upcoming {
            game_card(ui, v, *index, *event);
            ui.add_space(8.0);
        }
    } else {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let width = (ui.available_width() - 24.0) / upcoming.len() as f32;
            for (index, event) in &upcoming {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 180.0),
                    Layout::top_down(Align::Min),
                    |ui| game_card(ui, v, *index, *event),
                );
            }
        });
    }
    ui.add_space(20.0);
    page::section_title(ui, "Followed teams", None);
    ui.horizontal_wrapped(|ui| {
        team_chip(ui, "Harbor FC", &mut v.state.sports.followed[0]);
        team_chip(ui, "Northline", &mut v.state.sports.followed[1]);
        team_chip(ui, "Continental Cup", &mut v.state.sports.followed[2]);
        team_chip(ui, "Summit", &mut v.state.sports.followed[3]);
        team_chip(ui, "East Borough", &mut v.state.sports.followed[4]);
        team_chip(ui, "Westhaven", &mut v.state.sports.followed[5]);
        if widgets::chip_icon(ui, Some(icons::PLUS), "Add team", false).clicked() {
            v.state.sports.picker_open = true;
        }
    });
    if v.state.sports.panel_open {
        game_panel(ui, v, featured);
    }
}

fn is_followed(event: &SampleEvent, followed: &[bool; 6]) -> bool {
    (followed[0] && (event.home == "Harbor FC" || event.away == "Harbor FC"))
        || (followed[1] && (event.home == "Northline" || event.away == "Northline"))
        || (followed[2] && event.league == "Continental Cup")
        || (followed[3] && (event.home == "Summit" || event.away == "Summit"))
        || (followed[4] && (event.home == "East Borough" || event.away == "East Borough"))
        || (followed[5] && (event.home == "Westhaven" || event.away == "Westhaven"))
}

fn featured_match(ui: &mut egui::Ui, v: &mut View<'_>, event: SampleEvent) {
    widgets::card(ui, |ui| {
        ui.set_min_height(296.0);
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(event.league).color(theme::TEXT_2));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let live = event.state == "Live";
                ui.label(
                    RichText::new(event.start)
                        .font(theme::font(Weight::SemiBold, 15.0))
                        .color(if live { theme::WARN } else { theme::TEXT_2 }),
                );
            });
        });
        ui.add_space(22.0);
        ui.horizontal_centered(|ui| {
            team_mark(ui, event.home, Color32::from_rgb(52, 131, 166));
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(if v.state.sports.hide_scores {
                        "VS"
                    } else {
                        event.score
                    })
                    .font(theme::font(Weight::Bold, 34.0))
                    .color(theme::TEXT),
                );
                ui.label(RichText::new(event.state).color(theme::TEXT_2));
            });
            team_mark(ui, event.away, Color32::from_rgb(147, 98, 72));
        });
        ui.add_space(18.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{} · {}", event.channel, event.quality))
                    .color(theme::TEXT_2),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::button(ui, Some(icons::INFO), "Game details", Kind::Secondary).clicked()
                {
                    v.state.sports.details_open = true;
                }
                if widgets::button(ui, Some(icons::PLAY), "Choose feed", Kind::Primary).clicked() {
                    if let Some(index) = EVENTS.iter().position(|candidate| {
                        candidate.home == event.home && candidate.away == event.away
                    }) {
                        v.state.sports.selected = index;
                    }
                    v.state.sports.selected_channel = 0;
                    v.state.sports.feed_picker_open = true;
                }
            });
        });
    });
}

fn team_mark(ui: &mut egui::Ui, name: &str, tint: Color32) {
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(76.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 34.0, tint);
        let initials = name
            .split_whitespace()
            .filter_map(|part| part.chars().next())
            .take(2)
            .collect::<String>();
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initials,
            theme::font(Weight::Bold, 22.0),
            Color32::WHITE,
        );
        ui.label(
            RichText::new(name)
                .font(theme::font(Weight::SemiBold, 16.0))
                .color(theme::TEXT),
        );
    });
}

fn table_card(ui: &mut egui::Ui, hide_scores: bool, competition: usize) {
    let league = if competition == 0 {
        "North Coast League"
    } else {
        "Continental Cup"
    };
    widgets::card(ui, |ui| {
        ui.set_min_height(296.0);
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            page::section_title(ui, league, None);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("TABLE").color(theme::TEXT_3));
            });
        });
        ui.add_space(10.0);
        if hide_scores {
            ui.label(RichText::new("Scores and standings are hidden").color(theme::TEXT_2));
            ui.label(
                RichText::new("Turn off Hide scores to view results and table positions.")
                    .color(theme::TEXT_3),
            );
            return;
        }
        let teams = if competition == 0 {
            [
                ("Harbor FC", "12", "28", "W W D W"),
                ("Northline", "12", "26", "W D W L"),
                ("East Borough", "12", "21", "D W L W"),
                ("Westhaven", "12", "18", "L W D D"),
            ]
        } else {
            [
                ("Redwood", "6", "14", "W W D W"),
                ("Blue Peak", "6", "11", "W D W L"),
                ("Summit", "6", "9", "D W L W"),
                ("Valley Athletic", "6", "5", "L W D D"),
            ]
        };
        for (i, (team, played, points, form)) in teams.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}  {team}", i + 1)).color(theme::TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(if hide_scores { "••" } else { points }).color(theme::TEXT),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new(played).color(theme::TEXT_3));
                    ui.add_space(8.0);
                    ui.label(RichText::new(form).color(theme::TEXT_2));
                });
            });
            if i < 3 {
                ui.separator();
            }
        }
        ui.add_space(4.0);
        ui.label(RichText::new("Sample standings · not live").color(theme::TEXT_3));
    });
}

fn game_card(ui: &mut egui::Ui, v: &mut View<'_>, index: usize, event: SampleEvent) {
    let selected = v.state.sports.selected == index;
    let frame = egui::Frame::new()
        .fill(if selected {
            theme::SURFACE_2
        } else {
            theme::SURFACE
        })
        .stroke(egui::Stroke::new(
            if selected { 2.0_f32 } else { 1.0_f32 },
            if selected {
                theme::ACCENT
            } else {
                theme::STROKE
            },
        ))
        .corner_radius(14)
        .inner_margin(egui::Margin::same(14));
    let response = frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(event.league).color(theme::TEXT_3));
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("{}   {}", event.home, event.away))
                    .font(theme::font(Weight::SemiBold, 17.0))
                    .color(theme::TEXT),
            );
            let status = if v.state.sports.hide_scores {
                event.start.to_owned()
            } else {
                format!("{}   {}", event.start, event.score)
            };
            ui.label(RichText::new(status).color(theme::TEXT_2));
            ui.add_space(6.0);
            ui.label(RichText::new(event.channel).color(theme::ACCENT));
        })
        .response
        .interact(Sense::click());
    if response.clicked() {
        if v.state.sports.selected != index {
            v.state.sports.selected_channel = 0;
        }
        v.state.sports.selected = index;
        v.state.sports.details_open = true;
    }
}

fn team_chip(ui: &mut egui::Ui, name: &str, followed: &mut bool) {
    let label = if *followed {
        format!("★  {name}")
    } else {
        format!("☆  {name}")
    };
    if widgets::chip(ui, &label, *followed).clicked() {
        *followed = !*followed;
    }
}

fn team_picker(ui: &mut egui::Ui, v: &mut View<'_>) {
    ui.add_space(20.0);
    ui.horizontal(|ui| {
        page::section_title(ui, "Pick your teams", None);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(ui, Some(icons::CHECK), "Done", Kind::Primary).clicked() {
                v.state.sports.picker_open = false;
            }
        });
    });
    ui.label(RichText::new("Follow teams, leagues or names to build My Sports. Preview choices stay local to this screen.").color(theme::TEXT_2));
    ui.add_space(10.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Teams and competitions")
                    .font(theme::font(Weight::SemiBold, 18.0))
                    .color(theme::TEXT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Search every league").color(theme::TEXT_3));
            });
        });
        ui.add_space(8.0);
        ui.add(
            egui::TextEdit::singleline(&mut v.state.sports.team_search)
                .hint_text("Search teams, leagues or names")
                .desired_width(ui.available_width().min(480.0)),
        );
        ui.add_space(8.0);
        for (index, (kind, name, region)) in [
            ("TEAM", "Harbor FC", "North Coast League"),
            ("TEAM", "Northline", "North Coast League"),
            ("LEAGUE", "Continental Cup", "Europe"),
            ("TEAM", "Summit", "North Coast League"),
            ("TEAM", "East Borough", "North Coast League"),
            ("TEAM", "Westhaven", "North Coast League"),
        ]
        .into_iter()
        .enumerate()
        .filter(|(_, (_, name, region))| {
            let query = v.state.sports.team_search.trim().to_lowercase();
            query.is_empty()
                || name.to_lowercase().contains(&query)
                || region.to_lowercase().contains(&query)
        }) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(kind).color(theme::TEXT_3));
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).color(theme::TEXT));
                    ui.label(RichText::new(region).color(theme::TEXT_2));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    team_chip(ui, name, &mut v.state.sports.followed[index]);
                });
            });
            if index < 3 {
                ui.separator();
            }
        }
    });
}

fn feed_picker(ui: &mut egui::Ui, v: &mut View<'_>) {
    let event = EVENTS[v.state.sports.selected.min(EVENTS.len() - 1)];
    ui.add_space(20.0);
    ui.horizontal(|ui| {
        page::section_title(ui, "Choose a feed", None);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::button(ui, Some(icons::X), "Close", Kind::Ghost).clicked() {
                v.state.sports.feed_picker_open = false;
            }
        });
    });
    ui.label(
        RichText::new(format!(
            "{} vs {} · guide preview only; no playback will start",
            event.home, event.away
        ))
        .color(theme::TEXT_2),
    );
    ui.add_space(8.0);
    let unmatched = event.channel.contains("No match") || event.channel.contains("unavailable");
    if unmatched {
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(event.channel)
                    .font(theme::font(Weight::SemiBold, 18.0))
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new("No playable feed is listed for this sample event.")
                    .color(theme::TEXT_2),
            );
        });
        return;
    }
    for (index, (name, confidence, quality, note)) in [
        (
            event.channel,
            "Guide-listed · preview",
            event.quality,
            "Primary candidate",
        ),
        (
            "Arena backup",
            "Possible match · confirm",
            "720p · 25 fps",
            "Backup candidate",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let selected = v.state.sports.selected_channel == index;
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(name)
                            .font(theme::font(Weight::SemiBold, 18.0))
                            .color(theme::TEXT),
                    );
                    ui.label(RichText::new(format!("{confidence} · {note}")).color(theme::TEXT_2));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(quality).color(theme::TEXT_2));
                    if widgets::button(
                        ui,
                        Some(if selected { icons::CHECK } else { icons::PLAY }),
                        if selected { "Selected" } else { "Choose" },
                        if selected {
                            Kind::Secondary
                        } else {
                            Kind::Primary
                        },
                    )
                    .clicked()
                        && !unmatched
                    {
                        v.state.sports.selected_channel = index;
                    }
                });
            });
        });
        ui.add_space(8.0);
    }
    ui.label(RichText::new(if unmatched {
        "No channel is currently matched to this event."
    } else {
        "Guide metadata does not confirm a playable stream; a provider must verify before tuning."
    }).color(theme::TEXT_3));
}

fn all_events(ui: &mut egui::Ui, v: &mut View<'_>) {
    ui.horizontal_wrapped(|ui| {
        for (day, label) in [
            (Day::Today, "Today"),
            (Day::Tomorrow, "Tomorrow"),
            (Day::Week, "This week"),
        ] {
            if widgets::chip(ui, label, v.state.sports.day == day).clicked() {
                v.state.sports.day = day;
            }
        }
        ui.add_space(8.0);
        egui::ComboBox::from_id_salt("sports-preview-filter")
            .selected_text(match v.state.sports.sport {
                SportFilter::All => "All sports",
                SportFilter::Football => "Football",
                SportFilter::Hockey => "Hockey",
                SportFilter::Basketball => "Basketball",
            })
            .show_ui(ui, |ui| {
                for (filter, label) in [
                    (SportFilter::All, "All sports"),
                    (SportFilter::Football, "Football"),
                    (SportFilter::Hockey, "Hockey"),
                    (SportFilter::Basketball, "Basketball"),
                ] {
                    ui.selectable_value(&mut v.state.sports.sport, filter, label);
                }
            });
        if widgets::chip(ui, "Live only", v.state.sports.live_only).clicked() {
            v.state.sports.live_only = !v.state.sports.live_only;
        }
        if widgets::chip(ui, "On my channels", v.state.sports.available_only).clicked() {
            v.state.sports.available_only = !v.state.sports.available_only;
        }
    });
    ui.add_space(16.0);
    for (index, event) in EVENTS.iter().enumerate() {
        if v.state.sports.day != Day::Week && event.day != v.state.sports.day {
            continue;
        }
        if v.state.sports.sport != SportFilter::All && event.sport != v.state.sports.sport {
            continue;
        }
        if v.state.sports.live_only && event.state != "Live" {
            continue;
        }
        if v.state.sports.available_only && !event.channel.starts_with("Arena") {
            continue;
        }
        game_card(ui, v, index, *event);
        ui.add_space(8.0);
    }
}

fn tables(ui: &mut egui::Ui, v: &mut View<'_>) {
    ui.horizontal_wrapped(|ui| {
        if widgets::chip(
            ui,
            "North Coast League",
            v.state.sports.table_competition == 0,
        )
        .clicked()
        {
            v.state.sports.table_competition = 0;
        }
        if widgets::chip(ui, "Continental Cup", v.state.sports.table_competition == 1).clicked() {
            v.state.sports.table_competition = 1;
        }
        ui.label(RichText::new("Sample data · not live").color(theme::TEXT_3));
    });
    ui.add_space(16.0);
    table_card(
        ui,
        v.state.sports.hide_scores,
        v.state.sports.table_competition,
    );
}

fn networks(ui: &mut egui::Ui, v: &mut View<'_>) {
    ui.label(RichText::new("Preview matches from connected channel guides. Confirm ambiguous matches before watching.").color(theme::TEXT_2));
    ui.add_space(14.0);
    for (index, (name, event, status, quality)) in [
        (
            "Arena One",
            "Harbor FC vs Northline",
            "Confirmed for preview event",
            "1080p · 50 fps",
        ),
        (
            "Arena Two",
            "Harbor FC vs Northline",
            "Possible alternative · confirm",
            "720p · 25 fps",
        ),
        (
            "World Sport",
            "No guide listing",
            "Unmatched",
            "Unknown quality",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(name)
                            .font(theme::font(Weight::SemiBold, 18.0))
                            .color(theme::TEXT),
                    );
                    ui.label(RichText::new(format!("{event} · {status}")).color(theme::TEXT_2));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(quality).color(theme::TEXT_2));
                    if status.contains("confirm") {
                        if widgets::button(ui, Some(icons::CHECK), "Confirm", Kind::Secondary)
                            .clicked()
                        {
                            v.state.sports.selected_channel = index;
                        }
                    }
                });
            });
        });
        ui.add_space(8.0);
    }
    ui.label(
        RichText::new("Channel inventory does not guarantee a playable stream.")
            .color(theme::TEXT_3),
    );
    if widgets::button(
        ui,
        Some(icons::HARD_DRIVES),
        tr!("sports-open-sources"),
        Kind::Secondary,
    )
    .clicked()
    {
        v.state.press_tab(Screen::Sources);
    }
}

fn event_details(ui: &mut egui::Ui, v: &mut View<'_>, event: SampleEvent) {
    ui.add_space(20.0);
    ui.horizontal(|ui| {
        page::section_title(ui, "Event details", None);
        if widgets::button(ui, Some(icons::X), "Close", Kind::Ghost).clicked() {
            v.state.sports.details_open = false;
        }
    });
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(format!("{} · {}", event.league, event.start)).color(theme::TEXT_2));
        ui.horizontal_centered(|ui| {
            team_mark(ui, event.home, Color32::from_rgb(52, 131, 166));
            ui.label(
                RichText::new(if v.state.sports.hide_scores {
                    "VS"
                } else {
                    event.score
                })
                .font(theme::font(Weight::Bold, 28.0))
                .color(theme::TEXT),
            );
            team_mark(ui, event.away, Color32::from_rgb(147, 98, 72));
        });
        ui.horizontal_wrapped(|ui| {
            if widgets::button(
                ui,
                Some(icons::CLOCK),
                if v.state.sports.reminder {
                    "Reminder set"
                } else {
                    "Remind me"
                },
                Kind::Secondary,
            )
            .clicked()
            {
                v.state.sports.reminder = !v.state.sports.reminder;
            }
            if widgets::button(ui, Some(icons::PLAY), "Choose feed", Kind::Primary).clicked() {
                v.state.sports.selected_channel = 0;
                v.state.sports.feed_picker_open = !v.state.sports.feed_picker_open;
            }
            ui.label(
                RichText::new(format!("{} · {}", event.channel, event.quality))
                    .color(theme::TEXT_2),
            );
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (DetailTab::Overview, "Overview"),
                (DetailTab::Stats, "Stats"),
                (DetailTab::Lineups, "Lineups"),
                (DetailTab::Timeline, "Timeline"),
            ] {
                if widgets::chip(ui, label, v.state.sports.detail_tab == tab).clicked() {
                    v.state.sports.detail_tab = tab;
                }
            }
        });
        match v.state.sports.detail_tab {
            DetailTab::Overview => {
                ui.label(RichText::new("Venue · Preview Field").color(theme::TEXT_2));
                ui.label(
                    RichText::new(
                        "Channel status is sample data; playback is not available in this preview.",
                    )
                    .color(theme::TEXT_3),
                );
            }
            DetailTab::Stats if v.state.sports.hide_scores => {
                ui.label(RichText::new("Statistics hidden with scores").color(theme::TEXT_2));
            }
            DetailTab::Stats if event.home != "Harbor FC" => {
                ui.label(
                    RichText::new("No sample statistics are available for this event.")
                        .color(theme::TEXT_2),
                );
            }
            DetailTab::Stats => stats_rows(ui),
            DetailTab::Lineups if event.home != "Harbor FC" => {
                ui.label(
                    RichText::new("No sample lineups are available for this event.")
                        .color(theme::TEXT_2),
                );
            }
            DetailTab::Lineups => lineups(ui, event),
            DetailTab::Timeline if v.state.sports.hide_scores => {
                ui.label(RichText::new("Score events hidden").color(theme::TEXT_2));
            }
            DetailTab::Timeline if event.home != "Harbor FC" => {
                ui.label(
                    RichText::new("No sample timeline is available for this event.")
                        .color(theme::TEXT_2),
                );
            }
            DetailTab::Timeline => {
                ui.label(RichText::new("62′  Sample goal · Harbor FC").color(theme::TEXT_2));
                ui.label(RichText::new("41′  Sample booking · Northline").color(theme::TEXT_2));
                ui.label(RichText::new("12′  Sample goal · Northline").color(theme::TEXT_2));
            }
        }
    });
}

fn stats_rows(ui: &mut egui::Ui) {
    for (label, home, away, home_value, away_value) in [
        ("Possession", "Harbor FC", "Northline", 58.0, 42.0),
        ("Shots", "Harbor FC", "Northline", 11.0, 7.0),
        ("On target", "Harbor FC", "Northline", 5.0, 3.0),
    ] {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(home).color(theme::TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(away).color(theme::TEXT));
            });
        });
        ui.add(egui::ProgressBar::new(home_value / (home_value + away_value)).text(label));
    }
    ui.label(RichText::new("Sample statistics · not a live feed").color(theme::TEXT_3));
}

fn lineups(ui: &mut egui::Ui, event: SampleEvent) {
    ui.add_space(8.0);
    let lineup = |ui: &mut egui::Ui, team: &str, tint: Color32| {
        widgets::card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(team)
                    .font(theme::font(Weight::SemiBold, 18.0))
                    .color(theme::TEXT),
            );
            for (number, name, role) in [
                ("1", "A. Keeper", "GK"),
                ("4", "M. Captain", "DF"),
                ("8", "J. Midfield", "MF"),
                ("9", "R. Forward", "FW"),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(number).color(tint));
                    ui.label(RichText::new(name).color(theme::TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(role).color(theme::TEXT_3));
                    });
                });
            }
        });
    };
    if ui.available_width() < 700.0 {
        ui.vertical(|ui| {
            lineup(ui, event.home, Color32::from_rgb(52, 131, 166));
            ui.add_space(8.0);
            lineup(ui, event.away, Color32::from_rgb(147, 98, 72));
        });
    } else {
        ui.horizontal_top(|ui| {
            let width = (ui.available_width() - 8.0) / 2.0;
            for (team, tint) in [
                (event.home, Color32::from_rgb(52, 131, 166)),
                (event.away, Color32::from_rgb(147, 98, 72)),
            ] {
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 160.0),
                    Layout::top_down(Align::Min),
                    |ui| lineup(ui, team, tint),
                );
            }
        });
    }
    ui.label(
        RichText::new("Sample lineups · a provider may not supply player data")
            .color(theme::TEXT_3),
    );
}

fn game_panel(ui: &mut egui::Ui, v: &mut View<'_>, event: SampleEvent) {
    ui.add_space(16.0);
    widgets::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            page::section_title(ui, "Game panel · preview", None);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::button(ui, Some(icons::X), "Dismiss", Kind::Ghost).clicked() {
                    v.state.sports.panel_open = false;
                }
            });
        });
        let score = if v.state.sports.hide_scores {
            "VS"
        } else {
            event.score
        };
        ui.label(
            RichText::new(format!("{} · {} · {}", event.home, score, event.away))
                .color(theme::TEXT),
        );
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (PanelTab::Table, "Standings"),
                (PanelTab::Events, "Timeline"),
                (PanelTab::Stats, "Stats"),
                (PanelTab::Lineups, "Lineups"),
            ] {
                if widgets::chip(ui, label, v.state.sports.panel_tab == tab).clicked() {
                    v.state.sports.panel_tab = tab;
                }
            }
        });
        match v.state.sports.panel_tab {
            PanelTab::Table => table_card(
                ui,
                v.state.sports.hide_scores,
                v.state.sports.table_competition,
            ),
            PanelTab::Events => {
                if event.home != "Harbor FC" {
                    ui.label(
                        RichText::new("No sample timeline is available for this event.")
                            .color(theme::TEXT_2),
                    );
                } else if !v.state.sports.hide_scores {
                    ui.label(RichText::new("62′  Sample goal · Harbor FC").color(theme::TEXT_2));
                    ui.label(RichText::new("41′  Sample booking · Northline").color(theme::TEXT_2));
                } else {
                    ui.label(RichText::new("Score events hidden").color(theme::TEXT_2));
                }
            }
            PanelTab::Stats if v.state.sports.hide_scores => {
                ui.label(RichText::new("Statistics hidden with scores").color(theme::TEXT_2));
            }
            PanelTab::Stats if event.home != "Harbor FC" => {
                ui.label(
                    RichText::new("No sample statistics are available for this event.")
                        .color(theme::TEXT_2),
                );
            }
            PanelTab::Stats => stats_rows(ui),
            PanelTab::Lineups => lineups(ui, event),
        }
        ui.label(
            RichText::new("Preview fixture · score timing is not linked to playback.")
                .color(theme::TEXT_3),
        );
    });
}
