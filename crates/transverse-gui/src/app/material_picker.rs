//! The material dropdown of the form: a search box at the top of the list filters the materials of the field's
//! class (fuzzy, `transverse_lines::materials::search`); Enter picks the best match.

use eframe::egui::{self, Key, PopupCloseBehavior, TextEdit, Ui};
use transverse_core::units::format_g;
use transverse_gui::form_materials::material_label;
use transverse_lines::materials::{
    self, CUSTOM, Material, MaterialClass, Properties, custom_matches, search,
};

use super::App;

/// Height of the open list [points]: about a dozen entries.
const LIST_HEIGHT: f32 = 320.0;

/// Values, frequency and source of a library material, for its tooltip.
fn material_tip(m: &Material) -> String {
    let values = match m.properties {
        Properties::Dielectric { er, tand } => format!("er {}, tan d {}", format_g(er), format_g(tand)),
        Properties::Conductor { sigma } => format!("{} MS/m", format_g(sigma / 1e6)),
    };
    let at = m.freq_hz.map(|f| format!(" at {} GHz", format_g(f / 1e9))).unwrap_or_default();
    format!("{values}{at}\n{}", m.source)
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
        let search_state = &mut self.material_search;
        let response = egui::ComboBox::from_id_salt((key, "material"))
            .selected_text(material_label(id))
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
                let mut options: Vec<Option<&'static Material>> = Vec::new();
                if custom_matches(query) {
                    options.push(None);
                }
                options.extend(search(class, query).into_iter().map(Some));
                if options.is_empty() {
                    ui.weak("No match");
                }
                let mut chosen = None;
                for m in &options {
                    let option_id = m.map_or(CUSTOM, |m| m.id);
                    let r = ui.selectable_label(id == option_id, m.map_or("Custom", |m| m.name));
                    let r = match m {
                        Some(m) => r.on_hover_text(material_tip(m)),
                        None => r.on_hover_text("The values as typed"),
                    };
                    if r.clicked() {
                        chosen = Some(option_id);
                    }
                }
                if enter {
                    chosen = options.first().map(|m| m.map_or(CUSTOM, |m| m.id));
                }
                if let Some(c) = chosen {
                    if c != id {
                        *pick = Some((key, c.to_string()));
                    }
                    ui.close();
                }
            });
        if response.inner.is_none() && was_open {
            // the list was closed: the next opening starts with an empty search
            self.material_search = None;
        }
        response.response.on_hover_text(materials::find(id).map_or(String::new(), material_tip));
    }
}
