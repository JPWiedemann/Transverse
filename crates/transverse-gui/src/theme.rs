//! The look of the app: colours (those of the web version, `web/src/app.css`), fonts, text sizes, spacing
//! and the few widgets that egui does not have as they are wanted.

use std::sync::Arc;

use eframe::egui::{
    self, Button, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    Response, RichText, Stroke, TextStyle, Theme, Ui, vec2,
};

/// The colours of one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Behind the content of the tabs.
    pub bg: Color32,
    /// Side panel, bars and cards.
    pub panel: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// Text on the accent colour.
    pub accent_text: Color32,
    pub danger: Color32,
    pub warn: Color32,
    /// Entry boxes and plot areas.
    pub field: Color32,
    /// Plot curves, in the order conductor, dielectric, third.
    pub series: [Color32; 3],
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const LIGHT: Palette = Palette {
    bg: rgb(0xf6f7f9),
    panel: rgb(0xffffff),
    border: rgb(0xd5d9e0),
    text: rgb(0x1c2330),
    muted: rgb(0x5d6676),
    accent: rgb(0x1f6feb),
    accent_text: rgb(0xffffff),
    danger: rgb(0xc62828),
    warn: rgb(0x9a5b00),
    field: rgb(0xffffff),
    series: [rgb(0x1f77b4), rgb(0xff7f0e), rgb(0x2ca02c)],
};

pub const DARK: Palette = Palette {
    bg: rgb(0x14181f),
    panel: rgb(0x1b212b),
    border: rgb(0x2f3846),
    text: rgb(0xe3e8f0),
    muted: rgb(0x9aa5b8),
    accent: rgb(0x5b9bff),
    accent_text: rgb(0x0b1220),
    danger: rgb(0xff7b72),
    warn: rgb(0xf0b350),
    field: rgb(0x141a23),
    series: [rgb(0x5aa9e6), rgb(0xff9a3c), rgb(0x5fd068)],
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

/// The palette of the theme that `ui` is drawn in.
pub fn of(ui: &Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

const SEMIBOLD: &str = "semibold";

/// The heavier weight, for headings and values.
pub fn semibold() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

/// A heading of a group, table or card.
pub fn heading(text: impl Into<String>) -> RichText {
    RichText::new(text).family(semibold()).size(14.5)
}

/// Inter for the interface, with egui's own fonts behind it for the glyphs it lacks.
fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let mut insert = |name: &str, bytes: &'static [u8]| {
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };
    insert("inter", include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    insert("inter-semibold", include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    let fallbacks = f.families[&FontFamily::Proportional].clone();
    f.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".into());
    let heavy = std::iter::once("inter-semibold".to_string()).chain(fallbacks).collect();
    f.families.insert(semibold(), heavy);
    f
}

fn style(theme: Theme, style: &mut egui::Style) {
    let p = palette(theme == Theme::Dark);
    style.text_styles = [
        (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(18.0, semibold())),
        (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
    ]
    .into();

    let s = &mut style.spacing;
    s.item_spacing = vec2(8.0, 6.0);
    s.button_padding = vec2(10.0, 3.0);
    s.interact_size.y = 26.0;
    s.window_margin = Margin::same(14);
    s.menu_margin = Margin::same(6);
    s.icon_width = 16.0;
    s.icon_width_inner = 10.0;

    let v = &mut style.visuals;
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.faint_bg_color = p.border.gamma_multiply(0.28);
    v.code_bg_color = p.bg;
    v.hyperlink_color = p.accent;
    v.error_fg_color = p.danger;
    v.warn_fg_color = p.warn;
    v.weak_text_color = Some(p.muted);
    v.selection.bg_fill = p.accent.gamma_multiply(0.28);
    v.selection.stroke = Stroke::new(1.0, p.accent);

    let radius = CornerRadius::same(6);
    let hover = p.panel.lerp_to_gamma(p.accent, 0.12);
    let button = p.panel.lerp_to_gamma(p.border, 0.35);
    let w = &mut v.widgets;
    for (state, fill, stroke, text) in [
        (&mut w.noninteractive, p.panel, p.border, p.text),
        (&mut w.inactive, button, p.border, p.text),
        (&mut w.hovered, hover, p.accent, p.text),
        (&mut w.active, hover, p.accent, p.text),
        (&mut w.open, button, p.accent, p.text),
    ] {
        state.weak_bg_fill = fill;
        state.bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, stroke);
        state.fg_stroke = Stroke::new(1.0, text);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
}

/// Install fonts and both themes. The fonts take effect with the next frame.
pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |s| style(theme, s));
    }
}

/// A raised surface: a group of the form, a card or a table.
pub fn card(ui: &Ui) -> Frame {
    let p = of(ui);
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 10))
}

/// The button of the main action.
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool, size: egui::Vec2) -> Response {
    let p = of(ui);
    let button = Button::new(RichText::new(text).family(semibold()).color(p.accent_text))
        .fill(p.accent)
        .stroke(Stroke::new(1.0, p.accent))
        .min_size(size);
    ui.add_enabled(enabled, button)
}

/// A tab: plain text, the selected one in the heavier weight with an accent line below.
pub fn tab(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let p = of(ui);
    let label = if selected {
        RichText::new(text).family(semibold()).color(p.text)
    } else {
        RichText::new(text).color(p.muted)
    };
    let response = ui.add(Button::new(label).frame(false).min_size(vec2(0.0, 30.0)));
    if selected || response.hovered() {
        let color = if selected { p.accent } else { p.border };
        let y = response.rect.bottom() + 1.0;
        ui.painter().hline(response.rect.x_range(), y, Stroke::new(2.0, color));
    }
    response
}

/// Width of the curves in the plots, and of the one that sums others up.
pub const CURVE_WIDTH: f32 = 2.0;
pub const SUM_WIDTH: f32 = 2.6;

/// The grid colour of the plots: much lighter than the text it would be derived from.
pub fn plot_grid(ui: &Ui) -> Color32 {
    of(ui).muted.gamma_multiply(0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    /// WCAG contrast ratio.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn texts_are_readable_on_every_surface() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            for surface in [p.bg, p.panel, p.field] {
                for (what, color) in
                    [("text", p.text), ("muted", p.muted), ("danger", p.danger), ("warn", p.warn)]
                {
                    let c = contrast(color, surface);
                    assert!(c >= 4.5, "{name}: {what} on {surface:?}: {c:.2}");
                }
            }
            assert!(contrast(p.accent_text, p.accent) >= 4.5, "{name}: the main button");
        }
    }

    #[test]
    fn fonts_cover_the_symbols_of_the_results_in_both_weights() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let _ = ctx.run_ui(Default::default(), |ui| {
            for family in [FontFamily::Proportional, semibold()] {
                let id = FontId::new(14.0, family);
                for c in ['Ω', 'µ', 'ε', '°', '²', 'x'] {
                    assert!(ui.ctx().fonts_mut(|f| f.has_glyph(&id, c)), "{c} in {id:?}");
                }
            }
        });
    }
}
