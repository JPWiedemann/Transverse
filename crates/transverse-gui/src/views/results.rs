//! Results tab: the result sheet as cards and tables, with the text report folded below.

use eframe::egui::{self, Align, CornerRadius, Layout, RichText, Ui, vec2};
use transverse_core::units::UnitSystem;
use transverse_lines::model::Analysis;
use transverse_lines::results::{ResultRow, ResultSheet, ResultTable};

use crate::theme;

const MIN_CARD_WIDTH: f32 = 160.0;
/// Width of the tables where there is room.
const TABLE_WIDTH: f32 = 720.0;
/// Inner margins and outline of a card, left and right.
const CARD_FRAME: f32 = 26.0;
const LABEL_WIDTH: f32 = 230.0;
const UNIT_WIDTH: f32 = 56.0;
/// Narrowest and widest value column.
const VALUE_WIDTH: (f32, f32) = (96.0, 150.0);
/// A table with a single column is a list of texts and values.
const TEXT_WIDTH: f32 = 420.0;
const INDENT: f32 = 16.0;

fn headline(ui: &mut Ui, card: &ResultRow, units: UnitSystem, width: f32) {
    let (unit, cells) = card.shown(units);
    let muted = theme::of(ui).muted;
    theme::card(ui).show(ui, |ui| {
        ui.set_width(width - CARD_FRAME);
        ui.set_min_height(52.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(RichText::new(&card.label).small().color(muted)).wrap());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let value = cells.first().map_or("", String::as_str);
                ui.label(RichText::new(value).family(theme::semibold()).size(20.0));
                ui.label(RichText::new(unit).color(muted));
            });
        });
    });
}

/// The cards in one row if they fit, else in two even rows or as many as it takes; they fill the width.
fn headlines(ui: &mut Ui, sheet: &ResultSheet, units: UnitSystem) {
    let gap = ui.spacing().item_spacing.x;
    let available = ui.available_width().max(MIN_CARD_WIDTH);
    let fit = ((available + gap) / (MIN_CARD_WIDTH + gap)).floor().max(1.0) as usize;
    let count = sheet.cards.len();
    let columns = if fit >= count { count } else { fit.min(count.div_ceil(2)) }.max(1);
    let width = (available - (columns as f32 - 1.0) * gap) / columns as f32;
    for row in sheet.cards.chunks(columns) {
        ui.horizontal(|ui| {
            for card in row {
                headline(ui, card, units, width);
            }
        });
    }
}

fn cell(ui: &mut Ui, width: f32, right: bool, content: impl FnOnce(&mut Ui)) {
    let layout =
        if right { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
    ui.allocate_ui_with_layout(vec2(width, 20.0), layout, |ui| {
        ui.set_width(width);
        content(ui);
    });
}

fn table(ui: &mut Ui, t: &ResultTable, units: UnitSystem) {
    let muted = theme::of(ui).muted;
    theme::card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width().min(TABLE_WIDTH));
        ui.label(theme::heading(&t.title));
        ui.add_space(2.0);
        let columns = t.rows.first().map_or(1, |r| r.cells.len()).max(1);
        let gap = ui.spacing().item_spacing.x;
        let free = ui.available_width() - LABEL_WIDTH - UNIT_WIDTH - (columns as f32 + 1.0) * gap;
        let (value_width, right) = if columns == 1 && t.columns.is_empty() && is_text(t) {
            (free.clamp(VALUE_WIDTH.0, TEXT_WIDTH), false)
        } else {
            ((free / columns as f32).clamp(VALUE_WIDTH.0, VALUE_WIDTH.1), true)
        };
        if !t.columns.is_empty() {
            ui.horizontal(|ui| {
                cell(ui, LABEL_WIDTH, false, |_| {});
                for name in &t.columns {
                    cell(ui, value_width, true, |ui| {
                        ui.add(egui::Label::new(RichText::new(name).small().color(muted)).truncate());
                    });
                }
            });
        }
        for (k, r) in t.rows.iter().enumerate() {
            let (unit, cells) = r.shown(units);
            // painted first, so that it lies behind the row
            let stripe = ui.painter().add(egui::Shape::Noop);
            let row = ui.horizontal(|ui| {
                cell(ui, LABEL_WIDTH, false, |ui| {
                    ui.add_space(INDENT * f32::from(r.indent));
                    ui.add(egui::Label::new(&r.label).wrap());
                });
                for value in cells {
                    cell(ui, value_width, right, |ui| {
                        ui.add(egui::Label::new(value).wrap().selectable(true));
                    });
                }
                cell(ui, UNIT_WIDTH, false, |ui| {
                    ui.label(RichText::new(unit).color(muted));
                });
            });
            if k % 2 == 0 {
                let color = ui.visuals().faint_bg_color;
                let rect = row.response.rect.expand2(vec2(4.0, 1.0));
                ui.painter().set(stripe, egui::Shape::rect_filled(rect, CornerRadius::same(4), color));
            }
        }
        for note in &t.notes {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(note).small().color(muted)).wrap());
        }
    });
}

/// Whether the values of a single column are texts rather than numbers.
fn is_text(t: &ResultTable) -> bool {
    t.rows.iter().any(|r| r.cells.iter().any(|c| c.chars().any(char::is_alphabetic)))
}

pub fn show(ui: &mut Ui, a: &Analysis, units: UnitSystem) {
    let sheet = &a.sheet;
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        let colors = theme::of(ui);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.heading(&sheet.title);
        for line in &sheet.description {
            ui.label(RichText::new(line).color(colors.muted));
        }
        ui.add_space(4.0);
        headlines(ui, sheet, units);
        for warning in &sheet.warnings {
            theme::card(ui).stroke(egui::Stroke::new(1.0, colors.warn)).show(ui, |ui| {
                ui.colored_label(colors.warn, warning);
            });
        }
        for t in &sheet.tables {
            ui.add_space(4.0);
            table(ui, t, units);
        }
        ui.add_space(6.0);
        egui::CollapsingHeader::new("Text report").id_salt("text_report").show(ui, |ui| {
            if ui.button("Copy report").clicked() {
                ui.ctx().copy_text(a.report.clone());
            }
            theme::card(ui).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&a.report).monospace()).extend().selectable(true));
            });
        });
        ui.add_space(8.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Rect, Shape};
    use transverse_core::Ctl;
    use transverse_lines::model::{LineModel, ParamValue};
    use transverse_lines::planar::PlanarLine;

    fn texts(shape: &Shape, out: &mut Vec<String>) {
        match shape {
            Shape::Text(t) => out.push(t.galley.text().to_string()),
            Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }

    fn drawn(a: &Analysis, units: UnitSystem, width: f32) -> Vec<String> {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut out = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                // tall enough that no row is clipped away
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 4000.0))),
                ..Default::default()
            };
            let frame = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| show(ui, a, units));
            });
            out.clear();
            frame.shapes.iter().for_each(|s| texts(&s.shape, &mut out));
        }
        out
    }

    #[test]
    fn cards_and_tables_of_a_pair_are_drawn_in_both_unit_systems() {
        let mut set = PlanarLine.defaults();
        set.set("signals", ParamValue::Num(1.0));
        set.set("w", ParamValue::Num(0.2));
        let a = PlanarLine.analyze(&set, &Ctl::new()).unwrap();
        for (units, loss) in [(UnitSystem::Metric, "dB/mm"), (UnitSystem::Imperial, "dB/in")] {
            for width in [520.0, 1100.0] {
                let shown = drawn(&a, units, width);
                for want in
                    ["Zdiff", "Zcomm", "Line", "Ground split", "Odd (differential)", loss, "Text report"]
                {
                    assert!(shown.iter().any(|t| t == want), "{want} at {width}: {shown:?}");
                }
            }
        }
    }
}
