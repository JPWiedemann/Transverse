//! Application logic of the desktop GUI that does not depend on a toolkit.

pub mod form;
pub mod form_materials;
pub mod prefs;
pub mod settings;
pub mod targets;
pub mod worker;

/// The draft logic of the material dialog lives with the materials (the web app uses it too).
pub use transverse_lines::materials::draft as material_draft;
