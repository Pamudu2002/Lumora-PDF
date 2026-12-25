//! Document sessions, the `Command` trait, undo/redo and save logic for Lumora PDF.
//!
//! [`Documents`] is the registry of open [`DocSession`]s. Every change to a document runs as a
//! [`Command`], which records it for undo and redo (plan section 3.4).

mod comments;
mod documents;
mod editing;
mod files;
mod history;
mod recovery;
mod search;
mod session;

pub use comments::{Comment, CommentFormat};
pub use documents::Documents;
pub use files::{copy_into_place, free_path};
pub use history::{Command, EditStatus};
pub use recovery::{RecoverableDocument, RecoveryJournal};
pub use search::{
    MAX_SEARCH_HITS, SearchId, SearchProgress, SearchRequest, Searches, search_document,
};
pub use session::{DocSession, DocSummary, Revision};
