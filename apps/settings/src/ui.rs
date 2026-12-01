//! Look and feel: palette, cards, rows, switches and the little previews
//! that show what a choice does before it is picked.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Painter, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};

use crate::icons::{self, Icon};

/// Sakura blush: the single accent, the pastel the quick settings panel takes from the wallpaper.
pub const ACCENT: Color32 = Color32::from_rgb(0xe2, 0xc1, 0xcd);
/// The pale highlight used for marks and the active nav label.
pub const FOAM: Color32 = Color32::from_rgb(0xf0, 0xd8, 0xe0);
/// Dark ink for anything that sits on the accent (switch knobs, active buttons).
pub const INK: Color32 = Color32::from_rgb(0x1e, 0x15, 0x1a);
pub const DANGER: Color32 = Color32::from_rgb(0xe5, 0x4b, 0x4b);

/// The bold weight; egui has no synthetic bold, so the font is real.
pub fn semibold() -> egui::FontFamily {
    egui::FontFamily::Name("semibold".into())
}

pub fn heading(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// Colors that depend on the light or dark theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub window: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub track: Color32,
    /// Accent used for text and thin strokes (needs contrast on `window`).
    pub accent_ink: Color32,
}

impl Palette {
    pub fn of(ui: &Ui) -> Self {
        Self::for_mode(ui.visuals().dark_mode)
    }

    pub const fn for_mode(dark: bool) -> Self {
        if dark {
            // Rose obsidian, the same tonal palette as quick settings: #141118 ground, #1E1924
            // sidebar and cards, 8% white hairlines, blush accent.
            Self {
                window: Color32::from_rgb(0x14, 0x11, 0x18),
                sidebar: Color32::from_rgb(0x1e, 0x19, 0x24),
                card: Color32::from_rgb(0x1e, 0x19, 0x24),
                border: Color32::from_rgba_premultiplied(20, 20, 20, 20),
                text: Color32::from_rgb(0xf4, 0xf0, 0xf5),
                muted: Color32::from_rgb(0xa9, 0x9f, 0xab),
                track: Color32::from_rgb(0x3a, 0x32, 0x40),
                accent_ink: ACCENT,
            }
        } else {
            Self {
                window: Color32::from_rgb(0xf3, 0xf5, 0xf6),
                sidebar: Color32::from_rgb(0xe8, 0xec, 0xee),
                card: Color32::from_rgb(0xff, 0xff, 0xff),
                border: Color32::from_rgb(0xdb, 0xe1, 0xe4),
                text: Color32::from_rgb(0x13, 0x19, 0x1d),
                muted: Color32::from_rgb(0x58, 0x66, 0x6d),
                track: Color32::from_rgb(0xc3, 0xcc, 0xd0),
                accent_ink: Color32::from_rgb(0x0a, 0x6e, 0x73),
            }
        }
    }
}

fn load_fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions, FontFamily};
    use std::sync::Arc;
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-SemiBold.ttf"
        ))),
    );
    // Inter first; the bundled egui fonts stay behind it for symbols.
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".into());
    let mut bold = vec!["inter-semibold".to_owned()];
    bold.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
    fonts.families.insert(semibold(), bold);
    ctx.set_fonts(fonts);
}

fn style_for(style: &mut egui::Style, p: Palette) {
    style.spacing.item_spacing = vec2(10.0, 8.0);
    style.spacing.button_padding = vec2(14.0, 6.0);
    style.spacing.slider_width = 190.0;
    style.spacing.combo_width = 150.0;
    let v = &mut style.visuals;
    v.panel_fill = p.window;
    v.window_fill = p.card;
    v.extreme_bg_color = p.window;
    v.faint_bg_color = p.card;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, INK);
    v.hyperlink_color = p.accent_ink;
    let radius = CornerRadius::same(9);
    for (w, fill) in [
        (&mut v.widgets.inactive, p.border.gamma_multiply(0.55)),
        (&mut v.widgets.hovered, p.border),
        (&mut v.widgets.active, p.track),
    ] {
        w.corner_radius = radius;
        w.weak_bg_fill = fill;
        w.bg_fill = fill;
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.0, p.text);
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.open.corner_radius = radius;
    v.widgets.open.weak_bg_fill = p.border;
}

/// Applies the theme once; both light and dark follow Windows.
pub fn install_theme(ctx: &egui::Context) {
    load_fonts(ctx);
    // One look, the dark rose-obsidian palette, whatever Windows is set to.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| style_for(s, Palette::for_mode(true)));
    ctx.style_mut_of(egui::Theme::Light, |s| {
        style_for(s, Palette::for_mode(false))
    });
}

/// The Whirlpool mark: a tide-colored tile with a two-armed vortex in foam.
pub fn logo(painter: &Painter, rect: Rect) {
    let radius = rect.width() * 0.3;
    painter.rect_filled(rect, CornerRadius::same((rect.width() * 0.3) as u8), ACCENT);
    painter.rect_filled(
        Rect::from_min_max(rect.center(), rect.right_bottom()),
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 0,
            se: radius as u8,
        },
        Color32::from_rgba_unmultiplied(0, 40, 60, 60),
    );
    let c = rect.center();
    let max_r = rect.width() * 0.34;
    for arm in 0..2 {
        let phase = arm as f32 * std::f32::consts::PI;
        let points: Vec<egui::Pos2> = (0..=40)
            .map(|i| {
                let t = i as f32 / 40.0;
                let angle = phase + t * 4.6;
                let r = max_r * (0.14 + 0.86 * t);
                pos2(c.x + r * angle.cos(), c.y + r * angle.sin())
            })
            .collect();
        let width = (rect.width() * 0.075).max(1.5);
        painter.add(egui::Shape::line(points, Stroke::new(width, FOAM)));
    }
    painter.circle_filled(c, rect.width() * 0.045, Color32::WHITE);
}

/// A rounded group of rows with an optional small title above it.
pub fn card(ui: &mut Ui, title: Option<&str>, add: impl FnOnce(&mut Ui)) {
    let palette = Palette::of(ui);
    if let Some(title) = title {
        ui.add_space(6.0);
        ui.label(
            RichText::new(title.to_uppercase())
                .font(heading(11.0))
                .extra_letter_spacing(1.2)
                .color(palette.muted),
        );
    }
    Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(18, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
    ui.add_space(6.0);
}

/// A separator between two rows of a card.
pub fn divider(ui: &mut Ui) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, palette.border);
}

/// A label with an optional hint on the left and a control on the right.
pub fn row(
    ui: &mut Ui,
    label: &str,
    hint: Option<&str>,
    control_width: f32,
    control: impl FnOnce(&mut Ui),
) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.set_min_height(54.0);
        // The control never takes more than 55% of the row; on a narrow window
        // the text keeps the rest instead of being squeezed to nothing.
        let control_width = control_width.min(ui.available_width() * 0.55);
        let text_width = (ui.available_width() - control_width - 24.0).max(120.0);
        ui.allocate_ui_with_layout(vec2(text_width, 54.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(text_width);
            ui.add_space(9.0);
            ui.label(RichText::new(label).size(14.0).color(palette.text));
            if let Some(hint) = hint {
                ui.add_space(1.0);
                ui.label(RichText::new(hint).size(12.0).color(palette.muted));
                ui.add_space(8.0);
            } else {
                ui.add_space(10.0);
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

/// The pill switch every on/off setting uses.
/// A drop-down for options that do not fit in a row of buttons.
pub fn choose<T: Copy + PartialEq>(ui: &mut Ui, id: &str, current: &mut T, options: &[(T, &str)]) {
    // A short list is a segmented pill bar; a long one, or one that does not fit, is a drop-down.
    if options.len() <= 4 && segmented(ui, current, options) {
        return;
    }
    let label = options
        .iter()
        .find(|(value, _)| *value == *current)
        .map_or("", |(_, text)| *text);
    egui::ComboBox::from_id_salt(id)
        .selected_text(label)
        .width(168.0)
        .show_ui(ui, |ui| {
            for (value, text) in options {
                ui.selectable_value(current, *value, *text);
            }
        });
}

/// A segmented pill bar: a dark rounded track with the chosen option as an accent pill. Returns
/// `false` without drawing when the labels would not fit in the room left.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, current: &mut T, options: &[(T, &str)]) -> bool {
    let palette = Palette::of(ui);
    let font = FontId::proportional(12.5);
    let galleys: Vec<_> = options
        .iter()
        .map(|(_, text)| {
            ui.painter()
                .layout_no_wrap((*text).to_owned(), font.clone(), palette.text)
        })
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 24.0).collect();
    let total = widths.iter().sum::<f32>() + 8.0;
    if total > ui.available_width() {
        return false;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(total, 32.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(16), Color32::from_white_alpha(14));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(16),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    let mut x = rect.left() + 4.0;
    for (((value, text), _), width) in options.iter().zip(galleys).zip(widths) {
        let seg = Rect::from_min_size(pos2(x, rect.top() + 4.0), vec2(width, 24.0));
        let response = ui
            .interact(seg, ui.id().with(("segment", *text)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let selected = *value == *current;
        if selected {
            ui.painter()
                .rect_filled(seg, CornerRadius::same(12), ACCENT);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(seg, CornerRadius::same(12), Color32::from_white_alpha(16));
        }
        let ink = if selected { INK } else { palette.text };
        let galley = ui
            .painter()
            .layout_no_wrap((*text).to_owned(), font.clone(), ink);
        ui.painter().galley(
            pos2(seg.left() + 12.0, seg.center().y - galley.size().y / 2.0),
            galley,
            ink,
        );
        if response.clicked() {
            *current = *value;
        }
        x += width;
    }
    true
}

pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let palette = Palette::of(ui);
    let (rect, mut response) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.12);
    let track = palette.track.lerp_to_gamma(ACCENT, t);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), track);
    let knob_x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), t);
    ui.painter().circle_filled(
        pos2(knob_x, rect.center().y),
        9.0,
        Color32::WHITE.lerp_to_gamma(INK, t),
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(14),
            Stroke::new(1.5, ACCENT),
            StrokeKind::Outside,
        );
    }
    response
}

/// The slider every numeric setting uses. A rounded rail with an accent fill, a
/// white knob that grows under the pointer, a focus ring, arrow keys, and the
/// value in a chip on its left (rows lay their control out right to left).
pub fn slider<N: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    suffix: &str,
) -> Response {
    let palette = Palette::of(ui);
    let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
    let span = (hi - lo).max(f64::EPSILON);
    let rail_width = ui.spacing().slider_width;
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(rail_width, 28.0), Sense::click_and_drag());
    let reach = 11.0;
    let (x0, x1) = (rect.left() + reach, rect.right() - reach);
    let mut current = value.to_f64().clamp(lo, hi);
    let mut next = current;
    if response.is_pointer_button_down_on()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let t = f64::from(((pos.x - x0) / (x1 - x0)).clamp(0.0, 1.0));
        next = lo + t * span;
    }
    if response.has_focus() {
        let step = if N::INTEGRAL { 1.0 } else { span / 100.0 };
        let keys = ui.input(|input| {
            i32::from(
                input.key_pressed(egui::Key::ArrowRight) || input.key_pressed(egui::Key::ArrowUp),
            ) - i32::from(
                input.key_pressed(egui::Key::ArrowLeft) || input.key_pressed(egui::Key::ArrowDown),
            )
        });
        next += f64::from(keys) * step;
    }
    let next = if N::INTEGRAL { next.round() } else { next }.clamp(lo, hi);
    if (next - current).abs() > f64::EPSILON {
        *value = N::from_f64(next);
        current = next;
        response.mark_changed();
    }
    let lit = response.hovered() || response.dragged() || response.has_focus();
    let grow = ui.ctx().animate_bool_with_time(response.id, lit, 0.12);
    let t = ((current - lo) / span) as f32;
    let knob = pos2(egui::lerp(x0..=x1, t), rect.center().y);
    let rail = Rect::from_center_size(rect.center(), vec2(x1 - x0 + 2.0 * reach - 6.0, 6.0));
    let painter = ui.painter();
    painter.rect_filled(rail, CornerRadius::same(3), palette.track);
    let filled = Rect::from_min_max(rail.min, pos2(knob.x, rail.max.y));
    painter.rect_filled(filled, CornerRadius::same(3), ACCENT);
    let radius = 8.5 + 1.5 * grow;
    painter.circle_filled(
        knob + vec2(0.0, 2.0),
        radius + 3.0,
        Color32::from_black_alpha(26),
    );
    painter.circle_filled(
        knob + vec2(0.0, 1.0),
        radius + 1.2,
        Color32::from_black_alpha(36),
    );
    painter.circle_filled(knob, radius, Color32::WHITE);
    painter.circle_stroke(knob, radius - 1.0, Stroke::new(2.0, ACCENT));
    if response.has_focus() {
        painter.circle_stroke(
            knob,
            radius + 4.0,
            Stroke::new(2.0, ACCENT.gamma_multiply(0.55)),
        );
    }
    let text = if N::INTEGRAL {
        format!("{}{suffix}", current.round() as i64)
    } else {
        format!("{current:.1}{suffix}")
    };
    let (chip, _) = ui.allocate_exact_size(vec2(64.0, 24.0), Sense::hover());
    ui.painter().rect_filled(
        chip,
        CornerRadius::same(12),
        palette.border.gamma_multiply(0.55),
    );
    ui.painter().text(
        chip.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(12.5),
        palette.text,
    );
    response
}

/// A toggle row: the whole thing in one call.
pub fn toggle_row(ui: &mut Ui, label: &str, hint: Option<&str>, value: &mut bool) {
    row(ui, label, hint, 60.0, |ui| {
        switch(ui, value);
    });
}

/// A button, optionally in a stronger color.
pub fn push(ui: &mut Ui, label: &str, tone: Option<Color32>) -> Response {
    let mut text = RichText::new(label).size(13.0);
    let mut button = egui::Button::new(text.clone());
    if let Some(tone) = tone {
        text = text.color(if tone == ACCENT { INK } else { Color32::WHITE });
        button = egui::Button::new(text).fill(tone);
    }
    ui.add(button.min_size(vec2(0.0, 30.0)))
}

/// One option of a visual choice: a preview card with a label under it.
pub struct Choice<'a, T> {
    pub value: T,
    pub label: &'a str,
    pub detail: Option<String>,
    pub preview: fn(&Painter, Rect, &Backdrop, T),
}

/// What previews draw behind themselves.
pub struct Backdrop<'a> {
    pub wallpaper: Option<&'a TextureHandle>,
    pub icon_size: u32,
}

pub fn visual_choices<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    backdrop: &Backdrop,
    options: &[Choice<T>],
) -> bool {
    let palette = Palette::of(ui);
    let mut changed = false;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for option in options {
            let selected = *current == option.value;
            let (rect, response) = ui.allocate_exact_size(vec2(138.0, 104.0), Sense::click());
            let preview_rect = Rect::from_min_size(rect.min, vec2(138.0, 76.0));
            let painter = ui.painter();
            (option.preview)(painter, preview_rect, backdrop, option.value);
            let (stroke_color, width) = if selected {
                (ACCENT, 2.5)
            } else if response.hovered() {
                (palette.muted, 1.5)
            } else {
                (palette.border, 1.0)
            };
            painter.rect_stroke(
                preview_rect,
                CornerRadius::same(10),
                Stroke::new(width, stroke_color),
                StrokeKind::Inside,
            );
            let caption = match &option.detail {
                Some(detail) => format!("{}  ·  {detail}", option.label),
                None => option.label.to_owned(),
            };
            painter.text(
                pos2(rect.center().x, rect.bottom() - 11.0),
                Align2::CENTER_CENTER,
                caption,
                FontId::proportional(12.5),
                if selected {
                    palette.text
                } else {
                    palette.muted
                },
            );
            if response.clicked() && !selected {
                *current = option.value;
                changed = true;
            }
        }
    });
    ui.add_space(10.0);
    changed
}

fn desktop(painter: &Painter, rect: Rect, backdrop: &Backdrop) {
    let round = CornerRadius::same(10);
    match backdrop.wallpaper {
        Some(texture) => {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            // Cover the preview without stretching the picture.
            let size = texture.size_vec2();
            let target = rect.width() / rect.height();
            let source = size.x / size.y;
            let uv = if source > target {
                let keep = target / source;
                Rect::from_min_max(pos2((1.0 - keep) / 2.0, 0.0), pos2((1.0 + keep) / 2.0, 1.0))
            } else {
                let keep = source / target;
                Rect::from_min_max(pos2(0.0, (1.0 - keep) / 2.0), pos2(1.0, (1.0 + keep) / 2.0))
            }
            .intersect(uv);
            painter.rect_filled(rect, round, Color32::BLACK);
            let mut mesh = egui::Mesh::with_texture(texture.id());
            mesh.add_rect_with_uv(rect.shrink(0.5), uv, Color32::WHITE);
            painter.add(mesh);
        }
        None => {
            painter.rect_filled(rect, round, Color32::from_rgb(0x0b, 0x3c, 0x4d));
            painter.rect_filled(
                Rect::from_min_max(rect.center_top(), rect.right_bottom()).shrink(1.0),
                CornerRadius {
                    nw: 0,
                    ne: 10,
                    sw: 0,
                    se: 10,
                },
                Color32::from_rgb(0x1f, 0x8a, 0x8f),
            );
        }
    }
}

pub fn preview_dock(
    painter: &Painter,
    rect: Rect,
    backdrop: &Backdrop,
    position: whirlpool_config::DockPosition,
) {
    desktop(painter, rect, backdrop);
    dock_overlay(painter, rect, backdrop.icon_size, position);
}

/// The dock alone, drawn over whatever is behind it. Returns its rectangle.
fn dock_overlay(
    painter: &Painter,
    rect: Rect,
    icon_size: u32,
    position: whirlpool_config::DockPosition,
) -> Rect {
    use whirlpool_config::DockPosition;
    let glass = Color32::from_rgba_unmultiplied(255, 255, 255, 70);
    let icon = 5.0 + (icon_size as f32 - 32.0) / 64.0 * 6.0;
    let gap = 3.0;
    let n = 5.0;
    let span = n * icon + (n - 1.0) * gap + 8.0;
    let thick = icon + 8.0;
    let (dock, horizontal) = match position {
        DockPosition::Bottom => (
            Rect::from_center_size(
                pos2(rect.center().x, rect.bottom() - 6.0 - thick / 2.0),
                vec2(span, thick),
            ),
            true,
        ),
        DockPosition::Left => (
            Rect::from_center_size(
                pos2(rect.left() + 6.0 + thick / 2.0, rect.center().y),
                vec2(thick, span),
            ),
            false,
        ),
        DockPosition::Right => (
            Rect::from_center_size(
                pos2(rect.right() - 6.0 - thick / 2.0, rect.center().y),
                vec2(thick, span),
            ),
            false,
        ),
    };
    painter.rect_filled(dock, CornerRadius::same(7), glass);
    for index in 0..5 {
        let offset = 4.0 + index as f32 * (icon + gap);
        let min = if horizontal {
            pos2(dock.left() + offset, dock.center().y - icon / 2.0)
        } else {
            pos2(dock.center().x - icon / 2.0, dock.top() + offset)
        };
        let color = [
            Color32::from_rgb(0xff, 0x8a, 0x5c),
            Color32::from_rgb(0xf4, 0xd3, 0x5e),
            Color32::from_rgb(0x5a, 0xc8, 0xe8),
            Color32::from_rgb(0x3d, 0xd9, 0xb0),
            Color32::from_rgb(0x8f, 0xa8, 0xff),
        ][index];
        painter.rect_filled(
            Rect::from_min_size(min, Vec2::splat(icon)),
            CornerRadius::same(2),
            color,
        );
    }
    dock
}

pub fn preview_island(
    painter: &Painter,
    rect: Rect,
    backdrop: &Backdrop,
    style: whirlpool_config::IslandStyle,
) {
    use whirlpool_config::IslandStyle;
    desktop(painter, rect, backdrop);
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 12.0));
    painter.rect_filled(
        bar,
        CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        },
        Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    );
    let ink = Color32::from_rgb(0x0b, 0x0b, 0x0e);
    match style {
        IslandStyle::Notch => {
            let notch =
                Rect::from_min_size(pos2(rect.center().x - 24.0, rect.top()), vec2(48.0, 22.0));
            painter.rect_filled(
                notch,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: 11,
                    se: 11,
                },
                ink,
            );
            painter.circle_filled(
                pos2(notch.left() + 11.0, notch.center().y),
                3.0,
                Color32::from_rgb(0x1d, 0xd1, 0xa1),
            );
        }
        _ => {
            let bubble = Rect::from_min_size(
                pos2(rect.right() - 62.0, rect.top() + 2.0),
                vec2(50.0, 16.0),
            );
            painter.rect_filled(bubble, CornerRadius::same(8), ink);
            painter.circle_filled(
                pos2(bubble.left() + 9.0, bubble.center().y),
                3.0,
                Color32::from_rgb(0x1d, 0xd1, 0xa1),
            );
        }
    }
}

pub fn preview_speed(
    painter: &Painter,
    rect: Rect,
    _backdrop: &Backdrop,
    speed: whirlpool_config::GenieSpeed,
) {
    use whirlpool_config::GenieSpeed;
    let palette_fill = Color32::from_rgb(0x0a, 0x1d, 0x25);
    painter.rect_filled(rect, CornerRadius::same(10), palette_fill);
    // A bar that fills faster the faster the genie flies.
    let fraction = match speed {
        GenieSpeed::Normal => 0.5,
        GenieSpeed::Fast => 0.72,
        GenieSpeed::Faster => 0.94,
    };
    let track = Rect::from_center_size(rect.center(), vec2(rect.width() - 36.0, 8.0));
    painter.rect_filled(
        track,
        CornerRadius::same(4),
        Color32::from_rgb(0x2a, 0x4c, 0x56),
    );
    let mut filled = track;
    filled.set_right(track.left() + track.width() * fraction);
    painter.rect_filled(filled, CornerRadius::same(4), ACCENT);
}

/// The whole desktop in miniature, from the live configuration: wallpaper,
/// menu bar (edge, floating or docked, tint, opacity, size), island and dock.
/// A bottom bar stands above a bottom dock, as it does on screen.
pub fn preview_scene(
    painter: &Painter,
    rect: Rect,
    backdrop: &Backdrop,
    config: &whirlpool_config::Config,
    window: Color32,
) {
    use whirlpool_config::{BarPosition, BarStyle, DockPosition, IslandStyle};
    desktop(painter, rect, backdrop);
    let dock = dock_overlay(painter, rect, backdrop.icon_size, config.dock_position);
    if !config.menu_bar {
        return;
    }
    // One preview pixel is about four screen pixels.
    let k = rect.width() / 1280.0;
    let height = (config.menu_bar_size.height() * k * 2.2).round().max(10.0);
    let floating = config.menu_bar_style == BarStyle::Floating;
    let (inset, gap) = if floating {
        (
            (config.menu_bar_inset as f32 * k * 2.0).min(rect.width() * 0.2),
            (config.menu_bar_gap as f32 * k * 2.0).min(14.0),
        )
    } else {
        (0.0, 0.0)
    };
    let bottom = config.menu_bar_position == BarPosition::Bottom;
    let lift = if bottom && config.dock_position == DockPosition::Bottom && !config.auto_hide {
        rect.bottom() - dock.top() + 3.0
    } else {
        0.0
    };
    let y = if bottom {
        rect.bottom() - gap - height - lift
    } else {
        rect.top() + gap
    };
    let (mut left, mut right) = (rect.left() + inset, rect.right() - inset);
    if floating && config.menu_bar_width < 100 {
        let room = right - left;
        let narrow = room * config.menu_bar_width.clamp(40, 100) as f32 / 100.0;
        match config.menu_bar_align {
            whirlpool_config::BarAlign::Left => right = left + narrow,
            whirlpool_config::BarAlign::Right => left = right - narrow,
            whirlpool_config::BarAlign::Center => {
                left += (room - narrow) / 2.0;
                right = left + narrow;
            }
        }
    }
    let bar = Rect::from_min_max(pos2(left, y), pos2(right, y + height));
    let dark = window.r() < 0x80;
    let tint = if dark {
        config.menu_bar_tint.dark()
    } else {
        config.menu_bar_tint.light()
    };
    let alpha = (config.menu_bar_opacity.clamp(10, 100) as f32 * 2.55) as u8;
    let alpha = if config.menu_bar_auto_hide {
        alpha / 2
    } else {
        alpha
    };
    let radius = if floating {
        (config.menu_bar_radius as f32 * k * 2.0).min(height / 2.0) as u8
    } else {
        0
    };
    painter.rect_filled(
        bar,
        CornerRadius::same(radius),
        Color32::from_rgba_unmultiplied(tint[0], tint[1], tint[2], alpha),
    );
    if config.menu_bar_border {
        painter.rect_stroke(
            bar,
            CornerRadius::same(radius),
            Stroke::new(1.0, Color32::from_white_alpha(46)),
            StrokeKind::Inside,
        );
    }
    let ink = if dark {
        Color32::from_white_alpha(215)
    } else {
        Color32::from_black_alpha(190)
    };
    let mid = bar.center().y;
    let unit = (height * 0.28).max(2.5);
    // Left: app name and two items. Right: status glyphs and the clock.
    let mut x = bar.left() + unit * 2.0;
    for width in [unit * 4.0, unit * 3.0, unit * 3.0] {
        painter.rect_filled(
            Rect::from_min_size(pos2(x, mid - unit / 2.0), vec2(width, unit)),
            CornerRadius::same(2),
            ink.gamma_multiply(0.8),
        );
        x += width + unit * 1.4;
    }
    let mut x = bar.right() - unit * 2.0;
    for width in [unit * 5.0, unit * 2.0, unit * 2.0, unit * 2.4] {
        x -= width;
        painter.rect_filled(
            Rect::from_min_size(pos2(x, mid - unit / 2.0), vec2(width, unit)),
            CornerRadius::same(2),
            ink.gamma_multiply(0.8),
        );
        x -= unit * 1.3;
    }
    // The island, in the bar's middle.
    let pill = Rect::from_center_size(
        pos2(bar.center().x, mid),
        vec2(unit * 11.0, (height - 4.0).max(unit * 2.5)),
    );
    let ink_island = Color32::from_rgb(0x0b, 0x0b, 0x0e);
    match config.menu_bar_island_style {
        IslandStyle::Notch => painter.rect_filled(
            pill,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: 6,
                se: 6,
            },
            ink_island,
        ),
        _ => painter.rect_filled(pill, CornerRadius::same(7), ink_island),
    };
    painter.circle_filled(
        pos2(pill.left() + unit * 1.6, pill.center().y),
        unit * 0.55,
        Color32::from_rgb(0x1d, 0xd1, 0xa1),
    );
}

/// Miniature of the island at the real proportions of a preset: `open` is 0 for the collapsed island,
/// 1 for the opened usage panel. One logical pixel of the real bar is `k` pixels here.
fn draw_island_scene(
    painter: &Painter,
    rect: Rect,
    backdrop: &Backdrop,
    preset: whirlpool_config::IslandPreset,
    open: f32,
    k: f32,
    detailed: bool,
) {
    use whirlpool_config::IslandPreset;
    use whirlpool_core::island::Preset;
    let metrics = match preset {
        IslandPreset::Compact => Preset::Compact,
        IslandPreset::Classic => Preset::Classic,
        IslandPreset::Wide => Preset::Wide,
        IslandPreset::Expressive => Preset::Expressive,
    }
    .metrics();
    desktop(painter, rect, backdrop);
    let bar_height = 28.0 * k;
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(rect.width(), bar_height)),
        CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        },
        Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    );
    let ink = Color32::from_rgb(0x0b, 0x0b, 0x0e);
    let rows = 2;
    let (width, _) = metrics.opening(open, bar_height / k, rows);
    let width = width * k;
    // The collapsed island hangs from the bar like the notch; the panel opens below it on the same
    // ease as the width.
    let eased = open * open * (3.0 - 2.0 * open);
    let panel = (74.0 + metrics.row_height * rows as f32) * k;
    let height = bar_height + (panel - bar_height) * eased;
    let island = Rect::from_min_size(
        pos2(rect.center().x - width / 2.0, rect.top()),
        vec2(width, height),
    );
    let radius = ((metrics.corner_radius * k).round() as u8).max(4);
    painter.rect_filled(
        island,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: radius,
            se: radius,
        },
        ink,
    );
    let mint = Color32::from_rgb(0x1d, 0xd1, 0xa1);
    if open < 0.35 {
        painter.circle_filled(
            pos2(
                island.left() + 11.0 * k.max(0.5),
                island.top() + bar_height / 2.0,
            ),
            (3.0 * k.max(0.6)).max(2.0),
            mint,
        );
        return;
    }
    if !detailed {
        return;
    }
    let fade = ((open - 0.35) / 0.65).clamp(0.0, 1.0);
    let ink_text = Color32::from_white_alpha((230.0 * fade) as u8);
    let muted = Color32::from_white_alpha((130.0 * fade) as u8);
    for (index, (name, used)) in [("Claude", 0.42_f32), ("Codex", 0.67)]
        .into_iter()
        .enumerate()
    {
        let top = island.top() + (bar_height + 6.0 * k) + index as f32 * metrics.row_height * k;
        let left = island.left() + 18.0 * k;
        let right = island.right() - 18.0 * k;
        painter.text(
            pos2(left, top),
            Align2::LEFT_TOP,
            name,
            FontId::proportional((15.0 * k).clamp(8.0, 13.0)),
            ink_text,
        );
        painter.text(
            pos2(right, top),
            Align2::RIGHT_TOP,
            format!("{}%", (used * 100.0) as u32),
            FontId::proportional((15.0 * k).clamp(8.0, 13.0)),
            muted,
        );
        let track = Rect::from_min_size(
            pos2(left, top + 22.0 * k),
            vec2((right - left).max(1.0), (6.0 * k).max(3.0)),
        );
        painter.rect_filled(
            track,
            CornerRadius::same(3),
            Color32::from_white_alpha((36.0 * fade) as u8),
        );
        let mut filled = track;
        filled.set_right(track.left() + track.width() * used);
        painter.rect_filled(
            filled,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(0x1d, 0xd1, 0xa1, (255.0 * fade) as u8),
        );
    }
}

/// A picker card: the island of that preset, opened, at the same scale for all four so the
/// differences in width, height and corner are visible side by side.
pub fn preview_island_preset(
    painter: &Painter,
    rect: Rect,
    backdrop: &Backdrop,
    preset: whirlpool_config::IslandPreset,
) {
    draw_island_scene(
        painter,
        rect,
        backdrop,
        preset,
        1.0,
        rect.width() / 1280.0,
        false,
    );
}

/// The island as it will look with the chosen preset: it opens and closes on a slow loop, drawn from
/// the same numbers the menu bar uses. Repaints only while this page is on screen.
pub fn island_live_preview(
    ui: &mut Ui,
    preset: whirlpool_config::IslandPreset,
    backdrop: &Backdrop,
) {
    let palette = Palette::of(ui);
    let width = ui.available_width().min(640.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 200.0), Sense::hover());
    let time = ui.input(|input| input.time) as f32;
    // 1.2 s closed, 0.45 s opening, 2.6 s open, 0.45 s closing.
    let phase = time % 4.7;
    let open = if phase < 1.2 {
        0.0
    } else if phase < 1.65 {
        (phase - 1.2) / 0.45
    } else if phase < 4.25 {
        1.0
    } else {
        1.0 - (phase - 4.25) / 0.45
    };
    draw_island_scene(
        ui.painter(),
        rect,
        backdrop,
        preset,
        open,
        width / 1280.0 * 1.12,
        true,
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(16));
}

/// The first two parts of a version, for the sidebar badge: `4.5.0` shows as `v4.5`.
pub fn short_version(full: &str) -> String {
    let mut parts = full.split('.');
    format!(
        "v{}.{}",
        parts.next().unwrap_or("4"),
        parts.next().unwrap_or("5")
    )
}

/// A small pill with centered text: the version badge and the memory readout.
pub fn pill_badge(ui: &mut Ui, text: &str, fill: Color32, ink: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), heading(10.5), ink);
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 14.0, 18.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
    ui.painter().galley(
        pos2(rect.left() + 7.0, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
}

/// The top of the sidebar: logo, `Whirlpool`, the version pill in the wallpaper accent and the
/// live memory pill. `ram` is the window's working set, already formatted (`7.4 MB`).
pub fn brand_header(
    ui: &mut Ui,
    logo: Option<&TextureHandle>,
    ram: Option<&str>,
    version: &str,
    accent: Color32,
    compact: bool,
) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
        match logo {
            Some(texture) => {
                ui.painter().image(
                    texture.id(),
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => self::logo(ui.painter(), rect),
        }
        if !compact {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(
                    RichText::new("Whirlpool")
                        .font(heading(17.0))
                        .color(palette.text),
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    pill_badge(ui, &short_version(version), accent, INK);
                    if let Some(ram) = ram {
                        pill_badge(ui, ram, Color32::from_white_alpha(18), palette.muted);
                    }
                });
            });
        }
    });
}

/// One sidebar entry: 40 px tall, 12 px corners, a vector icon and a label that shrinks to fit
/// instead of spilling out of the pill.
pub fn nav_item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    compact: bool,
    accent: Color32,
) -> Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let round = CornerRadius::same(12);
    if selected {
        ui.painter()
            .rect_filled(rect, round, accent.gamma_multiply(0.20));
        ui.painter().rect_filled(
            Rect::from_center_size(pos2(rect.left() + 3.0, rect.center().y), vec2(3.0, 18.0)),
            CornerRadius::same(2),
            accent,
        );
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, round, Color32::from_white_alpha(14));
    }
    let ink = if selected { accent } else { palette.text };
    let icon_center = if compact {
        rect.center()
    } else {
        pos2(rect.left() + 24.0, rect.center().y)
    };
    icons::paint(
        ui.painter(),
        Rect::from_center_size(icon_center, vec2(20.0, 20.0)),
        icon,
        ink,
    );
    if !compact {
        let room = rect.width() - 42.0 - 6.0;
        let mut size = 13.5;
        let font = |size: f32| {
            if selected {
                heading(size)
            } else {
                FontId::proportional(size)
            }
        };
        let mut galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font(size), ink);
        if galley.size().x > room {
            size = (size * room / galley.size().x).max(10.5);
            galley = ui
                .painter()
                .layout_no_wrap(label.to_owned(), font(size), ink);
        }
        ui.painter().galley(
            pos2(rect.left() + 42.0, rect.center().y - galley.size().y / 2.0),
            galley,
            ink,
        );
    }
    response
}

/// A wallpaper in the gallery: 16:10, 14 px corners, its real thumbnail, a `LIVE` or `4K` badge,
/// the pastel it gives the shell as a dot, and an accent ring when it is the one in use.
#[allow(clippy::too_many_arguments)]
pub fn wallpaper_card(
    ui: &mut Ui,
    width: f32,
    texture: Option<&TextureHandle>,
    title: &str,
    badge: &str,
    live: bool,
    swatch: Color32,
    active: bool,
    accent: Color32,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, (width * 0.625).round()), Sense::click());
    let round = CornerRadius::same(14);
    match texture {
        Some(texture) => {
            ui.painter().add(
                egui::epaint::RectShape::filled(rect, round, Color32::WHITE).with_texture(
                    texture.id(),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                ),
            );
        }
        None => {
            ui.painter()
                .rect_filled(rect, round, Color32::from_white_alpha(12));
        }
    }
    // A scrim under the title so white text reads on any picture.
    let scrim = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 38.0), rect.max);
    ui.painter().rect_filled(
        scrim,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 14,
            se: 14,
        },
        Color32::from_black_alpha(130),
    );
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), heading(12.5), Color32::WHITE);
    let room = rect.width() - 52.0;
    let galley = if galley.size().x > room {
        ui.painter().layout_no_wrap(
            title.to_owned(),
            heading((12.5 * room / galley.size().x).max(10.0)),
            Color32::WHITE,
        )
    } else {
        galley
    };
    ui.painter().galley(
        pos2(rect.left() + 12.0, scrim.center().y - galley.size().y / 2.0),
        galley,
        Color32::WHITE,
    );
    let dot = pos2(rect.right() - 18.0, scrim.center().y);
    ui.painter()
        .circle_filled(dot, 7.5, Color32::from_white_alpha(230));
    ui.painter().circle_filled(dot, 6.0, swatch);
    // Badge, top left.
    let badge_ink = if live { INK } else { Color32::WHITE };
    let galley = ui
        .painter()
        .layout_no_wrap(badge.to_owned(), heading(10.0), badge_ink);
    let pill = Rect::from_min_size(
        rect.min + vec2(10.0, 10.0),
        galley.size() + vec2(if live { 22.0 } else { 14.0 }, 6.0),
    );
    let (fill, ink) = if live {
        (accent, INK)
    } else {
        (Color32::from_black_alpha(150), Color32::WHITE)
    };
    ui.painter().rect_filled(pill, CornerRadius::same(10), fill);
    if live {
        ui.painter()
            .circle_filled(pill.left_center() + vec2(8.0, 0.0), 2.4, DANGER);
    }
    let text_at = if live { 13.0 } else { 7.0 };
    ui.painter()
        .galley(pill.min + vec2(text_at, 3.0), galley, ink);
    if active || response.hovered() {
        ui.painter().rect_stroke(
            rect,
            round,
            Stroke::new(
                if active { 2.5 } else { 1.0 },
                if active {
                    accent
                } else {
                    Color32::from_white_alpha(90)
                },
            ),
            StrokeKind::Inside,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
