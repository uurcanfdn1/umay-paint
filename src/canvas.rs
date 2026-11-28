use image::{Rgba, RgbaImage};
use std::{collections::VecDeque, path::Path};

pub const MAX_SIDE: u32 = 4096;
const HISTORY_BYTES: usize = 128 * 1024 * 1024;
const HISTORY_STEPS: usize = 100;
pub const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point(pub i32, pub i32);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Brush,
    Eraser,
    Fill,
    Picker,
    Line,
    Rectangle,
    Ellipse,
    Select,
    Hand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    pub fn between(a: Point, b: Point) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            right: a.0.max(b.0),
            bottom: a.1.max(b.1),
        }
    }

    pub fn at(Point(x, y): Point, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            right: x + width as i32 - 1,
            bottom: y + height as i32 - 1,
        }
    }

    pub fn origin(&self) -> Point {
        Point(self.x, self.y)
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            x: self.x.min(other.x),
            y: self.y.min(other.y),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn relative_to(self, Point(x, y): Point) -> Self {
        Self::at(Point(self.x - x, self.y - y), self.width(), self.height())
    }

    pub fn width(&self) -> u32 {
        (self.right - self.x + 1) as u32
    }

    pub fn height(&self) -> u32 {
        (self.bottom - self.y + 1) as u32
    }
}

struct Snapshot {
    pixels: RgbaImage,
    revision: u64,
}

pub struct Canvas {
    pub pixels: RgbaImage,
    before_edit: Option<RgbaImage>,
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    revision: u64,
    next_revision: u64,
    saved_revision: u64,
    pub changed: Option<Bounds>,
}

impl Canvas {
    pub fn new(pixels: RgbaImage) -> Self {
        let changed = Bounds::between(
            Point(0, 0),
            Point(pixels.width() as i32 - 1, pixels.height() as i32 - 1),
        );
        Self {
            pixels,
            before_edit: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
            revision: 0,
            next_revision: 1,
            saved_revision: 0,
            changed: Some(changed),
        }
    }

    pub fn blank(width: u32, height: u32) -> Self {
        Self::new(RgbaImage::from_pixel(width, height, WHITE))
    }

    pub fn dirty(&self) -> bool {
        self.revision != self.saved_revision
            || self
                .before_edit
                .as_ref()
                .is_some_and(|before| *before != self.pixels)
    }

    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }

    pub fn begin(&mut self) {
        if self.before_edit.is_none() {
            self.before_edit = Some(self.pixels.clone());
        }
    }

    pub fn finish(&mut self) -> bool {
        let Some(before) = self.before_edit.take() else {
            return false;
        };
        if before == self.pixels {
            return false;
        }
        self.redo.clear();
        self.undo.push_back(Snapshot {
            pixels: before,
            revision: self.revision,
        });
        let mut bytes = self
            .undo
            .iter()
            .map(|item| item.pixels.as_raw().len())
            .sum::<usize>();
        while bytes > HISTORY_BYTES || self.undo.len() > HISTORY_STEPS {
            bytes -= self
                .undo
                .pop_front()
                .expect("history has a snapshot")
                .pixels
                .as_raw()
                .len();
        }
        self.revision = self.next_revision;
        self.next_revision += 1;
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        self.finish();
        if let Some(old) = self.undo.pop_back() {
            let previous = self.restore(old);
            self.redo.push(previous);
        }
    }

    pub fn redo(&mut self) {
        self.finish();
        if let Some(next) = self.redo.pop() {
            let previous = self.restore(next);
            self.undo.push_back(previous);
        }
    }

    fn restore(&mut self, snapshot: Snapshot) -> Snapshot {
        let pixels = std::mem::replace(&mut self.pixels, snapshot.pixels);
        let revision = std::mem::replace(&mut self.revision, snapshot.revision);
        self.mark_entire_image_changed();
        Snapshot { pixels, revision }
    }

    fn mark_entire_image_changed(&mut self) {
        self.changed = Some(Bounds::between(
            Point(0, 0),
            Point(
                self.pixels.width() as i32 - 1,
                self.pixels.height() as i32 - 1,
            ),
        ));
    }

    pub fn replace_pixels(&mut self, pixels: RgbaImage) -> bool {
        self.begin();
        self.pixels = pixels;
        self.mark_entire_image_changed();
        self.finish()
    }

    pub fn resize_canvas(&mut self, width: u32, height: u32) {
        if self.pixels.dimensions() != (width, height) {
            let mut pixels = RgbaImage::from_pixel(width, height, WHITE);
            image::imageops::replace(&mut pixels, &self.pixels, 0, 0);
            self.replace_pixels(pixels);
        }
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::at(Point(0, 0), self.pixels.width(), self.pixels.height())
    }

    pub fn clamp(&self, point: Point) -> Point {
        Point(
            point.0.clamp(0, self.pixels.width() as i32 - 1),
            point.1.clamp(0, self.pixels.height() as i32 - 1),
        )
    }

    pub fn color_at(&self, point: Point) -> Rgba<u8> {
        *self.pixels.get_pixel(point.0 as u32, point.1 as u32)
    }

    pub fn put(&mut self, Point(x, y): Point, color: Rgba<u8>) {
        if x < 0 || y < 0 {
            return;
        }
        let Some(pixel) = self.pixels.get_pixel_mut_checked(x as u32, y as u32) else {
            return;
        };
        if *pixel == color {
            return;
        }
        *pixel = color;
        let changed = self
            .changed
            .get_or_insert(Bounds::between(Point(x, y), Point(x, y)));
        changed.x = changed.x.min(x);
        changed.y = changed.y.min(y);
        changed.right = changed.right.max(x);
        changed.bottom = changed.bottom.max(y);
    }

    fn stamp(&mut self, Point(x, y): Point, color: Rgba<u8>, size: u32) {
        let size = size as i32;
        let start = -(size / 2);
        let end = start + size;
        let offset = i32::from(size % 2 == 0);
        for dy in start..end {
            for dx in start..end {
                if (2 * dx + offset).pow(2) + (2 * dy + offset).pow(2) <= size * size {
                    self.put(Point(x + dx, y + dy), color);
                }
            }
        }
    }

    pub fn line(
        &mut self,
        Point(mut x, mut y): Point,
        Point(end_x, end_y): Point,
        color: Rgba<u8>,
        size: u32,
    ) {
        let dx = (end_x - x).abs();
        let dy = -(end_y - y).abs();
        let step_x = (end_x - x).signum();
        let step_y = (end_y - y).signum();
        let mut error = dx + dy;
        loop {
            self.stamp(Point(x, y), color, size);
            if x == end_x && y == end_y {
                break;
            }
            let twice = 2 * error;
            if twice >= dy {
                error += dy;
                x += step_x;
            }
            if twice <= dx {
                error += dx;
                y += step_y;
            }
        }
    }

    pub fn shape(&mut self, tool: Tool, a: Point, b: Point, color: Rgba<u8>, size: u32) {
        if tool == Tool::Line || a.0 == b.0 || a.1 == b.1 {
            self.line(a, b, color, size);
            return;
        }
        let bounds = Bounds::between(a, b);
        if tool == Tool::Rectangle {
            let top_left = Point(bounds.x, bounds.y);
            let top_right = Point(bounds.right, bounds.y);
            let bottom_right = Point(bounds.right, bounds.bottom);
            let bottom_left = Point(bounds.x, bounds.bottom);
            for (start, end) in [
                (top_left, top_right),
                (top_right, bottom_right),
                (bottom_right, bottom_left),
                (bottom_left, top_left),
            ] {
                self.line(start, end, color, size);
            }
        } else {
            let rx = (bounds.right - bounds.x) as f64 / 2.0;
            let ry = (bounds.bottom - bounds.y) as f64 / 2.0;
            let center_x = bounds.x as f64 + rx;
            let center_y = bounds.y as f64 + ry;
            let steps = (std::f64::consts::TAU * rx.max(ry)).ceil() as u32;
            let mut previous = Point(bounds.right, center_y.round() as i32);
            for step in 1..=steps {
                let angle = std::f64::consts::TAU * f64::from(step) / f64::from(steps);
                let next = Point(
                    (center_x + rx * angle.cos()).round() as i32,
                    (center_y + ry * angle.sin()).round() as i32,
                );
                if previous != next {
                    self.line(previous, next, color, size);
                    previous = next;
                }
            }
        }
    }

    pub fn fill(&mut self, seed: Point, color: Rgba<u8>) {
        let original = self.color_at(seed);
        if original == color {
            return;
        }
        let (width, height) = (self.pixels.width() as i32, self.pixels.height() as i32);
        let mut pending = vec![seed];
        while let Some(Point(x, y)) = pending.pop() {
            if self.color_at(Point(x, y)) != original {
                continue;
            }
            let mut left = x;
            while left > 0 && self.color_at(Point(left - 1, y)) == original {
                left -= 1;
            }
            let mut right = x;
            while right + 1 < width && self.color_at(Point(right + 1, y)) == original {
                right += 1;
            }
            for column in left..=right {
                self.put(Point(column, y), color);
            }
            for adjacent in [y - 1, y + 1] {
                if !(0..height).contains(&adjacent) {
                    continue;
                }
                let mut in_span = false;
                for column in left..=right {
                    let matches = self.color_at(Point(column, adjacent)) == original;
                    if matches && !in_span {
                        pending.push(Point(column, adjacent));
                    }
                    in_span = matches;
                }
            }
        }
    }

    pub fn place_image(
        &mut self,
        source: &RgbaImage,
        target: Bounds,
        cutout: Option<Bounds>,
    ) -> bool {
        let world = self.bounds().union(target);
        let origin = world.origin();
        let mut pixels = RgbaImage::from_pixel(world.width(), world.height(), WHITE);
        image::imageops::replace(
            &mut pixels,
            &self.pixels,
            -i64::from(origin.0),
            -i64::from(origin.1),
        );
        let target = target.relative_to(origin);
        if let Some(bounds) = cutout {
            let bounds = bounds.relative_to(origin);
            for y in bounds.y..=bounds.bottom {
                for x in bounds.x..=bounds.right {
                    pixels.put_pixel(x as u32, y as u32, WHITE);
                }
            }
        }
        image::imageops::overlay(
            &mut pixels,
            source,
            i64::from(target.x),
            i64::from(target.y),
        );
        self.replace_pixels(pixels)
    }

    pub fn extract(&self, bounds: &Bounds) -> RgbaImage {
        image::imageops::crop_imm(
            &self.pixels,
            bounds.x as u32,
            bounds.y as u32,
            bounds.width(),
            bounds.height(),
        )
        .to_image()
    }
}

pub fn open_image(path: &Path) -> image::ImageResult<RgbaImage> {
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    reader.limits(image_limits());
    Ok(reader.decode()?.into_rgba8())
}

pub fn image_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(256 * 1024 * 1024);
    limits
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Rgba<u8> = Rgba([16, 32, 64, 255]);

    #[test]
    fn changing_canvas_size_crops_or_fills_without_resampling_and_is_undoable() {
        let mut canvas = Canvas::blank(4, 4);
        canvas.put(Point(1, 1), INK);
        canvas.put(Point(3, 3), INK);
        canvas.resize_canvas(6, 5);
        assert_eq!(canvas.pixels.dimensions(), (6, 5));
        assert_eq!(canvas.color_at(Point(1, 1)), INK);
        assert_eq!(canvas.color_at(Point(5, 4)), WHITE);

        canvas.resize_canvas(2, 3);
        assert_eq!(canvas.pixels.dimensions(), (2, 3));
        assert_eq!(canvas.color_at(Point(1, 1)), INK);
        canvas.undo();
        assert_eq!(canvas.pixels.dimensions(), (6, 5));
        assert_eq!(canvas.color_at(Point(3, 3)), INK);
    }

    #[test]
    fn moving_left_and_above_keeps_existing_pixels_and_offsets_the_cutout() {
        let mut canvas = Canvas::blank(5, 4);
        let keep = Rgba([210, 30, 20, 255]);
        canvas.put(Point(4, 3), keep);
        canvas.put(Point(1, 1), INK);
        let original = Bounds::at(Point(1, 1), 1, 1);
        let pixels = canvas.extract(&original);
        canvas.place_image(&pixels, Bounds::at(Point(-2, -3), 1, 1), Some(original));
        assert_eq!(canvas.pixels.dimensions(), (7, 7));
        assert_eq!(canvas.color_at(Point(0, 0)), INK);
        assert_eq!(canvas.color_at(Point(3, 4)), WHITE);
        assert_eq!(canvas.color_at(Point(6, 6)), keep);
        canvas.undo();
        assert_eq!(canvas.pixels.dimensions(), (5, 4));
        assert_eq!(canvas.color_at(Point(1, 1)), INK);
        canvas.redo();
        assert_eq!(canvas.color_at(Point(0, 0)), INK);
    }

    #[test]
    fn moving_a_selection_clears_its_source_and_undo_restores_it() {
        let mut canvas = Canvas::blank(5, 4);
        canvas.put(Point(1, 1), INK);
        let original = Bounds::at(Point(1, 1), 2, 1);
        let pixels = canvas.extract(&original);
        canvas.place_image(&pixels, Bounds::at(Point(2, 1), 2, 1), Some(original));
        assert_eq!(canvas.color_at(Point(1, 1)), WHITE);
        assert_eq!(canvas.color_at(Point(2, 1)), INK);
        canvas.undo();
        assert_eq!(canvas.color_at(Point(1, 1)), INK);
        assert_eq!(canvas.color_at(Point(2, 1)), WHITE);
    }

    #[test]
    fn pasting_a_larger_image_keeps_all_pixels_and_undo_restores_the_canvas() {
        let mut canvas = Canvas::blank(4, 3);
        canvas.put(Point(0, 0), INK);
        let color = Rgba([230, 90, 20, 255]);
        let source = RgbaImage::from_pixel(6, 5, color);
        let bounds = Bounds::at(Point(2, 1), 6, 5);
        canvas.place_image(&source, bounds, None);

        assert_eq!(canvas.pixels.dimensions(), (8, 6));
        assert_eq!(canvas.color_at(Point(0, 0)), INK);
        assert_eq!(canvas.color_at(Point(7, 5)), color);
        assert_eq!((bounds.width(), bounds.height()), (6, 5));
        canvas.undo();
        assert_eq!(canvas.pixels.dimensions(), (4, 3));
        assert_eq!(canvas.color_at(Point(2, 1)), WHITE);
        canvas.redo();
        assert_eq!(canvas.color_at(Point(7, 5)), color);
    }

    #[test]
    fn a_stroke_is_one_history_step_and_undo_can_return_to_saved_state() {
        let mut canvas = Canvas::blank(16, 16);
        canvas.begin();
        canvas.line(Point(1, 1), Point(4, 4), INK, 1);
        canvas.line(Point(4, 4), Point(8, 4), INK, 1);
        canvas.finish();
        assert!(canvas.dirty());
        assert_eq!(canvas.color_at(Point(3, 3)), INK);
        assert_eq!(canvas.color_at(Point(7, 4)), INK);
        canvas.undo();
        assert!(!canvas.dirty());
        assert!(!canvas.can_undo());
        assert_eq!(canvas.color_at(Point(7, 4)), WHITE);
        canvas.redo();
        assert!(canvas.dirty());
        canvas.mark_saved();
        canvas.undo();
        assert!(canvas.dirty());
        canvas.redo();
        assert!(!canvas.dirty());
    }

    #[test]
    fn fill_respects_a_closed_shape() {
        let mut canvas = Canvas::blank(9, 9);
        let red = Rgba([255, 0, 0, 255]);
        canvas.shape(Tool::Rectangle, Point(2, 2), Point(6, 6), INK, 1);
        canvas.fill(Point(4, 4), red);
        assert_eq!(canvas.color_at(Point(5, 5)), red);
        assert_eq!(canvas.color_at(Point(2, 4)), INK);
        assert_eq!(canvas.color_at(Point(1, 4)), WHITE);
    }

    #[test]
    fn geometry_changes_restore_pixels_and_dimensions() {
        let mut canvas = Canvas::blank(9, 4);
        canvas.put(Point(8, 3), INK);
        let rotated = image::imageops::rotate90(&canvas.pixels);
        canvas.replace_pixels(rotated);
        assert_eq!(canvas.pixels.dimensions(), (4, 9));
        canvas.undo();
        assert_eq!(canvas.pixels.dimensions(), (9, 4));
        assert_eq!(canvas.color_at(Point(8, 3)), INK);
        canvas.redo();
        assert_eq!(canvas.pixels.dimensions(), (4, 9));
        assert_eq!(canvas.color_at(Point(0, 8)), INK);
    }
}
