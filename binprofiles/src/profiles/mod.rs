//! Boot initialization and active profiles (`performance`, `balanced`, `eco`), sharing the step order in [`common`].

mod balanced;
mod common;
mod eco;
mod initialize;
mod performance;

pub use balanced::balanced_profile;
pub use eco::eco_mode;
pub use initialize::initialize;
pub use performance::performance_profile;
