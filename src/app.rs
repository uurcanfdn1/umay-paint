use crate::appearance::{self, Icon, THEME_KEY};
use crate::canvas::{Bounds, Canvas, MAX_SIDE, Point, Tool, WHITE, open_image};
use crate::placement::{self, Drag, Placement};
use eframe::egui::{self, Color32, Key, Modifiers, PointerButton, Pos2, Rect, Stroke, Vec2};
use image::{ImageFormat, Rgba, RgbaImage};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
};

const TOOLS: [(Tool, &str); 10] = [
    (Tool::Pen, "Kalem"),
    (Tool::Brush, "Fırça"),
    (Tool::Eraser, "Silgi"),
    (Tool::Fill, "Kova"),
    (Tool::Picker, "Damlalık"),
    (Tool::Line, "Çizgi"),
    (Tool::Rectangle, "Dikdörtgen"),
    (Tool::Ellipse, "Elips"),
    (Tool::Select, "Seçim"),
    (Tool::Hand, "Tuvali kaydır · Boşluk"),
];
const PALETTE: [Color32; 10] = [
    Color32::from_rgb(27, 34, 51),
    Color32::WHITE,
    Color32::from_rgb(134, 144, 164),
    Color32::from_rgb(227, 77, 102),
    Color32::from_rgb(255, 150, 70),
    Color32::from_rgb(255, 214, 92),
    Color32::from_rgb(89, 189, 132),
    Color32::from_rgb(68, 202, 208),
    Color32::from_rgb(67, 118, 238),
    Color32::from_rgb(163, 116, 238),
];
const ACCENT: Color32 = Color32::from_rgb(103, 221, 201);

enum Action {
    New,
    OpenDialog,
    Open(PathBuf),
    Exit,
}

#[derive(Clone, Copy)]
enum ResizeKind {
    Canvas,
    Image,
}

struct ResizeDialog {
    kind: ResizeKind,
    width: u32,
    height: u32,
}

struct Gesture {
    tool: Tool,
    origin: Point,
    last: Point,
    color: Rgba<u8>,
    width: u32,
}

pub struct PaintApp {
    theme: egui::Theme,
    canvas: Canvas,
    texture: Option<egui::TextureHandle>,
    path: Option<PathBuf>,
    tool: Tool,
    color: Color32,
    width: u32,
    zoom: f32,
    pan: Vec2,
    fit: bool,
    gesture: Option<Gesture>,
    selection: Option<Bounds>,
    placement: Option<Placement>,
    selection_drag: Option<Drag>,
    pan_drag: Option<(PointerButton, Pos2)>,
    pending: Option<Action>,
    allow_exit: bool,
    status: String,
    cursor: Option<Point>,
    resize: Option<ResizeDialog>,
    canvas_locked: bool,
}

impl PaintApp {
    pub fn new(creation: &eframe::CreationContext<'_>) -> Self {
        let theme = match creation
            .storage
            .and_then(|storage| storage.get_string(THEME_KEY))
            .as_deref()
        {
            Some("dark") => egui::Theme::Dark,
            _ => egui::Theme::Light,
        };
        for appearance in [egui::Theme::Light, egui::Theme::Dark] {
            creation
                .egui_ctx
                .set_visuals_of(appearance, appearance::visuals(appearance));
        }
        appearance::apply_theme(&creation.egui_ctx, theme);
        Self::blank(theme)
    }

    fn blank(theme: egui::Theme) -> Self {
        Self {
            theme,
            canvas: Canvas::blank(960, 600),
            texture: None,
            path: None,
            tool: Tool::Pen,
            color: PALETTE[0],
            width: 5,
            zoom: 1.0,
            pan: Vec2::ZERO,
            fit: true,
            gesture: None,
            selection: None,
            placement: None,
            selection_drag: None,
            pan_drag: None,
            pending: None,
            allow_exit: false,
            status: String::new(),
            cursor: None,
            resize: None,
            canvas_locked: false,
        }
    }

    fn finish_gesture(&mut self) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        match gesture.tool {
            Tool::Line | Tool::Rectangle | Tool::Ellipse => {
                self.canvas.begin();
                self.canvas.shape(
                    gesture.tool,
                    gesture.origin,
                    gesture.last,
                    gesture.color,
                    gesture.width,
                );
            }
            Tool::Select => self.selection = Some(Bounds::between(gesture.origin, gesture.last)),
            _ => {}
        }
        self.canvas.finish();
    }

    fn active_bounds(&self) -> Option<Bounds> {
        self.placement
            .as_ref()
            .map(|item| item.bounds)
            .or(self.selection)
    }

    fn world_bounds(&self) -> Bounds {
        let canvas = self.canvas.bounds();
        self.placement
            .as_ref()
            .map_or(canvas, |item| canvas.union(item.bounds))
    }

    fn selection_in_document(&self) -> Option<Bounds> {
        self.active_bounds()
            .map(|bounds| bounds.relative_to(self.world_bounds().origin()))
    }

    fn placement_changed(&self) -> bool {
        self.placement.as_ref().is_some_and(Placement::changed)
    }

    fn commit_placement(&mut self) -> bool {
        self.selection_drag = None;
        let Some(item) = self.placement.take() else {
            return false;
        };
        self.selection = None;
        self.status.clear();
        item.changed()
            && self
                .canvas
                .place_image(&item.image(), item.bounds, item.cutout)
    }

    fn cancel_placement(&mut self) {
        let previous_bounds = self.world_bounds();
        if self.placement.take().is_some() {
            self.status.clear();
        }
        self.selection_drag = None;
        self.selection = None;
        self.fit |= previous_bounds != self.world_bounds();
    }

    fn request(&mut self, action: Action, ctx: &egui::Context) {
        self.finish_gesture();
        self.commit_placement();
        if self.canvas.dirty() {
            self.pending = Some(action);
        } else {
            self.perform(action, ctx);
        }
    }

    fn perform(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::New => self.load_canvas(Canvas::blank(960, 600), None),
            Action::OpenDialog => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Görseller", &["png", "jpg", "jpeg", "bmp"])
                    .pick_file()
                {
                    self.perform(Action::Open(path), ctx);
                }
            }
            Action::Open(path) => match open_image(&path) {
                Ok(image) => self.load_canvas(Canvas::new(image), Some(path)),
                Err(err) => {
                    self.status = format!(
                        "Görsel açılamadı. 4096 × 4096 piksele kadar PNG, JPEG veya BMP kullanın. ({err})"
                    )
                }
            },
            Action::Exit => {
                self.allow_exit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn load_canvas(&mut self, canvas: Canvas, path: Option<PathBuf>) {
        self.canvas = canvas;
        self.canvas_locked = false;
        self.path = path;
        self.texture = None;
        self.selection = None;
        self.placement = None;
        self.selection_drag = None;
        self.pan_drag = None;
        self.status.clear();
        self.fit = true;
    }

    fn save(&mut self, save_as: bool) -> bool {
        self.finish_gesture();
        self.commit_placement();
        let path = if save_as || self.path.is_none() {
            let mut dialog = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .add_filter("JPEG", &["jpg", "jpeg"])
                .add_filter("BMP", &["bmp"]);
            if let Some(name) = self.path.as_deref().and_then(Path::file_name) {
                dialog = dialog.set_file_name(name.to_string_lossy());
            } else {
                dialog = dialog.set_file_name("Adsız.png");
            }
            dialog.save_file()
        } else {
            self.path.clone()
        };
        let Some(mut path) = path else { return false };
        if path.extension().is_none() {
            path.set_extension("png");
        }
        match save_image(&path, &self.canvas.pixels) {
            Ok(()) => {
                self.status = "Görsel kaydedildi.".into();
                self.path = Some(path);
                self.canvas.mark_saved();
                true
            }
            Err(err) => {
                self.status = format!("Kaydedilemedi. {err}");
                false
            }
        }
    }

    fn history(&mut self, redo: bool) {
        let staged = self.placement_changed();
        if redo && staged {
            return;
        }
        self.finish_gesture();
        let committed = self.commit_placement();
        if staged && !committed {
            return;
        }
        let dimensions = self.canvas.pixels.dimensions();
        if redo {
            self.canvas.redo();
        } else {
            self.canvas.undo();
        }
        self.selection = None;
        if self.canvas.pixels.dimensions() != dimensions {
            self.fit = true;
        }
    }

    fn copy(&mut self, cut: bool) {
        let Some(bounds) = self.active_bounds() else {
            return;
        };
        let image = self.placement.as_ref().map_or_else(
            || self.canvas.extract(&bounds),
            |item| item.image().into_owned(),
        );
        let data = arboard::ImageData {
            width: image.width() as usize,
            height: image.height() as usize,
            bytes: Cow::Owned(image.into_raw()),
        };
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_image(data)) {
            Ok(()) if cut => self.clear_selection(),
            Ok(()) => self.status = "Seçim panoya kopyalandı.".into(),
            Err(err) => self.status = format!("Panoya kopyalanamadı. {err}"),
        }
    }

    fn clear_selection(&mut self) {
        let source = self
            .placement
            .as_ref()
            .map_or(self.selection, |item| item.cutout);
        self.cancel_placement();
        let Some(bounds) = source else { return };
        self.canvas.begin();
        for y in bounds.y..=bounds.bottom {
            for x in bounds.x..=bounds.right {
                self.canvas.put(Point(x, y), WHITE);
            }
        }
        self.canvas.finish();
    }

    fn paste(&mut self, ctx: &egui::Context) {
        let pasted = match crate::clipboard::read_image() {
            Ok(image) => image,
            Err(err) => {
                self.status = err;
                return;
            }
        };
        self.stage_paste(ctx, pasted);
    }

    fn stage_paste(&mut self, ctx: &egui::Context, pasted: RgbaImage) {
        self.finish_gesture();
        let origin = self
            .selection_in_document()
            .map_or(Point(0, 0), |bounds| bounds.origin());
        self.commit_placement();
        let previous_bounds = self.world_bounds();
        let (width_limit, height_limit) = if self.canvas_locked {
            self.canvas.pixels.dimensions()
        } else {
            (MAX_SIDE, MAX_SIDE)
        };
        let pasted = if pasted.width() > width_limit || pasted.height() > height_limit {
            image::DynamicImage::ImageRgba8(pasted)
                .resize(
                    width_limit,
                    height_limit,
                    image::imageops::FilterType::Triangle,
                )
                .into_rgba8()
        } else {
            pasted
        };
        let x = origin.0.min((width_limit - pasted.width()) as i32);
        let y = origin.1.min((height_limit - pasted.height()) as i32);
        let bounds = Bounds::at(Point(x, y), pasted.width(), pasted.height());
        self.placement = Some(Placement::new(ctx, pasted, bounds, None));
        self.selection = None;
        self.tool = Tool::Select;
        self.fit |= self.world_bounds() != previous_bounds;
        self.status.clear();
    }

    fn toggle_canvas_lock(&mut self) {
        self.finish_gesture();
        self.commit_placement();
        self.canvas_locked = !self.canvas_locked;
    }

    fn start_resize(&mut self, kind: ResizeKind) {
        if self.canvas_locked {
            return;
        }
        let bounds = self.world_bounds();
        let (width, height) = (bounds.width(), bounds.height());
        self.resize = Some(ResizeDialog {
            kind,
            width,
            height,
        });
    }

    fn apply_resize(&mut self, dialog: ResizeDialog) {
        self.finish_gesture();
        self.commit_placement();
        match dialog.kind {
            ResizeKind::Canvas => {
                self.canvas.resize_canvas(dialog.width, dialog.height);
                self.selection = None;
                self.fit = true;
            }
            ResizeKind::Image => {
                self.transform(image::imageops::resize(
                    &self.canvas.pixels,
                    dialog.width,
                    dialog.height,
                    image::imageops::FilterType::Triangle,
                ));
            }
        }
    }

    fn select_all(&mut self) {
        self.finish_gesture();
        self.commit_placement();
        let (width, height) = self.canvas.pixels.dimensions();
        self.selection = Some(Bounds::at(Point(0, 0), width, height));
        self.tool = Tool::Select;
        self.status.clear();
    }

    fn transform(&mut self, image: RgbaImage) {
        self.finish_gesture();
        self.commit_placement();
        self.canvas.replace_pixels(image);
        self.selection = None;
        self.fit = true;
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        let key = |mods, key| ctx.input_mut(|input| input.consume_key(mods, key));
        if key(Modifiers::COMMAND, Key::N) {
            self.request(Action::New, ctx);
        } else if key(Modifiers::COMMAND, Key::O) {
            self.request(Action::OpenDialog, ctx);
        } else if key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.save(true);
        } else if key(Modifiers::COMMAND, Key::S) {
            self.save(false);
        } else if key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            || key(Modifiers::COMMAND, Key::Y)
        {
            self.history(true);
        } else if key(Modifiers::COMMAND, Key::Z) {
            self.history(false);
        } else if key(Modifiers::COMMAND, Key::A) {
            self.select_all();
        } else if key(Modifiers::COMMAND, Key::C) || key(Modifiers::COMMAND, Key::Insert) {
            self.copy(false);
        } else if key(Modifiers::COMMAND, Key::X) {
            self.copy(true);
        } else if key(Modifiers::COMMAND, Key::V) || key(Modifiers::SHIFT, Key::Insert) {
            self.paste(ctx);
        } else if key(Modifiers::NONE, Key::Delete) {
            self.clear_selection();
        } else if !egui::Popup::is_any_open(ctx) && key(Modifiers::NONE, Key::Enter) {
            self.commit_placement();
        } else if !egui::Popup::is_any_open(ctx) && key(Modifiers::NONE, Key::Escape) {
            self.cancel_placement();
        }
    }

    fn file_bar(&mut self, ui: &mut egui::Ui) {
        let control = Vec2::new(32.0, 32.0);
        ui.columns(3, |columns| {
            columns[0].with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_height(37.0);
                if ui
                    .add_sized([51.0, 32.0], egui::Button::new("Aç"))
                    .on_hover_text("Aç · Ctrl+O")
                    .clicked()
                {
                    self.request(Action::OpenDialog, ui.ctx());
                }
                if appearance::icon_button(ui, Icon::New, "Yeni · Ctrl+N", control, false).clicked()
                {
                    self.request(Action::New, ui.ctx());
                }
                for (redo, icon, label, enabled) in [
                    (
                        false,
                        Icon::Undo,
                        "Geri al · Ctrl+Z",
                        self.canvas.can_undo() || self.placement_changed(),
                    ),
                    (
                        true,
                        Icon::Redo,
                        "Yinele · Ctrl+Y",
                        self.canvas.can_redo() && !self.placement_changed(),
                    ),
                ] {
                    ui.add_enabled_ui(enabled, |ui| {
                        if appearance::icon_button(ui, icon, label, control, false).clicked() {
                            self.history(redo);
                        }
                    });
                }
            });
            columns[1].with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(1.0);
                let name = self
                    .path
                    .as_deref()
                    .and_then(Path::file_name)
                    .map_or(Cow::Borrowed("Adsız"), |name| name.to_string_lossy());
                let marker = if self.canvas.dirty() || self.placement_changed() {
                    " *"
                } else {
                    ""
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{name}{marker}"))
                            .strong()
                            .size(15.0),
                    )
                    .truncate(),
                )
                .on_hover_text(name.as_ref());
                let tool = TOOLS
                    .iter()
                    .find(|(tool, _)| *tool == self.tool)
                    .map_or("", |(_, label)| *label);
                ui.add(egui::Label::new(egui::RichText::new(tool).small().weak()).truncate());
            });
            columns[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.set_min_height(37.0);
                egui::menu::MenuButton::from_button(
                    egui::Button::new(egui::RichText::new("≡").size(21.0)).min_size(control),
                )
                .ui(ui, |ui| self.document_menu(ui))
                .0
                .on_hover_text("Dosya ve görsel işlemleri");
                let (next, icon, caption) = match self.theme {
                    egui::Theme::Light => (egui::Theme::Dark, Icon::Moon, "Koyu temaya geç"),
                    egui::Theme::Dark => (egui::Theme::Light, Icon::Sun, "Açık temaya geç"),
                };
                if appearance::icon_button(ui, icon, caption, control, false).clicked() {
                    self.set_theme(ui.ctx(), next);
                }
                if ui
                    .add_sized([63.0, 32.0], egui::Button::new("Kaydet"))
                    .on_hover_text("Kaydet · Ctrl+S")
                    .clicked()
                {
                    self.save(false);
                }
            });
        });
    }

    fn set_theme(&mut self, ctx: &egui::Context, theme: egui::Theme) {
        self.theme = theme;
        appearance::apply_theme(ctx, theme);
    }

    fn document_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Farklı kaydet…").clicked() {
            self.save(true);
            ui.close();
        }
        ui.separator();
        self.selection_menu(ui);
        ui.separator();
        let bounds = self.world_bounds();
        if ui
            .add_enabled(
                !self.canvas_locked || bounds.width() == bounds.height(),
                egui::Button::new("90° sağa döndür"),
            )
            .clicked()
        {
            self.commit_placement();
            self.transform(image::imageops::rotate90(&self.canvas.pixels));
            ui.close();
        }
        for (kind, label) in [
            (ResizeKind::Canvas, "Tuval boyutu…"),
            (ResizeKind::Image, "Görseli yeniden boyutlandır…"),
        ] {
            if ui
                .add_enabled(!self.canvas_locked, egui::Button::new(label))
                .clicked()
            {
                self.start_resize(kind);
                ui.close();
            }
        }
        let lock_label = if self.canvas_locked {
            "Tuval kilidini aç"
        } else {
            "Tuval boyutunu kilitle"
        };
        if ui.button(lock_label).clicked() {
            self.toggle_canvas_lock();
            ui.close();
        }
        ui.separator();
        for (theme, label) in [
            (egui::Theme::Light, "Açık tema"),
            (egui::Theme::Dark, "Koyu tema"),
        ] {
            if ui.selectable_label(self.theme == theme, label).clicked() {
                self.set_theme(ui.ctx(), theme);
                ui.close();
            }
        }
    }

    fn selection_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Tümünü seç").clicked() {
            self.select_all();
            ui.close();
        }
        let selected = self.active_bounds().is_some();
        if ui.add_enabled(selected, egui::Button::new("Kes")).clicked() {
            self.copy(true);
            ui.close();
        }
        if ui
            .add_enabled(selected, egui::Button::new("Kopyala"))
            .clicked()
        {
            self.copy(false);
            ui.close();
        }
        if ui.button("Yapıştır").clicked() {
            self.paste(ui.ctx());
            ui.close();
        }
        if ui.add_enabled(selected, egui::Button::new("Sil")).clicked() {
            self.clear_selection();
            ui.close();
        }
        if ui
            .add_enabled(
                selected && !self.canvas_locked,
                egui::Button::new("Seçime kırp"),
            )
            .clicked()
        {
            if let Some(bounds) = self.selection_in_document() {
                self.commit_placement();
                self.transform(self.canvas.extract(&bounds));
            }
            ui.close();
        }
    }

    fn tool_rail(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        ui.set_min_width(76.0);
        for row in TOOLS.chunks(2) {
            ui.horizontal(|ui| {
                for &(tool, label) in row {
                    if appearance::icon_button(
                        ui,
                        Icon::Tool(tool),
                        label,
                        egui::vec2(36.0, 38.0),
                        self.tool == tool,
                    )
                    .clicked()
                    {
                        if !matches!(tool, Tool::Hand | Tool::Select) {
                            self.commit_placement();
                            self.selection = None;
                        }
                        self.tool = tool;
                    }
                }
            });
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_height(30.0);
            ui.color_edit_button_srgba(&mut self.color)
                .on_hover_text("Çizim rengi");
            ui.menu_button("Palet", |ui| {
                for row in PALETTE.chunks(5) {
                    ui.horizontal(|ui| {
                        for &color in row {
                            let response = ui.add(
                                egui::Button::new("")
                                    .fill(color)
                                    .min_size(Vec2::splat(25.0))
                                    .selected(color == self.color),
                            );
                            if response.clicked() {
                                self.color = color;
                                ui.close();
                            }
                        }
                    });
                }
            });
            ui.separator();
            ui.add(
                egui::DragValue::new(&mut self.width)
                    .range(1..=64)
                    .suffix(" px"),
            )
            .on_hover_text("Fırça, silgi ve şekil kalınlığı");
            if ui.button("−").on_hover_text("Kalınlığı azalt").clicked() {
                self.width = (self.width - 1).max(1);
            }
            if ui.button("+").on_hover_text("Kalınlığı artır").clicked() {
                self.width = (self.width + 1).min(64);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("canvas_zoom")
                    .width(75.0)
                    .selected_text(format!("{:.0}%", self.zoom * 100.0))
                    .show_ui(ui, |ui| {
                        if ui.button("Tuvali sığdır").clicked() {
                            self.fit = true;
                            ui.close();
                        }
                        for percent in [25, 50, 75, 100, 150, 200, 400] {
                            let zoom = percent as f32 / 100.0;
                            if ui
                                .selectable_label(
                                    (self.zoom - zoom).abs() < 0.005,
                                    format!("{percent}%"),
                                )
                                .clicked()
                            {
                                self.zoom = zoom;
                                self.pan = Vec2::ZERO;
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Yakınlaştırma");
                let close_lock = self.canvas_locked;
                let lock_hint = if close_lock {
                    "Tuval boyutu kilitli · Kilidi aç"
                } else {
                    "Tuval boyutunu kilitle"
                };
                if appearance::icon_button(
                    ui,
                    Icon::Lock { closed: close_lock },
                    lock_hint,
                    egui::vec2(26.0, 23.0),
                    close_lock,
                )
                .clicked()
                {
                    self.toggle_canvas_lock();
                }
                let bounds = self.world_bounds();
                let label = format!("{} × {} px", bounds.width(), bounds.height());
                if ui
                    .add_enabled(!self.canvas_locked, egui::Button::new(label))
                    .on_hover_text("Tuval boyutunu ayarla")
                    .clicked()
                {
                    self.start_resize(ResizeKind::Canvas);
                }
                if self.active_bounds().is_some() && self.status.is_empty() {
                    const HINT: &str = "Sürükle · Köşeden boyutlandır · Enter: uygula";
                    ui.add(egui::Label::new(HINT).truncate())
                        .on_hover_text(HINT);
                } else if !self.status.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(&self.status).small()).truncate())
                        .on_hover_text(&self.status);
                } else {
                    if let Some(Point(x, y)) = self.cursor {
                        ui.label(egui::RichText::new(format!("{x}, {y}")).small().weak());
                    }
                }
            });
        });
    }

    fn update_texture(&mut self, ctx: &egui::Context) {
        let dimensions = [
            self.canvas.pixels.width() as usize,
            self.canvas.pixels.height() as usize,
        ];
        let changed = self.canvas.changed.take();
        if self
            .texture
            .as_ref()
            .is_none_or(|texture| texture.size() != dimensions)
        {
            let image =
                egui::ColorImage::from_rgba_unmultiplied(dimensions, self.canvas.pixels.as_raw());
            self.texture = Some(ctx.load_texture("tuval", image, egui::TextureOptions::NEAREST));
        } else if let (Some(texture), Some(bounds)) = (&mut self.texture, changed) {
            let patch = self.canvas.extract(&bounds);
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [patch.width() as usize, patch.height() as usize],
                patch.as_raw(),
            );
            texture.set_partial(
                [bounds.x as usize, bounds.y as usize],
                image,
                egui::TextureOptions::NEAREST,
            );
        }
    }

    fn workspace(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let (area, response) = ui.allocate_exact_size(
            ui.available_size().max(Vec2::ZERO),
            egui::Sense::click_and_drag(),
        );
        let popup_was_open = egui::Popup::is_any_open(ui.ctx());
        if enabled {
            response.context_menu(|ui| self.selection_menu(ui));
        }
        let world = self.world_bounds();
        let pixels = egui::vec2(world.width() as f32, world.height() as f32);
        if self.fit {
            self.zoom = ((area.width() - 42.0) / pixels.x)
                .min((area.height() - 42.0) / pixels.y)
                .clamp(0.02, 1.0);
            self.pan = Vec2::ZERO;
            self.fit = false;
        }
        let (position, primary, middle, wheel, pinch, space) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.primary_down(),
                input.pointer.middle_down(),
                input.smooth_scroll_delta().y,
                input.zoom_delta(),
                input.key_down(Key::Space),
            )
        });
        let hand = self.tool == Tool::Hand || (space && !ui.ctx().text_edit_focused());
        if enabled
            && self.gesture.is_none()
            && self.selection_drag.is_none()
            && self.pan_drag.is_none()
            && response.hovered()
            && let Some(pointer) = position
        {
            let old_zoom = self.zoom;
            self.zoom = (old_zoom * (wheel * 0.004).exp() * pinch).clamp(0.02, 16.0);
            self.pan += (pointer - (area.center() + self.pan)) * (1.0 - self.zoom / old_zoom);
        }
        let reach = ((area.size() + pixels * self.zoom) * 0.5 - Vec2::splat(20.0)).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-reach, reach);

        let zoom = self.zoom;
        let view = Rect::from_center_size(area.center() + self.pan, pixels * zoom);
        let initial_pan = self.pan;
        let mut origin = view.min - placement::offset(world.origin()) * zoom;
        let interactive = enabled && response.contains_pointer();
        let selected_rect = self
            .active_bounds()
            .map(|bounds| placement::screen_rect(bounds, origin, zoom));
        self.cursor = position
            .filter(|pos| interactive && view.contains(*pos))
            .map(|pos| placement::point_at(pos, origin, zoom));
        if interactive || self.pan_drag.is_some() || self.selection_drag.is_some() {
            if self.pan_drag.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if hand && interactive {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            } else if let Some(drag) = &self.selection_drag {
                ui.ctx().set_cursor_icon(drag.handle.cursor());
            } else if interactive {
                let handle = position
                    .and_then(|pos| selected_rect.and_then(|rect| placement::handle_at(rect, pos)));
                if let Some(handle) = handle {
                    ui.ctx().set_cursor_icon(handle.cursor());
                } else if self.cursor.is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }
        }

        if enabled {
            for event in ui.input(|input| input.events.clone()) {
                let content_origin = origin + (self.pan - initial_pan);
                match event {
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed: true,
                        ..
                    } if !popup_was_open
                        && area.contains(pos)
                        && ui.ctx().layer_id_at(pos) == Some(ui.layer_id()) =>
                    {
                        if (button == PointerButton::Middle
                            || (button == PointerButton::Primary && hand))
                            && self.gesture.is_none()
                            && self.selection_drag.is_none()
                            && self.pan_drag.is_none()
                        {
                            self.pan_drag = Some((button, pos));
                        } else if button == PointerButton::Primary
                            && self.pan_drag.is_none()
                            && self.gesture.is_none()
                        {
                            origin += self.press_canvas(ui.ctx(), content_origin, pos);
                        }
                    }
                    egui::Event::PointerMoved(pos) => {
                        self.move_pointer(pos, placement::point_at(pos, content_origin, zoom))
                    }
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed: false,
                        ..
                    } => {
                        if self.pan_drag.is_some_and(|(active, _)| active == button) {
                            self.move_pointer(pos, placement::point_at(pos, content_origin, zoom));
                            self.pan_drag = None;
                        } else if button == PointerButton::Primary && self.pan_drag.is_none() {
                            self.move_pointer(pos, placement::point_at(pos, content_origin, zoom));
                            self.selection_drag = None;
                            self.finish_gesture();
                        }
                    }
                    _ => {}
                }
            }
        }
        if !primary || !enabled {
            self.selection_drag = None;
            self.finish_gesture();
        }
        if !enabled
            || self.pan_drag.is_some_and(|(button, _)| {
                if button == PointerButton::Middle {
                    !middle
                } else {
                    !primary
                }
            })
        {
            self.pan_drag = None;
        }

        // The base image stays under the pointer when any side of the preview expands.
        let origin = origin + (self.pan - initial_pan);
        let view = placement::screen_rect(self.world_bounds(), origin, zoom);
        self.pan = view.center() - area.center();
        self.paint_workspace(ui, area, view, origin);
    }

    fn press_canvas(&mut self, ctx: &egui::Context, origin: Pos2, pos: Pos2) -> Vec2 {
        let point = placement::point_at(pos, origin, self.zoom);
        if let Some(bounds) = self.active_bounds()
            && let Some(handle) =
                placement::handle_at(placement::screen_rect(bounds, origin, self.zoom), pos)
        {
            if self.placement.is_none() {
                self.placement = Some(Placement::new(
                    ctx,
                    self.canvas.extract(&bounds),
                    bounds,
                    Some(bounds),
                ));
                self.selection = None;
                self.status.clear();
            }
            self.selection_drag = Some(Drag {
                handle,
                origin: point,
                bounds,
            });
            return Vec2::ZERO;
        }
        let world = self.world_bounds();
        let view = placement::screen_rect(world, origin, self.zoom);
        let offset = if self.commit_placement() {
            world.origin()
        } else {
            Point(0, 0)
        };
        if view.contains(pos) {
            self.start_gesture(
                self.canvas
                    .clamp(Point(point.0 - offset.0, point.1 - offset.1)),
            );
        } else {
            self.selection = None;
        }
        placement::offset(offset) * self.zoom
    }

    fn move_pointer(&mut self, pos: Pos2, point: Point) {
        if let Some((_, previous)) = &mut self.pan_drag {
            self.pan += pos - *previous;
            *previous = pos;
        } else if let (Some(drag), Some(item)) = (&self.selection_drag, &mut self.placement) {
            item.bounds = drag.bounds_at(point, self.canvas.bounds(), self.canvas_locked);
        } else {
            self.extend_gesture(point);
        }
    }

    fn paint_workspace(&mut self, ui: &egui::Ui, area: Rect, view: Rect, origin: Pos2) {
        self.update_texture(ui.ctx());
        let painter = ui.painter().with_clip_rect(area);
        let (backdrop, edge) = appearance::workspace_tones(self.theme);
        painter.rect_filled(area, 0.0, backdrop);
        painter.rect_filled(view.expand(1.0), 0.0, edge);
        painter.rect_filled(view, 0.0, Color32::WHITE);
        if let Some(texture) = &self.texture {
            let base = placement::screen_rect(self.canvas.bounds(), origin, self.zoom);
            checkerboard(&painter, base);
            painter.image(texture.id(), base, placement::UV, Color32::WHITE);
        }
        if let Some(item) = &self.placement
            && item.changed()
        {
            if let Some(cutout) = item.cutout {
                painter.rect_filled(
                    placement::screen_rect(cutout, origin, self.zoom),
                    0.0,
                    Color32::WHITE,
                );
            }
            let target = placement::screen_rect(item.bounds, origin, self.zoom);
            painter.image(item.texture.id(), target, placement::UV, Color32::WHITE);
        }
        self.paint_overlay(&painter.with_clip_rect(area.intersect(view)), origin);
        if let Some(bounds) = self.active_bounds() {
            let selection = placement::screen_rect(bounds, origin, self.zoom);
            paint_selection(&painter, selection);
            if selection.size().min_elem() >= 6.0 {
                let size = Vec2::splat((selection.size().min_elem() * 0.35).min(8.0));
                for (corner, _) in placement::corners(selection) {
                    let handle = Rect::from_center_size(corner, size);
                    painter.rect_filled(handle, 1.0, ACCENT);
                    painter.rect_stroke(
                        handle,
                        1.0,
                        Stroke::new(1.0, Color32::from_gray(32)),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
    }

    fn extend_gesture(&mut self, point: Point) {
        let Some(gesture) = &mut self.gesture else {
            return;
        };
        let point = self.canvas.clamp(point);
        if gesture.last == point {
            return;
        }
        if matches!(gesture.tool, Tool::Pen | Tool::Brush | Tool::Eraser) {
            self.canvas
                .line(gesture.last, point, gesture.color, gesture.width);
        }
        gesture.last = point;
    }

    fn start_gesture(&mut self, point: Point) {
        let color = if self.tool == Tool::Eraser {
            WHITE
        } else {
            Rgba(self.color.to_srgba_unmultiplied())
        };
        let width = if self.tool == Tool::Pen {
            1
        } else {
            self.width
        };
        match self.tool {
            Tool::Picker => {
                let [r, g, b, a] = self.canvas.color_at(point).0;
                self.color = Color32::from_rgba_unmultiplied(r, g, b, a);
                return;
            }
            Tool::Fill => {
                self.canvas.begin();
                self.canvas.fill(point, color);
                self.canvas.finish();
                return;
            }
            Tool::Pen | Tool::Brush | Tool::Eraser => {
                self.canvas.begin();
                self.canvas.line(point, point, color, width);
            }
            Tool::Select => self.selection = None,
            _ => {}
        }
        self.gesture = Some(Gesture {
            tool: self.tool,
            origin: point,
            last: point,
            color,
            width,
        });
    }

    fn paint_overlay(&self, painter: &egui::Painter, origin: Pos2) {
        let pos = |x: f32, y: f32| origin + egui::vec2(x, y) * self.zoom;
        let selection_rect = |bounds: &Bounds| {
            Rect::from_min_max(
                pos(bounds.x as f32, bounds.y as f32),
                pos((bounds.right + 1) as f32, (bounds.bottom + 1) as f32),
            )
        };

        if let Some(gesture) = &self.gesture {
            let a = pos(gesture.origin.0 as f32 + 0.5, gesture.origin.1 as f32 + 0.5);
            let b = pos(gesture.last.0 as f32 + 0.5, gesture.last.1 as f32 + 0.5);
            let rect = Rect::from_two_pos(a, b);
            let [r, g, b_channel, alpha] = gesture.color.0;
            let stroke = Stroke::new(
                gesture.width as f32 * self.zoom,
                Color32::from_rgba_unmultiplied(r, g, b_channel, alpha),
            );
            match gesture.tool {
                Tool::Line => {
                    painter.line_segment([a, b], stroke);
                }
                Tool::Rectangle if rect.width() > 0.0 && rect.height() > 0.0 => {
                    painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle);
                }
                Tool::Ellipse if rect.width() > 0.0 && rect.height() > 0.0 => {
                    painter.add(egui::Shape::ellipse_stroke(
                        rect.center(),
                        rect.size() * 0.5,
                        stroke,
                    ));
                }
                Tool::Rectangle | Tool::Ellipse => {
                    painter.line_segment([a, b], stroke);
                }
                Tool::Select => paint_selection(
                    painter,
                    selection_rect(&Bounds::between(gesture.origin, gesture.last)),
                ),
                _ => {}
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            let mut choice = None;
            egui::Modal::new(egui::Id::unique("save_changes")).show(ctx, |ui| {
                ui.heading("Değişiklikler kaydedilsin mi?");
                ui.horizontal(|ui| {
                    if ui.button("Kaydet").clicked() {
                        choice = Some(true);
                    }
                    if ui.button("Kaydetmeden devam et").clicked() {
                        choice = Some(false);
                    }
                    if ui.button("İptal").clicked() {
                        self.pending = None;
                    }
                });
            });
            if let Some(save) = choice {
                if !save || self.save(false) {
                    if let Some(action) = self.pending.take() {
                        self.perform(action, ctx);
                    }
                } else {
                    self.pending = None;
                }
            }
        }
        if let Some(mut dialog) = self.resize.take() {
            let mut apply = false;
            let modal = egui::Modal::new(egui::Id::unique("resize")).show(ctx, |ui| {
                let title = match dialog.kind {
                    ResizeKind::Canvas => "Tuval boyutu",
                    ResizeKind::Image => "Görseli yeniden boyutlandır",
                };
                ui.heading(title);
                if matches!(dialog.kind, ResizeKind::Canvas) {
                    ui.label("Çizim sol üstte kalır. Küçültülen kenarlar kırpılır.");
                }
                ui.horizontal(|ui| {
                    ui.label("Genişlik");
                    ui.add(
                        egui::DragValue::new(&mut dialog.width)
                            .range(1..=MAX_SIDE)
                            .suffix(" px"),
                    );
                    ui.label("Yükseklik");
                    ui.add(
                        egui::DragValue::new(&mut dialog.height)
                            .range(1..=MAX_SIDE)
                            .suffix(" px"),
                    );
                });
                ui.horizontal(|ui| {
                    apply = ui.button("Uygula").clicked();
                    if ui.button("İptal").clicked() {
                        ui.close();
                    }
                });
            });
            if apply {
                self.apply_resize(dialog);
            } else if !modal.should_close() {
                self.resize = Some(dialog);
            }
        }
    }
}

impl eframe::App for PaintApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if !ctx.text_edit_focused() {
            return;
        }

        // eframe leaves image clipboard shortcuts to the canvas. Text inputs still
        // need the usual egui text clipboard events while they have focus.
        input.events.retain_mut(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = *event
            else {
                return true;
            };
            let replacement = if modifiers.command_only() {
                match key {
                    Key::C | Key::Insert => Some(egui::Event::Copy),
                    Key::X => Some(egui::Event::Cut),
                    Key::V => pasted_text(),
                    _ => return true,
                }
            } else if modifiers.matches_exact(Modifiers::SHIFT) && key == Key::Insert {
                pasted_text()
            } else {
                return true;
            };
            if let Some(replacement) = replacement {
                *event = replacement;
                true
            } else {
                false
            }
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let value = match self.theme {
            egui::Theme::Light => "light",
            egui::Theme::Dark => "dark",
        };
        storage.set_string(THEME_KEY, value.to_owned());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|input| input.viewport().close_requested())
            && !self.allow_exit
            && (self.canvas.dirty() || self.placement_changed())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.commit_placement();
            self.pending = Some(Action::Exit);
            self.resize = None;
        }
        let enabled = self.pending.is_none() && self.resize.is_none();
        if enabled && !ctx.text_edit_focused() {
            self.keyboard(&ctx);
        }
        if self.pending.is_none()
            && self.resize.is_none()
            && let Some(path) = ctx.input(|input| {
                input
                    .raw
                    .dropped_files
                    .first()
                    .map(|file| file.path().to_path_buf())
            })
        {
            self.request(Action::Open(path), &ctx);
        }

        egui::Panel::top("toolbar")
            .frame(appearance::panel(ui.visuals(), 9, 6))
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.file_bar(ui));
            });
        egui::Panel::bottom("status")
            .frame(appearance::panel(ui.visuals(), 9, 6))
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.status_bar(ui));
            });
        egui::Panel::left("drawing_tools")
            .exact_size(88.0)
            .resizable(false)
            .frame(appearance::panel(ui.visuals(), 6, 8))
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.tool_rail(ui));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                self.workspace(ui, self.pending.is_none() && self.resize.is_none());
            });
        self.dialogs(&ctx);
    }
}

fn pasted_text() -> Option<egui::Event> {
    let text = arboard::Clipboard::new().ok()?.get_text().ok()?;
    (!text.is_empty()).then(|| egui::Event::Paste(text.replace("\r\n", "\n")))
}

fn checkerboard(painter: &egui::Painter, rect: Rect) {
    let visible = painter.clip_rect().intersect(rect);
    if !visible.is_positive() {
        return;
    }
    const TILE: f32 = 14.0;
    painter.rect_filled(visible, 0.0, Color32::from_gray(225));
    let columns = ((visible.min.x - rect.min.x) / TILE).floor() as i32
        ..((visible.max.x - rect.min.x) / TILE).ceil() as i32;
    let rows = ((visible.min.y - rect.min.y) / TILE).floor() as i32
        ..((visible.max.y - rect.min.y) / TILE).ceil() as i32;
    for row in rows {
        for column in columns.clone() {
            if (row + column) % 2 == 0 {
                let top = rect.min + egui::vec2(column as f32 * TILE, row as f32 * TILE);
                painter.rect_filled(
                    Rect::from_min_size(top, Vec2::splat(TILE)).intersect(visible),
                    0.0,
                    Color32::from_gray(196),
                );
            }
        }
    }
}

fn paint_selection(painter: &egui::Painter, rect: Rect) {
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(3.0, Color32::from_rgb(30, 40, 58)),
        egui::StrokeKind::Middle,
    );
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, ACCENT),
        egui::StrokeKind::Middle,
    );
}

fn save_image(path: &Path, pixels: &RgbaImage) -> Result<(), Box<dyn std::error::Error>> {
    let format = ImageFormat::from_path(path)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Bmp
    ) {
        return Err("PNG, JPEG veya BMP uzantısı seçin.".into());
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    if format == ImageFormat::Jpeg {
        let mut background = RgbaImage::from_pixel(pixels.width(), pixels.height(), WHITE);
        image::imageops::overlay(&mut background, pixels, 0, 0);
        let rgb = image::DynamicImage::ImageRgba8(background).into_rgb8();
        rgb.write_to(file.as_file_mut(), format)?;
    } else {
        pixels.write_to(file.as_file_mut(), format)?;
    }
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasting_into_a_locked_canvas_fits_the_image_without_growing_the_canvas() {
        let ctx = egui::Context::default();
        let mut app = PaintApp::blank(egui::Theme::Light);
        app.canvas = Canvas::blank(100, 80);
        app.toggle_canvas_lock();
        let ink = Rgba([80, 120, 160, 255]);
        app.stage_paste(&ctx, RgbaImage::from_pixel(200, 100, ink));
        assert_eq!(app.active_bounds(), Some(Bounds::at(Point(0, 0), 100, 50)));
        assert!(app.commit_placement());
        assert_eq!(app.canvas.pixels.dimensions(), (100, 80));
        assert_eq!(app.canvas.color_at(Point(99, 49)), ink);
        assert_eq!(app.canvas.color_at(Point(99, 50)), WHITE);
    }

    #[test]
    fn pointer_can_move_and_resize_a_paste_past_the_upper_left_before_one_undoable_commit() {
        let ctx = egui::Context::default();
        let mut app = PaintApp::blank(egui::Theme::Light);
        app.canvas = Canvas::blank(100, 100);
        let ink = Rgba([80, 120, 160, 255]);
        app.stage_paste(&ctx, RgbaImage::from_pixel(40, 40, ink));

        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
                    events,
                    ..Default::default()
                },
                |ui| app.workspace(ui, true),
            );
            // Headless tests have no renderer to apply the pending texture updates.
            output.textures_delta.clear();
        };
        let drag = |from, to| {
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            };
            vec![
                egui::Event::PointerMoved(from),
                button(from, true),
                egui::Event::PointerMoved(to),
                button(to, false),
            ]
        };
        frame(Vec::new());
        frame(drag(egui::pos2(370.0, 270.0), egui::pos2(400.0, 290.0)));
        frame(drag(egui::pos2(420.0, 310.0), egui::pos2(435.0, 322.0)));

        frame(drag(egui::pos2(405.0, 290.0), egui::pos2(360.0, 255.0)));

        assert_eq!(
            app.active_bounds(),
            Some(Bounds::at(Point(-15, -15), 55, 52))
        );
        assert_eq!(app.world_bounds(), Bounds::at(Point(-15, -15), 115, 115));
        assert!(!app.canvas.dirty());
        assert!(app.commit_placement());
        assert_eq!(app.canvas.pixels.dimensions(), (115, 115));
        assert_eq!(app.canvas.color_at(Point(54, 51)), ink);
        assert_eq!(app.canvas.color_at(Point(0, 0)), ink);
        assert_eq!(app.canvas.color_at(Point(114, 114)), WHITE);
        app.history(false);
        assert!(!app.canvas.dirty());
        assert_eq!(app.canvas.pixels.dimensions(), (100, 100));
        assert_eq!(app.canvas.color_at(Point(54, 51)), WHITE);
        app.history(true);
        assert_eq!(app.canvas.color_at(Point(54, 51)), ink);
    }

    #[test]
    fn png_preserves_alpha_when_saving_and_replacing_a_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("tuval.png");
        let mut pixels = RgbaImage::from_pixel(2, 2, WHITE);
        save_image(&path, &pixels).unwrap();
        pixels.put_pixel(1, 1, Rgba([190, 80, 100, 72]));
        save_image(&path, &pixels).unwrap();
        assert_eq!(open_image(&path).unwrap(), pixels);
    }

    #[test]
    fn jpeg_composites_transparent_pixels_on_white() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("tuval.jpg");
        let pixels = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 0]));
        save_image(&path, &pixels).unwrap();
        assert_eq!(*open_image(&path).unwrap().get_pixel(4, 4), WHITE);
    }
}
