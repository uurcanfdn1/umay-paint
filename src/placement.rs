use crate::canvas::{Bounds, MAX_SIDE, Point};
use eframe::egui::{self, CursorIcon, Pos2, Rect, Vec2};
use image::{RgbaImage, imageops};

const LIMIT: i32 = MAX_SIDE as i32 - 1;
pub const UV: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

#[derive(Clone, Copy)]
pub enum Handle {
    Move,
    Corner { left: bool, top: bool },
}

impl Handle {
    pub fn cursor(self) -> CursorIcon {
        match self {
            Self::Move => CursorIcon::Move,
            Self::Corner { left, top } if left == top => CursorIcon::ResizeNwSe,
            Self::Corner { .. } => CursorIcon::ResizeNeSw,
        }
    }
}

pub struct Drag {
    pub handle: Handle,
    pub origin: Point,
    pub bounds: Bounds,
}

impl Drag {
    pub fn bounds_at(&self, point: Point, canvas: Bounds, locked: bool) -> Bounds {
        let (dx, dy) = (point.0 - self.origin.0, point.1 - self.origin.1);
        let mut bounds = self.bounds;
        let right_limit = if locked { canvas.right } else { LIMIT };
        let bottom_limit = if locked { canvas.bottom } else { LIMIT };
        match self.handle {
            Handle::Move => {
                let dx = dx.clamp(
                    canvas.right - right_limit - bounds.x,
                    right_limit - bounds.right,
                );
                let dy = dy.clamp(
                    canvas.bottom - bottom_limit - bounds.y,
                    bottom_limit - bounds.bottom,
                );
                bounds.x += dx;
                bounds.right += dx;
                bounds.y += dy;
                bounds.bottom += dy;
            }
            Handle::Corner { left, top } => {
                if left {
                    bounds.x = (bounds.x + dx)
                        .clamp(canvas.right.max(bounds.right) - right_limit, bounds.right);
                } else {
                    bounds.right =
                        (bounds.right + dx).clamp(bounds.x, bounds.x.min(0) + right_limit);
                }
                if top {
                    bounds.y = (bounds.y + dy).clamp(
                        canvas.bottom.max(bounds.bottom) - bottom_limit,
                        bounds.bottom,
                    );
                } else {
                    bounds.bottom =
                        (bounds.bottom + dy).clamp(bounds.y, bounds.y.min(0) + bottom_limit);
                }
            }
        }
        bounds
    }
}

pub struct Placement {
    pub bounds: Bounds,
    pub cutout: Option<Bounds>,
    pub texture: egui::TextureHandle,
    pixels: RgbaImage,
}

impl Placement {
    pub fn new(
        ctx: &egui::Context,
        pixels: RgbaImage,
        bounds: Bounds,
        cutout: Option<Bounds>,
    ) -> Self {
        let dimensions = [pixels.width() as usize, pixels.height() as usize];
        let preview = egui::ColorImage::from_rgba_unmultiplied(dimensions, pixels.as_raw());
        let texture = ctx.load_texture("seçili görsel", preview, egui::TextureOptions::LINEAR);
        Self {
            bounds,
            cutout,
            texture,
            pixels,
        }
    }

    pub fn image(&self) -> std::borrow::Cow<'_, RgbaImage> {
        let dimensions = (self.bounds.width(), self.bounds.height());
        if self.pixels.dimensions() == dimensions {
            std::borrow::Cow::Borrowed(&self.pixels)
        } else {
            std::borrow::Cow::Owned(imageops::resize(
                &self.pixels,
                dimensions.0,
                dimensions.1,
                imageops::FilterType::Triangle,
            ))
        }
    }

    pub fn changed(&self) -> bool {
        self.cutout != Some(self.bounds)
    }
}

pub fn offset(Point(x, y): Point) -> Vec2 {
    egui::vec2(x as f32, y as f32)
}

pub fn point_at(pointer: Pos2, origin: Pos2, zoom: f32) -> Point {
    let local = (pointer - origin) / zoom;
    Point(local.x.floor() as i32, local.y.floor() as i32)
}

pub fn screen_rect(bounds: Bounds, origin: Pos2, zoom: f32) -> Rect {
    Rect::from_min_max(
        origin + egui::vec2(bounds.x as f32, bounds.y as f32) * zoom,
        origin + egui::vec2((bounds.right + 1) as f32, (bounds.bottom + 1) as f32) * zoom,
    )
}

pub fn corners(rect: Rect) -> [(Pos2, Handle); 4] {
    [
        (
            rect.left_top(),
            Handle::Corner {
                left: true,
                top: true,
            },
        ),
        (
            rect.right_top(),
            Handle::Corner {
                left: false,
                top: true,
            },
        ),
        (
            rect.left_bottom(),
            Handle::Corner {
                left: true,
                top: false,
            },
        ),
        (
            rect.right_bottom(),
            Handle::Corner {
                left: false,
                top: false,
            },
        ),
    ]
}

pub fn handle_at(rect: Rect, pointer: Pos2) -> Option<Handle> {
    if rect.size().min_elem() >= 6.0 {
        let radius = (rect.size().min_elem() * 0.25).min(7.0);
        for (corner, handle) in corners(rect) {
            if Rect::from_center_size(corner, Vec2::splat(2.0 * radius)).contains(pointer) {
                return Some(handle);
            }
        }
    }
    rect.contains(pointer).then_some(Handle::Move)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_canvas_clamps_both_movement_and_resize_on_all_sides() {
        let canvas = Bounds::at(Point(0, 0), 100, 80);
        let bounds = Bounds::at(Point(10, 15), 40, 30);
        let mut drag = Drag {
            handle: Handle::Move,
            origin: Point(20, 25),
            bounds,
        };
        assert_eq!(
            drag.bounds_at(Point(-100, -100), canvas, true),
            Bounds::at(Point(0, 0), 40, 30)
        );
        assert_eq!(
            drag.bounds_at(Point(200, 200), canvas, true),
            Bounds::at(Point(60, 50), 40, 30)
        );
        drag.handle = Handle::Corner {
            left: true,
            top: true,
        };
        assert_eq!(
            drag.bounds_at(Point(-100, -100), canvas, true),
            Bounds::at(Point(0, 0), 50, 45)
        );
        drag.handle = Handle::Corner {
            left: false,
            top: false,
        };
        assert_eq!(
            drag.bounds_at(Point(200, 200), canvas, true),
            Bounds::at(Point(10, 15), 90, 65)
        );
    }

    #[test]
    fn move_keeps_the_selection_size_and_clamps_it_to_the_canvas() {
        let drag = Drag {
            handle: Handle::Move,
            origin: Point(12, 12),
            bounds: Bounds::at(Point(10, 10), 20, 15),
        };
        assert_eq!(
            drag.bounds_at(Point(-50, 50), Bounds::at(Point(0, 0), 100, 100), false),
            Bounds::at(Point(-52, 48), 20, 15)
        );
        assert_eq!(
            drag.bounds_at(Point(5000, 5000), Bounds::at(Point(0, 0), 100, 100), false),
            Bounds::at(Point(MAX_SIDE as i32 - 20, MAX_SIDE as i32 - 15), 20, 15)
        );
    }

    #[test]
    fn resizing_anchors_the_opposite_corner_and_stops_at_one_pixel() {
        let drag = Drag {
            handle: Handle::Corner {
                left: true,
                top: false,
            },
            origin: Point(10, 24),
            bounds: Bounds::at(Point(10, 10), 20, 15),
        };
        assert_eq!(
            drag.bounds_at(Point(7, 34), Bounds::at(Point(0, 0), 100, 100), false),
            Bounds::at(Point(7, 10), 23, 25)
        );
        assert_eq!(
            drag.bounds_at(Point(80, -10), Bounds::at(Point(0, 0), 100, 100), false),
            Bounds::at(Point(29, 10), 1, 1)
        );
    }
}
