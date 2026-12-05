//! The material dialog: the list of own and built-in materials on the left, the editor on the right, import and
//! export at the bottom. Own materials are edited in a [`Draft`] that only reaches the form on Save; the window
//! hands its changes to the app as an [`Action`].

use eframe::egui::{self, Id, TextEdit, Ui};
use transverse_gui::material_draft::{Draft, DraftError, duplicate, next_id};
use transverse_lines::materials::{self, Material, MaterialClass, Properties, search_sorted};

use super::material_picker::{material_entry, material_tip};
use crate::theme;

mod confirm;
mod dielectric;
mod editor;
mod footer;
mod preview;

/// Width of the list column [points].
const LIST_WIDTH: f32 = 290.0;
/// Height of the list and editor columns [points]. Fixed: a separator between them would otherwise take the
/// available height, which in a modal grows with the dialog from frame to frame (it crept up out of view).
const BODY_HEIGHT: f32 = 500.0;
/// Width of the labels in the editor [points].
const LABEL_WIDTH: f32 = 120.0;

/// A change for the app to make.
pub(super) enum Action {
    /// Save an own material (new or changed); set the form field, if any, to it.
    Save(Material, Option<&'static str>),
    Delete(String),
    Import(Vec<Material>),
    Close,
}

/// What to do once unsaved changes are dropped.
#[derive(Clone)]
pub(super) enum Next {
    Select(String),
    /// Show the other tab (with nothing picked).
    Tab(MaterialClass),
    New(MaterialClass),
    Duplicate(String),
    Close,
}

pub(super) enum Confirm {
    Discard(Next),
    Delete(String),
}

pub(super) struct MaterialsDialog {
    /// The material shown: an own one (with `draft`) or a built-in one.
    selected: Option<String>,
    /// The own material being edited, or a new one.
    draft: Option<Draft>,
    query: String,
    /// The tab shown: dielectrics or metals; the list, "New" and the editor follow it.
    tab: MaterialClass,
    confirm: Option<Confirm>,
    error: Option<DraftError>,
    /// The result of the last save, import or export.
    message: Option<(String, bool)>,
    /// A form field to set to the material once it is saved ("Save as material…").
    assign_to: Option<&'static str>,
    /// The analysis frequency of the form [Hz], marked in the preview.
    f_hz: Option<f64>,
    paste: dielectric::Paste,
}

impl MaterialsDialog {
    fn empty() -> Self {
        Self {
            selected: None,
            draft: None,
            query: String::new(),
            tab: MaterialClass::Dielectric,
            confirm: None,
            error: None,
            message: None,
            assign_to: None,
            f_hz: None,
            paste: dielectric::Paste::default(),
        }
    }

    /// The dialog showing the material `id` (none for "Custom").
    pub(super) fn open(own: &[Material], id: Option<&str>) -> Self {
        let mut d = Self::empty();
        if let Some(id) = id {
            d.select(own, id);
        }
        d
    }

    /// The dialog with a new own material; `assign_to` is the form field that gets it once saved.
    pub(super) fn new_material(
        own: &[Material],
        class: MaterialClass,
        properties: Option<Properties>,
        assign_to: Option<&'static str>,
    ) -> Self {
        let mut d = Self::empty();
        d.draft = Some(Draft::new(next_id(own), class, properties));
        d.tab = class;
        d.assign_to = assign_to;
        d
    }

    /// Ask whether to delete the own material `id`.
    pub(super) fn ask_delete(&mut self, id: String) {
        self.confirm = Some(Confirm::Delete(id));
    }

    fn select(&mut self, own: &[Material], id: &str) {
        self.error = None;
        self.paste = dielectric::Paste::default();
        if let Some(m) = own.iter().find(|m| m.id == id) {
            self.selected = Some(id.to_string());
            self.draft = Some(Draft::of(m));
            self.tab = m.class();
        } else if let Some(m) = materials::find(id) {
            self.selected = Some(id.to_string());
            self.draft = None;
            self.tab = m.class();
        }
    }

    /// Whether the draft holds changes that are not saved.
    fn dirty(&self, own: &[Material]) -> bool {
        match &self.draft {
            Some(d) if d.is_new => true,
            Some(d) => own.iter().find(|m| m.id == d.id).is_none_or(|m| !d.describes(m)),
            None => false,
        }
    }

    /// Go on to `next`, after asking if there are unsaved changes.
    fn go(&mut self, own: &[Material], next: Next) -> Option<Action> {
        if self.dirty(own) {
            self.confirm = Some(Confirm::Discard(next));
            None
        } else {
            self.proceed(own, next)
        }
    }

    fn proceed(&mut self, own: &[Material], next: Next) -> Option<Action> {
        self.error = None;
        self.paste = dielectric::Paste::default();
        self.assign_to = None;
        match next {
            Next::Select(id) => self.select(own, &id),
            Next::Tab(class) => {
                self.tab = class;
                self.selected = None;
                self.draft = None;
            }
            Next::New(class) => {
                self.selected = None;
                self.draft = Some(Draft::new(next_id(own), class, None));
            }
            Next::Duplicate(id) => {
                let m = own.iter().find(|m| m.id == id).or_else(|| materials::find(&id))?;
                self.selected = None;
                self.draft = Some(duplicate(m, own));
            }
            Next::Close => return Some(Action::Close),
        }
        None
    }

    /// Draw the dialog; `uses` names the form fields that show a material, `f_hz` is the analysis frequency.
    /// Returns what the app has to do.
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        own: &[Material],
        uses: &dyn Fn(&str) -> Vec<String>,
        f_hz: Option<f64>,
    ) -> Option<Action> {
        self.f_hz = f_hz;
        let mut action = None;
        let modal = egui::Modal::new(Id::unique("materials_dialog")).show(ctx, |ui| {
            ui.set_width(900.0);
            ui.heading("Materials");
            ui.add_space(4.0);
            let mut tab = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 22.0;
                for (class, name) in
                    [(MaterialClass::Dielectric, "Dielectrics"), (MaterialClass::Conductor, "Metals")]
                {
                    if theme::tab(ui, self.tab == class, name).clicked() && self.tab != class {
                        tab = Some(class);
                    }
                }
            });
            if let Some(class) = tab {
                action = self.go(own, Next::Tab(class));
            }
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(LIST_WIDTH);
                    action = action.take().or(self.list_ui(ui, own));
                });
                ui.add_sized([12.0, BODY_HEIGHT], egui::Separator::default().vertical());
                ui.vertical(|ui| {
                    ui.set_min_height(BODY_HEIGHT);
                    // long tables and the preview scroll; the dialog keeps its size
                    egui::ScrollArea::vertical()
                        .id_salt("material_editor")
                        .max_height(BODY_HEIGHT)
                        .auto_shrink([false, true])
                        .show(ui, |ui| action = action.take().or(self.editor_ui(ui, own)));
                });
            });
            ui.separator();
            action = action.take().or(self.footer_ui(ui, own));
        });
        if modal.should_close() && self.confirm.is_none() {
            action = action.or(self.go(own, Next::Close));
        }
        if action.is_none() {
            action = self.confirm_ui(ctx, own, uses);
        }
        if let Some(Action::Save(m, _)) = &action {
            self.selected = Some(m.id.clone());
            if let Some(d) = &mut self.draft {
                d.is_new = false;
            }
            self.message = Some((format!("Saved '{}'.", m.name), false));
        }
        action
    }

    fn list_ui(&mut self, ui: &mut Ui, own: &[Material]) -> Option<Action> {
        let mut next = None;
        ui.add(TextEdit::singleline(&mut self.query).hint_text("Search…").desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let shown_id = self.draft.as_ref().map(|d| d.id.clone()).or(self.selected.clone());
        egui::ScrollArea::vertical().max_height(BODY_HEIGHT - 80.0).auto_shrink([false, false]).show(
            ui,
            |ui| {
                let found = search_sorted(own, self.tab, &self.query);
                if found.is_empty() {
                    ui.weak("No match");
                }
                for m in found {
                    let text = material_entry(ui, m);
                    let r = ui
                        .selectable_label(shown_id.as_deref() == Some(&m.id), text)
                        .on_hover_text(material_tip(m));
                    if r.clicked() && shown_id.as_deref() != Some(&m.id) {
                        next = Some(Next::Select(m.id.clone()));
                    }
                }
            },
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let new = match self.tab {
                MaterialClass::Dielectric => "New dielectric",
                MaterialClass::Conductor => "New metal",
            };
            if ui.button(new).clicked() {
                next = Some(Next::New(self.tab));
            }
            let target = shown_id.clone().filter(|_| self.draft.as_ref().is_none_or(|d| !d.is_new));
            if ui.add_enabled(target.is_some(), egui::Button::new("Duplicate")).clicked()
                && let Some(id) = target.clone()
            {
                next = Some(Next::Duplicate(id));
            }
            let deletable = target.filter(|id| own.iter().any(|m| m.id == *id));
            if ui.add_enabled(deletable.is_some(), egui::Button::new("Delete")).clicked()
                && let Some(id) = deletable
            {
                self.ask_delete(id);
            }
        });
        next.and_then(|n| self.go(own, n))
    }
}
