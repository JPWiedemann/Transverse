//! The material dropdown of the form: a search box at the top of the list filters the materials of the field's
//! class, own and built-in together by name (fuzzy, `transverse_lines::materials::search_sorted`; built-in ones
//! are tagged); Enter picks the best match. Below
//! the materials: "Save as material…" (on "Custom") and "Manage materials…", which open the material dialog.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Key, PopupCloseBehavior, TextEdit, Ui};
use transverse_core::units::format_g;
use transverse_lines::materials::{
    CUSTOM, Material, MaterialClass, Properties, custom_matches, search_sorted,
};

use super::App;
use super::materials_dialog::MaterialsDialog;
use crate::theme;

/// Height of the open list [points]: about a dozen entries.
const LIST_HEIGHT: f32 = 320.0;

/// Values, frequency and source of a material, for its tooltip.
pub(super) fn material_tip(m: &Material) -> String {
    let values = match m.properties {
        Properties::Dielectric { er, tand } => format!("er {}, tan d {}", format_g(er), format_g(tand)),
        Properties::Conductor { sigma } => format!("{} MS/m", format_g(sigma / 1e6)),
    };
    let at = m.freq_hz.map(|f| format!(" at {} GHz", format_g(f / 1e9))).unwrap_or_default();
    let mine = if m.is_own() { "\nOwn material" } else { "" };
    if m.source.is_empty() {
        format!("{values}{at}{mine}")
    } else {
        format!("{values}{at}{mine}\n{}", m.source)
    }
}

/// The entry of a material in a list: its name, and a muted "built-in" tag after the library's (own materials
/// have none).
pub(super) fn material_entry(ui: &Ui, m: &Material) -> LayoutJob {
    let mut text = LayoutJob::default();
    let font = egui::TextStyle::Body.resolve(ui.style());
    text.append(&m.name, 0.0, TextFormat::simple(font.clone(), ui.visuals().text_color()));
    if !m.is_own() {
        let small = egui::FontId::new(font.size * 0.82, font.family);
        text.append("built-in", 8.0, TextFormat::simple(small, theme::of(ui).muted));
    }
    text
}

/// What the list asks for.
enum Choice {
    Pick(String),
    SaveAs,
    Manage,
}

impl App {
    /// The dropdown of a material field showing `id`; a pick is handed back in `pick`.
    pub(super) fn material_picker(
        &mut self,
        ui: &mut Ui,
        width: f32,
        key: &'static str,
        class: MaterialClass,
        id: &str,
        pick: &mut Option<(&'static str, String)>,
    ) {
        let was_open = self.material_search.as_ref().is_some_and(|(k, _)| *k == key);
        let own = self.form.own_materials.clone();
        let label = self.form.material_label(id);
        let search_state = &mut self.material_search;
        let response = egui::ComboBox::from_id_salt((key, "material"))
            .selected_text(label)
            .width(width)
            .height(LIST_HEIGHT)
            .truncate()
            // clicks into the search box must not close the list
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let (k, query) = search_state.get_or_insert_with(|| (key, String::new()));
                if *k != key {
                    (*k, *query) = (key, String::new());
                }
                let edit =
                    ui.add(TextEdit::singleline(query).hint_text("Search…").desired_width(f32::INFINITY));
                if !was_open {
                    edit.request_focus();
                }
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.separator();
                let mut options: Vec<Option<&Material>> = Vec::new();
                if custom_matches(query) {
                    options.push(None);
                }
                options.extend(search_sorted(&own, class, query).into_iter().map(Some));
                if options.is_empty() {
                    ui.weak("No match");
                }
                let mut chosen = None;
                for m in &options {
                    let option_id = m.map_or(CUSTOM, |m| m.id.as_str());
                    let text = match m {
                        Some(m) => material_entry(ui, m).into(),
                        None => egui::WidgetText::from("Custom"),
                    };
                    let r = ui.selectable_label(id == option_id, text);
                    let r = match m {
                        Some(m) => r.on_hover_text(material_tip(m)),
                        None => r.on_hover_text("The values as typed"),
                    };
                    if r.clicked() {
                        chosen = Some(Choice::Pick(option_id.to_string()));
                    }
                }
                if enter && let Some(first) = options.first() {
                    chosen = Some(Choice::Pick(first.map_or(CUSTOM, |m| m.id.as_str()).to_string()));
                }
                ui.separator();
                if id == CUSTOM
                    && ui
                        .selectable_label(false, "Save as material…")
                        .on_hover_text("A new own material with the values typed in the form")
                        .clicked()
                {
                    chosen = Some(Choice::SaveAs);
                }
                if ui.selectable_label(false, "Manage materials…").clicked() {
                    chosen = Some(Choice::Manage);
                }
                if chosen.is_some() {
                    ui.close();
                }
                chosen
            });
        if response.inner.is_none() && was_open {
            // the list was closed: the next opening starts with an empty search
            self.material_search = None;
        }
        let tip = self.form.lookup(id).map_or(String::new(), material_tip);
        response.response.on_hover_text(tip);
        match response.inner.flatten() {
            Some(Choice::Pick(c)) if c != id => *pick = Some((key, c)),
            Some(Choice::SaveAs) => {
                let properties = self.form.typed_properties(&*self.model, key);
                self.materials_dialog =
                    Some(MaterialsDialog::new_material(&own, class, properties, Some(key)));
            }
            Some(Choice::Manage) => self.materials_dialog = Some(MaterialsDialog::open(&own, Some(id))),
            _ => {}
        }
    }
}
