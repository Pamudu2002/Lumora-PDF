//! Document sessions, the `Command` trait, undo/redo and save logic for Lumora PDF.
//!
//! [`Documents`] is the registry of open [`DocSession`]s. Every change to a document runs as a
//! [`Command`], which records it for undo and redo (plan section 3.4).

mod documents;
mod editing;
mod history;
mod search;
mod session;

pub use documents::Documents;
pub use history::{Command, EditStatus};
pub use search::{
    MAX_SEARCH_HITS, SearchId, SearchProgress, SearchRequest, Searches, search_document,
};
pub use session::{DocSession, DocSummary, Revision};
