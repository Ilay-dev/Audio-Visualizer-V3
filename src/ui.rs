use crate::audio::{AudioSourceMode, SharedAudioState};
use crate::i18n::{Language, tr};
use crate::state::{
    AppState, AutoCycleFilter, FpsMode, PALETTES, PRESETS, PresetCategory, RenderScale,
    VisualizerMode,
};
use egui::{
    Align, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Margin, Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, pos2, vec2,
};
use std::sync::Arc;
use winit::window::ResizeDirection;

// Strict monochrome palette (black, white, neutral grays only)
const BG_CANVAS: Color32 = Color32::from_rgb(9, 9, 11); // #09090B
const BG_CARD: Color32 = Color32::from_rgb(14, 15, 18); // #0E0F12
const BG_MODAL: Color32 = Color32::from_rgb(17, 18, 22); // #111216
const BG_CONTROL: Color32 = Color32::from_rgb(22, 24, 29); // #16181D
const BG_CONTROL_HOVER: Color32 = Color32::from_rgb(31, 33, 40);
const BG_ROW_ACTIVE: Color32 = Color32::from_rgb(25, 27, 33); // #191B21
const BG_CAPSULE: Color32 = Color32::from_rgb(11, 12, 15); // #0B0C0F

const BORDER_CARD: Color32 = Color32::from_rgb(28, 30, 36); // #1C1E24
const BORDER_CTRL: Color32 = Color32::from_rgb(38, 41, 50); // #262932
const BORDER_ACTIVE: Color32 = Color32::from_rgb(52, 56, 68); // #343844

const TEXT_PRIMARY: Color32 = Color32::from_rgb(244, 244, 245); // #F4F4F5
const TEXT_SECONDARY: Color32 = Color32::from_rgb(142, 146, 158); // #8E929E
const TEXT_MUTED: Color32 = Color32::from_rgb(99, 103, 115); // #636773
const PURE_WHITE: Color32 = Color32::from_rgb(255, 255, 255);
const BUTTON_LIGHT: Color32 = Color32::from_rgb(228, 228, 231);
const CLOSE_HOVER_RED: Color32 = Color32::from_rgb(196, 43, 28);

#[derive(Clone, Debug)]
pub struct MonitorDesc {
    pub index: usize,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiView {
    AllPresets,
    Subtle,
    Atmospheric,
    Party,
    CustomMix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Audio,
    Performance,
    Beamer,
}

pub struct UiState {
    pub active_view: UiView,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub beamer_menu_open: bool,
    pub setup_pending: bool,
    pub setup_selected_lang: Language,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_view: UiView::AllPresets,
            settings_open: false,
            settings_tab: SettingsTab::Audio,
            beamer_menu_open: false,
            setup_pending: false,
            setup_selected_lang: Language::German,
        }
    }
}

#[derive(Default)]
pub struct UiActions {
    pub win_minimize: bool,
    pub win_toggle_maximize: bool,
    pub win_close: bool,
    pub win_drag: bool,
    pub win_resize: Option<ResizeDirection>,
    pub toggle_visualizer: bool,
    pub toggle_fullscreen: bool,
    pub send_to_monitor: Option<(usize, bool)>,
    pub refresh_devices: bool,
    pub audio_source_changed: bool,
    pub confirm_language: Option<Language>,
}

#[cfg(target_os = "linux")]
fn read_first_existing_font(paths: &[&str]) -> Option<Vec<u8>> {
    for p in paths {
        if let Ok(bytes) = std::fs::read(p) {
            return Some(bytes);
        }
    }
    None
}

pub fn build_font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let mut regular_key: Option<String> = None;
    let mut semibold_key: Option<String> = None;

    #[cfg(target_os = "windows")]
    {
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts
                .font_data
                .insert("ui_regular".to_owned(), Arc::new(FontData::from_owned(bytes)));
            regular_key = Some("ui_regular".to_owned());
        }
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisb.ttf") {
            fonts
                .font_data
                .insert("ui_semibold".to_owned(), Arc::new(FontData::from_owned(bytes)));
            semibold_key = Some("ui_semibold".to_owned());
        }
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
            fonts
                .font_data
                .insert("ui_sym".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.push("ui_sym".to_owned());
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        const LINUX_REGULAR_CANDIDATES: &[&str] = &[
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
            "/usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/gnu-free/FreeSans.ttf",
        ];
        const LINUX_SEMIBOLD_CANDIDATES: &[&str] = &[
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-M.ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        ];

        if let Some(bytes) = read_first_existing_font(LINUX_REGULAR_CANDIDATES) {
            fonts
                .font_data
                .insert("ui_regular".to_owned(), Arc::new(FontData::from_owned(bytes)));
            regular_key = Some("ui_regular".to_owned());
        }
        if let Some(bytes) = read_first_existing_font(LINUX_SEMIBOLD_CANDIDATES) {
            fonts
                .font_data
                .insert("ui_semibold".to_owned(), Arc::new(FontData::from_owned(bytes)));
            semibold_key = Some("ui_semibold".to_owned());
        }
    }

    if let Some(ref reg) = regular_key {
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, reg.clone());
        }
    }

    let mut semibold_list = Vec::new();
    if let Some(sb) = semibold_key {
        semibold_list.push(sb);
    }
    if let Some(reg) = regular_key {
        semibold_list.push(reg);
    }
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        for f in prop {
            if !semibold_list.contains(f) {
                semibold_list.push(f.clone());
            }
        }
    }
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold_list);

    fonts
}

pub fn configure_fonts(ctx: &egui::Context) {
    ctx.set_fonts(build_font_definitions());
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_MODAL;
    visuals.panel_fill = BG_CANVAS;
    visuals.extreme_bg_color = BG_CAPSULE;
    visuals.faint_bg_color = BG_CONTROL;

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_CARD);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_CONTROL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_CTRL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = BG_CONTROL_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_ACTIVE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, PURE_WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(42, 45, 55);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, PURE_WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = Color32::from_rgb(56, 60, 72);
    visuals.selection.stroke = Stroke::new(1.0, PURE_WHITE);
    ctx.set_visuals(visuals);
}

fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

fn paint_gear_icon(painter: &egui::Painter, center: Pos2, r: f32, color: Color32) {
    let s = Stroke::new(1.4, color);
    painter.circle_stroke(center, r * 0.48, s);
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::TAU / 6.0;
        let p0 = pos2(center.x + a.cos() * r * 0.62, center.y + a.sin() * r * 0.62);
        let p1 = pos2(center.x + a.cos() * r * 0.92, center.y + a.sin() * r * 0.92);
        painter.line_segment([p0, p1], s);
    }
}

fn paint_brand_circle(painter: &egui::Painter, center: Pos2, active: bool) {
    painter.circle_stroke(center, 8.5, Stroke::new(1.1, Color32::from_rgb(66, 70, 82)));
    let col = if active { PURE_WHITE } else { TEXT_PRIMARY };
    for (dx, h) in [(-3.0, 5.0), (0.0, 9.0), (3.0, 6.0)] {
        let r = Rect::from_center_size(pos2(center.x + dx, center.y), vec2(1.8, h));
        painter.rect_filled(r, 1.0, col);
    }
}

fn monochrome_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    label: &str,
    width: f32,
    show_value: bool,
) {
    let min = *range.start();
    let max = *range.end();
    ui.horizontal(|ui| {
        if !label.is_empty() {
            ui.allocate_ui_with_layout(
                vec2(96.0, 20.0),
                egui::Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(RichText::new(label).size(11.5).color(TEXT_SECONDARY));
                },
            );
        }

        let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
        if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let t = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                *value = min + t * (max - min);
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        let norm = ((*value - min) / (max - min).max(1e-5)).clamp(0.0, 1.0);
        let y = rect.center().y;
        let track_rect = Rect::from_min_max(pos2(rect.left(), y - 1.5), pos2(rect.right(), y + 1.5));
        let fill_x = rect.left() + norm * rect.width();
        let fill_rect = Rect::from_min_max(pos2(rect.left(), y - 1.5), pos2(fill_x, y + 1.5));

        let painter = ui.painter();
        painter.rect_filled(track_rect, 2.0, BORDER_CTRL);
        painter.rect_filled(
            fill_rect,
            2.0,
            if resp.hovered() || resp.dragged() {
                PURE_WHITE
            } else {
                TEXT_PRIMARY
            },
        );
        let knob_r = if resp.hovered() || resp.dragged() { 5.2 } else { 4.2 };
        painter.circle_filled(pos2(fill_x, y), knob_r, PURE_WHITE);

        if show_value {
            ui.label(
                RichText::new(format!("{:.0}", *value))
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        }
    });
}

fn pill_button(ui: &mut egui::Ui, label: &str, active: bool, min_w: f32, height: f32) -> egui::Response {
    let fill = if active { PURE_WHITE } else { BG_CONTROL };
    let text_col = if active { BG_CANVAS } else { TEXT_PRIMARY };
    let stroke = if active {
        Stroke::NONE
    } else {
        Stroke::new(1.0, BORDER_CTRL)
    };
    let font = if active {
        semibold_font(12.0)
    } else {
        FontId::proportional(12.0)
    };
    ui.add(
        egui::Button::new(RichText::new(label).font(font).color(text_col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(min_w, height)),
    )
}

fn segmented_capsule<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    items: &[(T, &str)],
    height: f32,
) -> bool {
    let mut changed = false;
    Frame::new()
        .fill(BG_CAPSULE)
        .stroke(Stroke::new(1.0, BORDER_CARD))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(val, label) in items {
                    let active = *current == val;
                    let fill = if active { PURE_WHITE } else { Color32::TRANSPARENT };
                    let col = if active { BG_CANVAS } else { TEXT_SECONDARY };
                    let font = if active {
                        semibold_font(11.5)
                    } else {
                        FontId::proportional(11.5)
                    };
                    let resp = ui.add(
                        egui::Button::new(RichText::new(label).font(font).color(col))
                            .fill(fill)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(vec2(0.0, height)),
                    );
                    if resp.clicked() && !active {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

// ---------------------------------------------------------------------------
// Custom Frameless Top Bar + 8-Direction Resize Borders
// ---------------------------------------------------------------------------
fn draw_custom_titlebar(
    ui: &mut egui::Ui,
    viz_open: bool,
    is_maximized: bool,
    actions: &mut UiActions,
) {
    let bar_h = 34.0;
    egui::Panel::top("custom_titlebar")
        .exact_size(bar_h)
        .frame(Frame::new().fill(BG_CANVAS).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            let full = ui.available_rect_before_wrap();
            let btn_w = 38.0;
            let right_w = btn_w * 3.0;
            let drag_rect = Rect::from_min_max(
                full.min,
                pos2((full.right() - right_w - 6.0).max(full.left() + 60.0), full.bottom()),
            );

            paint_brand_circle(ui.painter(), pos2(full.left() + 18.0, full.center().y), viz_open);
            ui.painter().text(
                pos2(full.left() + 34.0, full.center().y),
                egui::Align2::LEFT_CENTER,
                "Visualizer v3",
                semibold_font(12.5),
                TEXT_PRIMARY,
            );

            let drag_inner = if is_maximized {
                drag_rect
            } else {
                Rect::from_min_max(pos2(drag_rect.left() + 5.0, drag_rect.top() + 5.0), drag_rect.max)
            };
            let drag_resp = ui.interact(
                drag_inner,
                egui::Id::from(egui::ViewportId::from_hash_of("titlebar_drag")),
                Sense::click_and_drag(),
            );
            if drag_resp.double_clicked() {
                actions.win_toggle_maximize = true;
            } else if drag_resp.hovered()
                && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
            {
                actions.win_drag = true;
            }

            let cy = full.center().y;
            let min_rect = Rect::from_center_size(
                pos2(full.right() - btn_w * 2.5 - 6.0, cy),
                vec2(btn_w, 26.0),
            );
            let max_rect = Rect::from_center_size(
                pos2(full.right() - btn_w * 1.5 - 6.0, cy),
                vec2(btn_w, 26.0),
            );
            let cls_rect = Rect::from_center_size(
                pos2(full.right() - btn_w * 0.5 - 6.0, cy),
                vec2(btn_w, 26.0),
            );

            let min_resp = ui.interact(
                min_rect,
                egui::Id::from(egui::ViewportId::from_hash_of("tb_min")),
                Sense::click(),
            );
            let max_resp = ui.interact(
                max_rect,
                egui::Id::from(egui::ViewportId::from_hash_of("tb_max")),
                Sense::click(),
            );
            let cls_resp = ui.interact(
                cls_rect,
                egui::Id::from(egui::ViewportId::from_hash_of("tb_cls")),
                Sense::click(),
            );

            let p = ui.painter();

            if min_resp.hovered() {
                p.rect_filled(min_rect, 6.0, BG_CONTROL_HOVER);
            }
            let min_col = if min_resp.hovered() { PURE_WHITE } else { TEXT_SECONDARY };
            p.line_segment(
                [
                    pos2(min_rect.center().x - 5.0, min_rect.center().y),
                    pos2(min_rect.center().x + 5.0, min_rect.center().y),
                ],
                Stroke::new(1.3, min_col),
            );
            if min_resp.clicked() {
                actions.win_minimize = true;
            }

            if max_resp.hovered() {
                p.rect_filled(max_rect, 6.0, BG_CONTROL_HOVER);
            }
            let max_col = if max_resp.hovered() { PURE_WHITE } else { TEXT_SECONDARY };
            let mc = max_rect.center();
            if is_maximized {
                let front = Rect::from_center_size(pos2(mc.x - 1.5, mc.y + 1.5), vec2(7.5, 7.5));
                p.rect_stroke(front, 1.0, Stroke::new(1.2, max_col), egui::StrokeKind::Inside);
                p.line_segment(
                    [pos2(mc.x - 2.0, mc.y - 4.0), pos2(mc.x + 4.5, mc.y - 4.0)],
                    Stroke::new(1.2, max_col),
                );
                p.line_segment(
                    [pos2(mc.x + 4.5, mc.y - 4.0), pos2(mc.x + 4.5, mc.y + 2.5)],
                    Stroke::new(1.2, max_col),
                );
            } else {
                let sq = Rect::from_center_size(mc, vec2(9.0, 9.0));
                p.rect_stroke(sq, 1.0, Stroke::new(1.2, max_col), egui::StrokeKind::Inside);
            }
            if max_resp.clicked() {
                actions.win_toggle_maximize = true;
            }

            if cls_resp.hovered() {
                p.rect_filled(cls_rect, 6.0, CLOSE_HOVER_RED);
            }
            let cls_col = if cls_resp.hovered() { PURE_WHITE } else { TEXT_SECONDARY };
            let cc = cls_rect.center();
            p.line_segment(
                [pos2(cc.x - 4.5, cc.y - 4.5), pos2(cc.x + 4.5, cc.y + 4.5)],
                Stroke::new(1.3, cls_col),
            );
            p.line_segment(
                [pos2(cc.x + 4.5, cc.y - 4.5), pos2(cc.x - 4.5, cc.y + 4.5)],
                Stroke::new(1.3, cls_col),
            );
            if cls_resp.clicked() {
                actions.win_close = true;
            }
        });
}

fn handle_window_resize_borders(ctx: &egui::Context, is_maximized: bool, actions: &mut UiActions) {
    let screen = ctx.content_rect();
    if !is_maximized {
        let fg = ctx.layer_painter(egui::LayerId::new(
            Order::Foreground,
            egui::Id::from(egui::ViewportId::from_hash_of("outer_border")),
        ));
        fg.rect_stroke(
            screen.shrink(0.5),
            0.0,
            Stroke::new(1.0, Color32::from_rgb(30, 32, 38)),
            egui::StrokeKind::Inside,
        );

        let b = 5.0;
        let zones = [
            (
                "rz_nw",
                Rect::from_min_max(screen.min, pos2(screen.left() + b * 2.0, screen.top() + b * 2.0)),
                ResizeDirection::NorthWest,
                CursorIcon::ResizeNwSe,
            ),
            (
                "rz_ne",
                Rect::from_min_max(
                    pos2(screen.right() - b * 2.0, screen.top()),
                    pos2(screen.right(), screen.top() + b * 2.0),
                ),
                ResizeDirection::NorthEast,
                CursorIcon::ResizeNeSw,
            ),
            (
                "rz_sw",
                Rect::from_min_max(
                    pos2(screen.left(), screen.bottom() - b * 2.0),
                    pos2(screen.left() + b * 2.0, screen.bottom()),
                ),
                ResizeDirection::SouthWest,
                CursorIcon::ResizeNeSw,
            ),
            (
                "rz_se",
                Rect::from_min_max(
                    pos2(screen.right() - b * 2.0, screen.bottom() - b * 2.0),
                    screen.max,
                ),
                ResizeDirection::SouthEast,
                CursorIcon::ResizeNwSe,
            ),
            (
                "rz_n",
                Rect::from_min_max(
                    pos2(screen.left() + b * 2.0, screen.top()),
                    pos2(screen.right() - b * 2.0, screen.top() + b),
                ),
                ResizeDirection::North,
                CursorIcon::ResizeVertical,
            ),
            (
                "rz_s",
                Rect::from_min_max(
                    pos2(screen.left() + b * 2.0, screen.bottom() - b),
                    pos2(screen.right() - b * 2.0, screen.bottom()),
                ),
                ResizeDirection::South,
                CursorIcon::ResizeVertical,
            ),
            (
                "rz_w",
                Rect::from_min_max(
                    pos2(screen.left(), screen.top() + b * 2.0),
                    pos2(screen.left() + b, screen.bottom() - b * 2.0),
                ),
                ResizeDirection::West,
                CursorIcon::ResizeHorizontal,
            ),
            (
                "rz_e",
                Rect::from_min_max(
                    pos2(screen.right() - b, screen.top() + b * 2.0),
                    pos2(screen.right(), screen.bottom() - b * 2.0),
                ),
                ResizeDirection::East,
                CursorIcon::ResizeHorizontal,
            ),
        ];

        egui::Area::new(egui::Id::from(egui::ViewportId::from_hash_of("resize_layer")))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                for (tag, rect, dir, cursor) in zones {
                    let resp = ui.interact(
                        rect,
                        egui::Id::from(egui::ViewportId::from_hash_of(tag)),
                        Sense::hover(),
                    );
                    if resp.hovered() {
                        ctx.set_cursor_icon(cursor);
                        if ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                            actions.win_resize = Some(dir);
                        }
                    }
                }
            });
    }
}

// ---------------------------------------------------------------------------
// One-Time First-Run Language Setup Screen (No in-app language toggle)
// ---------------------------------------------------------------------------
pub fn draw_language_setup_screen(
    ui: &mut egui::Ui,
    ui_state: &mut UiState,
    is_maximized: bool,
) -> UiActions {
    let mut actions = UiActions::default();
    ui.spacing_mut().window_margin = Margin::ZERO;

    draw_custom_titlebar(ui, false, is_maximized, &mut actions);

    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG_CANVAS).inner_margin(Margin::same(16)))
        .show(ui, |ui| {
            let area = ui.available_rect_before_wrap();
            ui.vertical_centered(|ui| {
                let top_pad = ((area.height() - 320.0) * 0.45).max(16.0);
                ui.add_space(top_pad);

                    Frame::new()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0, BORDER_CARD))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::same(28))
                        .show(ui, |ui| {
                            ui.set_width(430.0);
                            ui.vertical_centered(|ui| {
                                let (icon_r, _) =
                                    ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                                paint_brand_circle(ui.painter(), icon_r.center(), true);
                                ui.add_space(10.0);

                                ui.label(
                                    RichText::new("Visualizer v3")
                                        .font(semibold_font(22.0))
                                        .color(PURE_WHITE),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Sprache auswählen  •  Choose your language")
                                        .size(13.0)
                                        .color(TEXT_SECONDARY),
                                );
                                ui.add_space(22.0);

                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 12.0;
                                    for (lang, title, sub) in [
                                        (
                                            Language::German,
                                            "Deutsch",
                                            "Oberfläche & Presets\nauf Deutsch",
                                        ),
                                        (
                                            Language::English,
                                            "English",
                                            "Interface & presets\nin English",
                                        ),
                                    ] {
                                        let sel = ui_state.setup_selected_lang == lang;
                                        let (rect, resp) = ui.allocate_exact_size(
                                            vec2(208.0, 88.0),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        let p = ui.painter();
                                        if sel {
                                            p.rect_filled(rect, 10.0, BG_ROW_ACTIVE);
                                            p.rect_stroke(
                                                rect,
                                                10.0,
                                                Stroke::new(1.2, BORDER_ACTIVE),
                                                egui::StrokeKind::Inside,
                                            );
                                            let bar = Rect::from_min_size(
                                                pos2(rect.left() + 1.5, rect.top() + 14.0),
                                                vec2(3.0, rect.height() - 28.0),
                                            );
                                            p.rect_filled(bar, 1.5, PURE_WHITE);
                                        } else {
                                            p.rect_filled(
                                                rect,
                                                10.0,
                                                if resp.hovered() {
                                                    BG_CONTROL_HOVER
                                                } else {
                                                    BG_CONTROL
                                                },
                                            );
                                            p.rect_stroke(
                                                rect,
                                                10.0,
                                                Stroke::new(1.0, BORDER_CTRL),
                                                egui::StrokeKind::Inside,
                                            );
                                        }

                                        p.text(
                                            pos2(rect.center().x, rect.top() + 26.0),
                                            egui::Align2::CENTER_CENTER,
                                            title,
                                            semibold_font(15.5),
                                            if sel { PURE_WHITE } else { TEXT_PRIMARY },
                                        );
                                        p.text(
                                            pos2(rect.center().x, rect.top() + 56.0),
                                            egui::Align2::CENTER_CENTER,
                                            sub,
                                            FontId::proportional(11.5),
                                            if sel { TEXT_SECONDARY } else { TEXT_MUTED },
                                        );

                                        if resp.clicked() {
                                            ui_state.setup_selected_lang = lang;
                                        }
                                    }
                                });

                                ui.add_space(24.0);
                                let confirm_label = match ui_state.setup_selected_lang {
                                    Language::German => "Weiter",
                                    Language::English => "Continue",
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(confirm_label)
                                                .font(semibold_font(13.5))
                                                .color(BG_CANVAS),
                                        )
                                        .fill(PURE_WHITE)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(9))
                                        .min_size(vec2(170.0, 38.0)),
                                    )
                                    .clicked()
                                {
                                    actions.confirm_language = Some(ui_state.setup_selected_lang);
                                }
                            });
                        });
            });
        });

    handle_window_resize_borders(ui.ctx(), is_maximized, &mut actions);
    actions
}

// ---------------------------------------------------------------------------
// Clean 2-Card Layout (Custom Titlebar + Left Sidebar + Main Preset Area)
// ---------------------------------------------------------------------------
#[allow(clippy::too_many_arguments)]
pub fn draw_control_panel(
    ui: &mut egui::Ui,
    state: &mut AppState,
    ui_state: &mut UiState,
    audio_state: &SharedAudioState,
    viz_open: bool,
    viz_fullscreen: bool,
    is_maximized: bool,
    monitors: &[MonitorDesc],
    gpu_name: &str,
) -> UiActions {
    let mut actions = UiActions::default();
    ui.spacing_mut().window_margin = Margin::ZERO;

    draw_custom_titlebar(ui, viz_open, is_maximized, &mut actions);

    egui::Panel::left("left_sidebar")
        .exact_size(238.0)
        .resizable(false)
        .frame(
            Frame::new()
                .fill(BG_CANVAS)
                .inner_margin(Margin { left: 8, right: 4, top: 2, bottom: 8 }),
        )
        .show(ui, |ui| {
            Frame::new()
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0, BORDER_CARD))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_height(ui.available_height());
                    draw_sidebar(
                        ui,
                        state,
                        ui_state,
                        audio_state,
                        viz_open,
                        viz_fullscreen,
                        monitors,
                        &mut actions,
                    );
                });
        });

    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(BG_CANVAS)
                .inner_margin(Margin { left: 4, right: 8, top: 2, bottom: 8 }),
        )
        .show(ui, |ui| {
            Frame::new()
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0, BORDER_CARD))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_height(ui.available_height());
                    draw_main_content(ui, state, ui_state);
                });
        });

    if ui_state.settings_open {
        draw_settings_modal(
            ui.ctx(),
            state,
            ui_state,
            audio_state,
            gpu_name,
            &mut actions,
        );
    }

    handle_window_resize_borders(ui.ctx(), is_maximized, &mut actions);
    actions
}

#[allow(clippy::too_many_arguments)]
fn draw_sidebar(
    ui: &mut egui::Ui,
    state: &mut AppState,
    ui_state: &mut UiState,
    audio_state: &SharedAudioState,
    viz_open: bool,
    viz_fullscreen: bool,
    monitors: &[MonitorDesc],
    actions: &mut UiActions,
) {
    let s = tr(state.language);
    let w = ui.available_width();
    let launch_fill = if viz_open { BG_CONTROL } else { PURE_WHITE };
    let launch_fg = if viz_open { TEXT_PRIMARY } else { BG_CANVAS };
    let launch_label = if viz_open {
        s.close_visualizer
    } else {
        s.start_visualizer
    };
    if ui
        .add(
            egui::Button::new(
                RichText::new(launch_label)
                    .font(semibold_font(12.5))
                    .color(launch_fg),
            )
            .fill(launch_fill)
            .stroke(if viz_open {
                Stroke::new(1.0, BORDER_CTRL)
            } else {
                Stroke::NONE
            })
            .corner_radius(CornerRadius::same(8))
            .min_size(vec2(w, 34.0)),
        )
        .clicked()
    {
        actions.toggle_visualizer = true;
    }

    if viz_open {
        ui.add_space(6.0);
        if pill_button(
            ui,
            if viz_fullscreen { s.exit_fullscreen } else { s.enter_fullscreen },
            viz_fullscreen,
            w,
            28.0,
        )
        .clicked()
        {
            actions.toggle_fullscreen = true;
        }
    }

    if monitors.len() > 1 {
        ui.add_space(6.0);
        if pill_button(ui, s.send_to_display, ui_state.beamer_menu_open, w, 26.0).clicked() {
            ui_state.beamer_menu_open = !ui_state.beamer_menu_open;
        }
        if ui_state.beamer_menu_open {
            ui.add_space(4.0);
            Frame::new()
                .fill(BG_CAPSULE)
                .stroke(Stroke::new(1.0, BORDER_CARD))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    for m in monitors {
                        ui.label(RichText::new(&m.label).size(11.0).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            if ui.small_button(s.monitor_window).clicked() {
                                if !viz_open {
                                    actions.toggle_visualizer = true;
                                }
                                actions.send_to_monitor = Some((m.index, false));
                            }
                            if ui.small_button(s.monitor_fullscreen).clicked() {
                                if !viz_open {
                                    actions.toggle_visualizer = true;
                                }
                                actions.send_to_monitor = Some((m.index, true));
                            }
                        });
                    }
                });
        }
    }

    ui.add_space(16.0);
    ui.label(
        RichText::new(s.section_presets)
            .font(semibold_font(10.5))
            .color(TEXT_MUTED),
    );
    ui.add_space(6.0);

    let subtle_n = PRESETS.iter().filter(|p| p.category == PresetCategory::Subtle).count();
    let atmo_n = PRESETS.iter().filter(|p| p.category == PresetCategory::Atmospheric).count();
    let party_n = PRESETS.iter().filter(|p| p.category == PresetCategory::Party).count();

    for (view, label, count) in [
        (UiView::AllPresets, s.nav_all, PRESETS.len()),
        (UiView::Subtle, s.nav_subtle, subtle_n),
        (UiView::Atmospheric, s.nav_atmospheric, atmo_n),
        (UiView::Party, s.nav_party, party_n),
        (UiView::CustomMix, s.nav_custom, VisualizerMode::ALL.len()),
    ] {
        let selected = ui_state.active_view == view;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, 7.0, BG_ROW_ACTIVE);
            painter.rect_stroke(rect, 7.0, Stroke::new(1.0, BORDER_ACTIVE), egui::StrokeKind::Inside);
            let bar = Rect::from_min_size(
                pos2(rect.left() + 1.0, rect.top() + 7.0),
                vec2(2.5, rect.height() - 14.0),
            );
            painter.rect_filled(bar, 1.5, PURE_WHITE);
        } else if resp.hovered() {
            painter.rect_filled(rect, 7.0, Color32::from_rgb(20, 22, 27));
        }

        painter.text(
            pos2(rect.left() + 13.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            if selected { semibold_font(12.5) } else { FontId::proportional(12.5) },
            if selected { PURE_WHITE } else { TEXT_SECONDARY },
        );
        painter.text(
            pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{count}"),
            FontId::proportional(11.0),
            TEXT_MUTED,
        );

        if resp.clicked() {
            ui_state.active_view = view;
        }
        ui.add_space(2.0);
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(10.0);

    ui.label(
        RichText::new(s.section_audio)
            .font(semibold_font(10.5))
            .color(TEXT_MUTED),
    );
    ui.add_space(6.0);

    let mut mode_cur = state.audio_config.mode;
    if segmented_capsule(
        ui,
        &mut mode_cur,
        &[
            (AudioSourceMode::SystemLoopback, s.audio_system),
            (AudioSourceMode::Microphone, s.audio_mic),
            (AudioSourceMode::DemoBeat, s.audio_demo),
        ],
        23.0,
    ) {
        state.audio_config.mode = mode_cur;
        state.audio_config.device_id = None;
        actions.audio_source_changed = true;
    }

    if state.audio_config.mode != AudioSourceMode::DemoBeat {
        ui.add_space(6.0);
        let devices = match state.audio_config.mode {
            AudioSourceMode::SystemLoopback => &audio_state.devices_loopback,
            AudioSourceMode::Microphone => &audio_state.devices_mic,
            AudioSourceMode::DemoBeat => &audio_state.devices_loopback,
        };
        let current_label = match &state.audio_config.device_id {
            None => s.default_device.to_string(),
            Some(id) => devices
                .iter()
                .find(|d| &d.id == id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| s.default_device.to_string()),
        };
        egui::ComboBox::from_id_salt("sidebar_audio_dev")
            .selected_text(current_label)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(state.audio_config.device_id.is_none(), s.default_device)
                    .clicked()
                {
                    state.audio_config.device_id = None;
                    actions.audio_source_changed = true;
                }
                for dev in devices {
                    let sel = state.audio_config.device_id.as_deref() == Some(dev.id.as_str());
                    if ui.selectable_label(sel, &dev.name).clicked() {
                        state.audio_config.device_id = Some(dev.id.clone());
                        actions.audio_source_changed = true;
                    }
                }
            });
    }

    ui.add_space(8.0);
    let (spec_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    {
        let p = ui.painter();
        p.rect_filled(spec_rect, 6.0, BG_CANVAS);
        p.rect_stroke(spec_rect, 6.0, Stroke::new(1.0, BORDER_CARD), egui::StrokeKind::Inside);
        let bars = 18;
        let inner = spec_rect.shrink(4.0);
        let bw = inner.width() / bars as f32;
        for i in 0..bars {
            let idx = (i * 64) / bars;
            let v = (state.last_audio_frame.bands[idx] / 1.1).clamp(0.0, 1.0);
            let h = (v * inner.height()).max(2.0);
            let x = inner.left() + i as f32 * bw + 1.0;
            let bar_r = Rect::from_min_max(
                pos2(x, inner.bottom() - h),
                pos2(x + (bw - 2.0).max(1.5), inner.bottom()),
            );
            let shade = (115.0 + v * 140.0) as u8;
            p.rect_filled(bar_r, 1.5, Color32::from_rgb(shade, shade, shade));
        }
    }

    ui.add_space(8.0);
    let sw = (ui.available_width() - 106.0).max(60.0);
    monochrome_slider(ui, &mut state.dsp_params.gain, 0.2..=3.0, s.slider_sensitivity, sw, false);
    monochrome_slider(ui, &mut state.brightness, 0.3..=1.6, s.slider_brightness, sw, false);

    let rem = (ui.available_height() - 32.0).max(6.0);
    ui.add_space(rem);
    let (set_rect, set_resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if set_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().rect_filled(set_rect, 7.0, BG_CONTROL);
    }
    let set_col = if set_resp.hovered() || ui_state.settings_open {
        PURE_WHITE
    } else {
        TEXT_SECONDARY
    };
    paint_gear_icon(ui.painter(), pos2(set_rect.left() + 14.0, set_rect.center().y), 6.0, set_col);
    ui.painter().text(
        pos2(set_rect.left() + 30.0, set_rect.center().y),
        egui::Align2::LEFT_CENTER,
        s.settings,
        FontId::proportional(12.5),
        set_col,
    );
    if set_resp.clicked() {
        ui_state.settings_open = true;
    }
}

fn draw_main_content(ui: &mut egui::Ui, state: &mut AppState, ui_state: &UiState) {
    let s = tr(state.language);
    let view_title = match ui_state.active_view {
        UiView::AllPresets => s.view_all,
        UiView::Subtle => s.view_subtle,
        UiView::Atmospheric => s.view_atmospheric,
        UiView::Party => s.view_party,
        UiView::CustomMix => s.view_custom,
    };

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(view_title)
                .font(semibold_font(21.0))
                .color(PURE_WHITE),
        );

        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if pill_button(ui, s.auto_cycle, state.auto_cycle_enabled, 102.0, 28.0).clicked() {
                state.auto_cycle_enabled = !state.auto_cycle_enabled;
            }
            if state.auto_cycle_enabled {
                if pill_button(ui, s.skip_next, false, 68.0, 28.0).clicked() {
                    state.step_preset(1);
                }
                monochrome_slider(
                    ui,
                    &mut state.auto_cycle_interval_secs,
                    10.0..=180.0,
                    "",
                    72.0,
                    true,
                );
            }
            if pill_button(
                ui,
                if state.paused { s.resume } else { s.pause },
                state.paused,
                68.0,
                28.0,
            )
            .clicked()
            {
                state.paused = !state.paused;
            }
        });
    });

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(12.0);

    if ui_state.active_view == UiView::CustomMix {
        draw_custom_mix_view(ui, state);
    } else {
        draw_preset_grid(ui, state, ui_state);
    }
}

fn draw_preset_grid(ui: &mut egui::Ui, state: &mut AppState, ui_state: &UiState) {
    let lang = state.language;
    let presets: Vec<(usize, &crate::state::Preset)> = PRESETS
        .iter()
        .enumerate()
        .filter(|(_, p)| match ui_state.active_view {
            UiView::AllPresets | UiView::CustomMix => true,
            UiView::Subtle => p.category == PresetCategory::Subtle,
            UiView::Atmospheric => p.category == PresetCategory::Atmospheric,
            UiView::Party => p.category == PresetCategory::Party,
        })
        .collect();

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width();
            let cols = if avail_w >= 520.0 { 2 } else { 1 };
            let gap = 10.0;
            let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(200.0);

            for chunk in presets.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &(idx, preset) in chunk {
                        let is_active = state.selected_preset == Some(idx);
                        let (rect, resp) = ui.allocate_exact_size(vec2(card_w, 54.0), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }

                        let p = ui.painter();
                        if is_active {
                            p.rect_filled(rect, 9.0, BG_ROW_ACTIVE);
                            p.rect_stroke(
                                rect,
                                9.0,
                                Stroke::new(1.0, BORDER_ACTIVE),
                                egui::StrokeKind::Inside,
                            );
                            let bar = Rect::from_min_size(
                                pos2(rect.left() + 1.0, rect.top() + 9.0),
                                vec2(2.5, rect.height() - 18.0),
                            );
                            p.rect_filled(bar, 1.5, PURE_WHITE);
                        } else {
                            p.rect_filled(
                                rect,
                                9.0,
                                if resp.hovered() {
                                    Color32::from_rgb(20, 22, 28)
                                } else {
                                    BG_CONTROL
                                },
                            );
                            p.rect_stroke(
                                rect,
                                9.0,
                                Stroke::new(1.0, BORDER_CARD),
                                egui::StrokeKind::Inside,
                            );
                        }

                        let text_x = rect.left() + 14.0;
                        let clip = Rect::from_min_max(
                            pos2(text_x, rect.top()),
                            pos2(rect.right() - 12.0, rect.bottom()),
                        );
                        let cp = p.with_clip_rect(clip);
                        cp.text(
                            pos2(text_x, rect.center().y - 8.5),
                            egui::Align2::LEFT_CENTER,
                            preset.name_for(lang),
                            semibold_font(13.5),
                            if is_active { PURE_WHITE } else { TEXT_PRIMARY },
                        );
                        cp.text(
                            pos2(text_x, rect.center().y + 9.5),
                            egui::Align2::LEFT_CENTER,
                            preset.desc_for(lang),
                            FontId::proportional(11.5),
                            TEXT_MUTED,
                        );

                        if resp.clicked() {
                            state.apply_preset(idx);
                        }
                    }
                });
                ui.add_space(gap);
            }
        });
}

fn draw_custom_mix_view(ui: &mut egui::Ui, state: &mut AppState) {
    let lang = state.language;
    let s = tr(lang);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(
                RichText::new(s.viz_mode_header)
                    .font(semibold_font(10.5))
                    .color(TEXT_MUTED),
            );
            ui.add_space(6.0);

            let avail_w = ui.available_width();
            let gap = 8.0;
            let cols = if avail_w >= 540.0 { 3 } else { 2 };
            let btn_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(140.0);

            for chunk in VisualizerMode::ALL.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &m in chunk {
                        if pill_button(ui, m.name_for(lang), state.active_mode == m, btn_w, 30.0)
                            .clicked()
                        {
                            state.set_mode(m);
                        }
                    }
                });
                ui.add_space(6.0);
            }

            ui.add_space(14.0);
            ui.label(
                RichText::new(s.palette_header)
                    .font(semibold_font(10.5))
                    .color(TEXT_MUTED),
            );
            ui.add_space(6.0);

            let p_cols = 2;
            let p_w = ((avail_w - gap) / 2.0).max(160.0);
            for chunk in PALETTES.iter().enumerate().collect::<Vec<_>>().chunks(p_cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &(pi, pal) in chunk {
                        let sel = state.active_palette == pi;
                        let (r, resp) = ui.allocate_exact_size(vec2(p_w, 30.0), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let p = ui.painter();
                        p.rect_filled(
                            r,
                            8.0,
                            if sel {
                                PURE_WHITE
                            } else if resp.hovered() {
                                BG_CONTROL_HOVER
                            } else {
                                BG_CONTROL
                            },
                        );
                        if !sel {
                            p.rect_stroke(
                                r,
                                8.0,
                                Stroke::new(1.0, BORDER_CTRL),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let dot_col = Color32::from_rgb(
                            (pal.primary[0] * 255.0) as u8,
                            (pal.primary[1] * 255.0) as u8,
                            (pal.primary[2] * 255.0) as u8,
                        );
                        p.circle_filled(pos2(r.left() + 14.0, r.center().y), 4.5, dot_col);
                        p.text(
                            pos2(r.left() + 26.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            pal.name_for(lang),
                            if sel { semibold_font(12.0) } else { FontId::proportional(12.0) },
                            if sel { BG_CANVAS } else { TEXT_PRIMARY },
                        );
                        if resp.clicked() {
                            state.set_palette(pi);
                        }
                    }
                });
                ui.add_space(6.0);
            }

            ui.add_space(14.0);
            ui.label(
                RichText::new(s.fine_tuning_header)
                    .font(semibold_font(10.5))
                    .color(TEXT_MUTED),
            );
            ui.add_space(6.0);
            let sw = (avail_w * 0.45).clamp(140.0, 260.0);
            monochrome_slider(ui, &mut state.speed, 0.2..=2.5, s.slider_speed, sw, false);
            monochrome_slider(ui, &mut state.reactivity, 0.2..=2.5, s.slider_reactivity, sw, false);
            monochrome_slider(ui, &mut state.glow, 0.2..=2.0, s.slider_glow, sw, false);
            monochrome_slider(ui, &mut state.trail_decay, 0.0..=0.90, s.slider_trail, sw, false);
            monochrome_slider(ui, &mut state.hue_shift, -3.14..=3.14, s.slider_hue, sw, false);
        });
}

fn draw_settings_modal(
    ctx: &egui::Context,
    state: &mut AppState,
    ui_state: &mut UiState,
    audio_state: &SharedAudioState,
    gpu_name: &str,
    actions: &mut UiActions,
) {
    let s = tr(state.language);
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::from(egui::ViewportId::from_hash_of(
        "settings_backdrop",
    )))
    .order(Order::Middle)
    .fixed_pos(screen.min)
    .show(ctx, |ui| {
        let resp = ui.allocate_response(screen.size(), Sense::click());
        ui.painter()
            .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 175));
        if resp.clicked() {
            ui_state.settings_open = false;
        }
    });

    egui::Area::new(egui::Id::from(egui::ViewportId::from_hash_of(
        "settings_modal",
    )))
    .order(Order::Foreground)
    .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
    .show(ctx, |ui| {
        Frame::new()
            .fill(BG_MODAL)
            .stroke(Stroke::new(1.0, BORDER_CTRL))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(22))
            .show(ui, |ui| {
                ui.set_width(480.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(s.settings)
                            .font(semibold_font(18.0))
                            .color(PURE_WHITE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if pill_button(ui, "×", false, 28.0, 26.0).clicked() {
                            ui_state.settings_open = false;
                        }
                    });
                });

                ui.add_space(12.0);
                segmented_capsule(
                    ui,
                    &mut ui_state.settings_tab,
                    &[
                        (SettingsTab::Audio, s.tab_audio),
                        (SettingsTab::Performance, s.tab_performance),
                        (SettingsTab::Beamer, s.tab_display_keys),
                    ],
                    28.0,
                );
                ui.add_space(16.0);

                match ui_state.settings_tab {
                    SettingsTab::Audio => {
                        ui.checkbox(&mut state.dsp_params.agc_enabled, s.agc_label);
                        ui.add_space(8.0);
                        monochrome_slider(
                            ui,
                            &mut state.dsp_params.bass_boost,
                            0.5..=2.2,
                            s.bass_boost,
                            260.0,
                            false,
                        );
                        monochrome_slider(
                            ui,
                            &mut state.dsp_params.smoothing,
                            0.1..=0.9,
                            s.smoothing,
                            260.0,
                            false,
                        );
                        ui.add_space(10.0);
                        if pill_button(ui, s.refresh_devices, false, 180.0, 28.0).clicked() {
                            actions.refresh_devices = true;
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(audio_state.status.format(state.language))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    }
                    SettingsTab::Performance => {
                        ui.checkbox(&mut state.low_end_mode, s.low_end_label);
                        ui.add_space(12.0);

                        ui.label(
                            RichText::new(s.render_res_header)
                                .font(semibold_font(10.5))
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                        segmented_capsule(
                            ui,
                            &mut state.render_scale,
                            &[
                                (RenderScale::Low35, s.scale_35),
                                (RenderScale::Low50, s.scale_50),
                                (RenderScale::Balanced75, s.scale_75),
                                (RenderScale::Native100, s.scale_100),
                            ],
                            28.0,
                        );

                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(s.fps_header)
                                .font(semibold_font(10.5))
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                        segmented_capsule(
                            ui,
                            &mut state.fps_mode,
                            &[
                                (FpsMode::VSync, s.fps_vsync),
                                (FpsMode::Cap60, s.fps_60),
                                (FpsMode::Eco30, s.fps_30),
                            ],
                            28.0,
                        );

                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(s.auto_filter_header)
                                .font(semibold_font(10.5))
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                        segmented_capsule(
                            ui,
                            &mut state.auto_cycle_filter,
                            &[
                                (AutoCycleFilter::All, s.filter_all),
                                (AutoCycleFilter::SubtleOnly, s.filter_subtle),
                                (AutoCycleFilter::PartyOnly, s.filter_party),
                            ],
                            26.0,
                        );

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!("GPU: {gpu_name}  •  {:.0} FPS", state.fps_estimate))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    }
                    SettingsTab::Beamer => {
                        for (key, desc) in s.shortcuts {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{key:<24}"))
                                        .font(semibold_font(12.0))
                                        .color(TEXT_PRIMARY),
                                );
                                ui.label(RichText::new(desc).size(12.0).color(TEXT_SECONDARY));
                            });
                            ui.add_space(4.0);
                        }
                    }
                }

                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(s.done)
                                        .font(semibold_font(12.5))
                                        .color(BG_CANVAS),
                                )
                                .fill(BUTTON_LIGHT)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(vec2(96.0, 32.0)),
                            )
                            .clicked()
                        {
                            ui_state.settings_open = false;
                        }
                    });
                });
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_load_non_empty_proportional_data() {
        let defs = build_font_definitions();
        assert!(
            !defs.font_data.is_empty(),
            "FontDefinitions::font_data must not be empty"
        );
        let prop = defs
            .families
            .get(&FontFamily::Proportional)
            .expect("Proportional family must exist");
        assert!(
            !prop.is_empty(),
            "Proportional family must contain at least one font"
        );
    }
}
