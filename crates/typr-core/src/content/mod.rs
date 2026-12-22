//! Card content syntax: sides, hidden text (cloze), templates, references, and embeds.

pub mod destination;
pub mod embed;
pub mod hidden;
pub mod reference;
pub mod sides;
pub mod template;

pub(crate) mod name;
pub(crate) mod scan;
pub use scan::code_ranges;
