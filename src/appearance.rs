use crate::canvas::Tool;
use eframe::egui::{self, Color32, Rect, Stroke, StrokeKind, Vec2, vec2};

pub const THEME_KEY: &str = "appearance";

pub fn visuals(theme: egui::Theme) -> egui::Visuals {
    let (mut visuals, surface, button, hover, border, selected) = match theme {
        egui::Theme::Light => (
            egui::Visuals::light(),
            Color32::from_rgb(246, 247, 247),
            Color32::from_rgb(235, 238, 238),
            Color32::from_rgb(222, 231, 230),
            Color32::from_rgb(209, 218, 218),
            Color32::from_rgb(185, 225, 215),
        ),
        egui::Theme::Dark => (
            egui::Visuals::dark(),
            Color32::from_rgb(34, 40, 43),
            Color32::from_rgb(45, 53, 57),
            Color32::from_rgb(57, 69, 72),
            Color32::from_rgb(58, 68, 72),
            Color32::from_rgb(42, 100, 91),
        ),
    };
    visuals.panel_fill = surface;
    visuals.window_fill = surface;
    visuals.window_stroke = Stroke::new(1.0, border);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
    visuals.widgets.inactive.weak_bg_fill = button;
    visuals.widgets.inactive.bg_fill = button;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
    visuals.widgets.hovered.weak_bg_fill = hover;
    visuals.widgets.hovered.bg_fill = hover;
    visuals.widgets.active.weak_bg_fill = selected;
    visuals.widgets.active.bg_fill = selected;
    visuals.selection.bg_fill = selected;
    visuals
}

pub fn apply_theme(ctx: &egui::Context, theme: egui::Theme) {
    ctx.set_theme(theme);
    let native = match theme {
        egui::Theme::Light => egui::SystemTheme::Light,
        egui::Theme::Dark => egui::SystemTheme::Dark,
    };
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(native));
}

pub fn workspace_tones(theme: egui::Theme) -> (Color32, Color32) {
    match theme {
        egui::Theme::Light => (
            Color32::from_rgb(209, 215, 215),
            Color32::from_rgb(159, 172, 172),
        ),
        egui::Theme::Dark => (Color32::from_rgb(21, 26, 28), Color32::from_rgb(71, 82, 87)),
    }
}

pub fn panel(visuals: &egui::Visuals, x: i8, y: i8) -> egui::Frame {
    egui::Frame::new()
        .fill(visuals.panel_fill)
        .inner_margin(egui::Margin::symmetric(x, y))
}

pub enum Icon {
    Tool(Tool),
    New,
    Undo,
    Redo,
    Sun,
    Moon,
    Lock { closed: bool },
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    size: Vec2,
    selected: bool,
) -> egui::Response {
    let response = ui.add(egui::Button::new("").min_size(size).selected(selected));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    let painter = ui.painter();
    let origin = response.rect.center() - vec2(9.0, 9.0);
    let p = |x, y| origin + vec2(x, y);
    let style = ui.style().interact(&response);
    let color = if selected {
        ui.visuals().selection.stroke.color
    } else {
        style.fg_stroke.color
    };
    let stroke = Stroke::new(1.45, color);
    let line = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| p(x, y)).collect(),
            stroke,
        ));
    };
    let rect = |x, y, width, height| Rect::from_min_size(p(x, y), vec2(width, height));
    match icon {
        Icon::Tool(Tool::Pen) => {
            line(&[
                (3.0, 15.0),
                (4.0, 10.5),
                (12.5, 2.0),
                (16.0, 5.5),
                (7.5, 14.0),
                (3.0, 15.0),
            ]);
            line(&[(10.5, 4.0), (14.0, 7.5)]);
        }
        Icon::Tool(Tool::Brush) => {
            line(&[
                (7.0, 10.5),
                (13.0, 3.0),
                (15.5, 2.5),
                (15.0, 5.0),
                (9.5, 13.0),
            ]);
            line(&[
                (7.0, 10.5),
                (5.0, 11.0),
                (4.0, 14.0),
                (2.5, 15.5),
                (6.5, 15.5),
                (9.5, 13.0),
                (7.0, 10.5),
            ]);
        }
        Icon::Tool(Tool::Eraser) => {
            line(&[
                (2.5, 11.5),
                (10.5, 3.5),
                (16.0, 9.0),
                (10.0, 15.0),
                (6.0, 15.0),
                (2.5, 11.5),
            ]);
            line(&[(6.5, 7.5), (12.0, 13.0)]);
            line(&[(10.0, 15.0), (16.5, 15.0)]);
        }
        Icon::Tool(Tool::Fill) => {
            line(&[
                (8.0, 3.0),
                (3.0, 8.0),
                (8.0, 13.0),
                (13.0, 8.0),
                (8.0, 3.0),
                (6.0, 1.5),
            ]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
            painter.circle_filled(p(15.0, 13.5), 1.5, color);
        }
        Icon::Tool(Tool::Picker) => {
            line(&[
                (3.0, 15.0),
                (4.0, 11.5),
                (12.0, 3.5),
                (14.5, 6.0),
                (6.5, 14.0),
                (3.0, 15.0),
            ]);
            line(&[(10.0, 4.0), (14.0, 8.0)]);
        }
        Icon::Tool(Tool::Line) => {
            painter.line_segment([p(3.0, 15.0), p(15.0, 3.0)], stroke);
        }
        Icon::Tool(Tool::Rectangle) => {
            painter.rect_stroke(rect(3.0, 4.0, 12.0, 10.0), 0, stroke, StrokeKind::Inside);
        }
        Icon::Tool(Tool::Ellipse) => {
            painter.add(egui::Shape::ellipse_stroke(
                p(9.0, 9.0),
                vec2(6.0, 5.0),
                stroke,
            ));
        }
        Icon::Tool(Tool::Select) => {
            for (x, y, dx, dy) in [
                (3.0, 3.0, 1.0, 1.0),
                (15.0, 3.0, -1.0, 1.0),
                (3.0, 15.0, 1.0, -1.0),
                (15.0, 15.0, -1.0, -1.0),
            ] {
                line(&[(x + 3.0 * dx, y), (x, y), (x, y + 3.0 * dy)]);
            }
        }
        Icon::Tool(Tool::Hand) => line(&[
            (6.0, 15.0),
            (2.5, 10.5),
            (3.0, 9.0),
            (5.0, 9.5),
            (6.0, 11.0),
            (6.0, 4.0),
            (7.0, 3.0),
            (8.0, 4.0),
            (8.0, 8.0),
            (8.0, 2.5),
            (9.0, 1.5),
            (10.0, 2.5),
            (10.0, 8.0),
            (10.0, 3.5),
            (11.0, 2.5),
            (12.0, 3.5),
            (12.0, 8.0),
            (12.0, 5.0),
            (13.0, 4.0),
            (14.0, 5.0),
            (14.0, 11.0),
            (12.5, 15.0),
            (6.0, 15.0),
        ]),
        Icon::New => {
            line(&[
                (8.0, 15.5),
                (3.5, 15.5),
                (3.5, 2.5),
                (10.0, 2.5),
                (13.0, 5.5),
                (13.0, 8.0),
            ]);
            line(&[(10.0, 2.5), (10.0, 5.5), (13.0, 5.5)]);
            line(&[(10.0, 12.5), (16.0, 12.5)]);
            line(&[(13.0, 9.5), (13.0, 15.5)]);
        }
        Icon::Undo | Icon::Redo => {
            let x = |value| {
                if matches!(icon, Icon::Redo) {
                    18.0 - value
                } else {
                    value
                }
            };
            line(&[(x(6.5), 4.0), (x(3.0), 7.5), (x(6.5), 11.0)]);
            line(&[
                (x(3.5), 7.5),
                (x(11.0), 7.5),
                (x(13.7), 8.6),
                (x(15.0), 11.0),
                (x(14.0), 14.0),
            ]);
        }
        Icon::Lock { closed } => {
            painter.rect_stroke(rect(4.0, 8.0, 10.0, 7.0), 1, stroke, StrokeKind::Inside);
            painter.circle_filled(p(9.0, 11.5), 0.9, color);
            if closed {
                line(&[
                    (6.0, 8.0),
                    (6.0, 5.0),
                    (7.0, 3.0),
                    (11.0, 3.0),
                    (12.0, 5.0),
                    (12.0, 8.0),
                ]);
            } else {
                line(&[(6.0, 8.0), (6.0, 5.0), (7.0, 3.0), (11.0, 3.0), (12.0, 5.0)]);
            }
        }
        Icon::Sun => {
            painter.circle_stroke(p(9.0, 9.0), 3.3, stroke);
            for ray in 0..8 {
                let angle = ray as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::angled(angle);
                painter.line_segment([p(9.0, 9.0) + dir * 5.4, p(9.0, 9.0) + dir * 7.4], stroke);
            }
        }
        Icon::Moon => line(&[
            (12.0, 2.5),
            (8.0, 3.0),
            (5.0, 5.5),
            (4.0, 9.0),
            (5.5, 13.0),
            (9.0, 15.0),
            (13.0, 14.4),
            (15.5, 11.0),
            (12.0, 11.9),
            (9.0, 10.0),
            (8.3, 6.2),
            (12.0, 2.5),
        ]),
    }
    response.on_hover_text_at_pointer(label)
}
