//! The questions of the material dialog ("Delete …?", "Discard the changes …?"): a small modal on top of it, so
//! the dialog itself does not change.

use eframe::egui::{self, Id, RichText};
use transverse_lines::materials::Material;

use super::{Action, Confirm, MaterialsDialog};

/// Width of the question [points].
const WIDTH: f32 = 380.0;

impl MaterialsDialog {
    /// Ask the open question, if any; `uses` names the form fields that show a material.
    pub(super) fn confirm_ui(
        &mut self,
        ctx: &egui::Context,
        own: &[Material],
        uses: &dyn Fn(&str) -> Vec<String>,
    ) -> Option<Action> {
        let confirm = self.confirm.as_ref()?;
        let (title, text, yes) = match confirm {
            Confirm::Discard(_) => {
                let name = self.draft.as_ref().map_or(String::new(), |d| d.name.trim().to_string());
                let what = if name.is_empty() { "the new material".to_string() } else { format!("'{name}'") };
                ("Discard changes?", format!("The changes to {what} are not saved."), "Discard")
            }
            Confirm::Delete(id) => {
                let name = own.iter().find(|m| m.id == *id).map_or(String::new(), |m| m.name.clone());
                let used = uses(id);
                let text = if used.is_empty() {
                    "This cannot be undone.".to_string()
                } else {
                    format!(
                        "It is used by {}. Those fields switch to Custom and keep their values.",
                        used.join(", ")
                    )
                };
                ("Delete material?", format!("Delete '{name}'? {text}"), "Delete")
            }
        };
        let (mut yes_clicked, mut no_clicked) = (false, false);
        let modal = egui::Modal::new(Id::unique("materials_confirm")).show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.label(RichText::new(title).strong().size(15.0));
            ui.add_space(6.0);
            ui.add(egui::Label::new(text).wrap());
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // the safe answer on the right, where the dialog's Close is
                no_clicked = ui.button("Cancel").clicked();
                yes_clicked = ui.button(yes).clicked();
            });
        });
        if no_clicked || (modal.should_close() && !yes_clicked) {
            self.confirm = None;
            return None;
        }
        if !yes_clicked {
            return None;
        }
        match self.confirm.take()? {
            Confirm::Discard(next) => {
                self.draft = None;
                self.proceed(own, next)
            }
            Confirm::Delete(id) => {
                self.draft = None;
                self.selected = None;
                self.message = Some(("Deleted.".into(), false));
                Some(Action::Delete(id))
            }
        }
    }
}
