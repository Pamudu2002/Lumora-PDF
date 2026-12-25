//! Editing open documents: running changes, undo, redo and save.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use lumora_engine::{DocId, EngineError, EngineOp, PageIndex, PageOp, UnsavedChanges};

use crate::documents::Documents;
use crate::history::{Command, EditStatus, EngineCommand, History, Scope};

fn lock(history: &Mutex<History>) -> MutexGuard<'_, History> {
    history.lock().unwrap_or_else(|e| e.into_inner())
}

impl Documents {
    fn history(&self, id: DocId) -> Result<Arc<Mutex<History>>, EngineError> {
        self.with_session(id, |s| s.history())
    }

    /// Applies a change and records it for undo. Returns the annotations it is about; when there
    /// are none, nothing changed and there is nothing to undo.
    pub fn edit(&self, id: DocId, op: EngineOp) -> Result<(Vec<String>, EditStatus), EngineError> {
        // Held until the change is recorded, so edits, undo and save can't interleave.
        let history = self.history(id)?;
        let mut history = lock(&history);
        let mut command = EngineCommand::new(op);
        command.apply(self.engine(), id)?;
        let annotations = command.annotations.clone();
        if annotations.is_empty() {
            return Ok((annotations, self.status(id, &history)?));
        }
        history.push(Box::new(command));
        Ok((annotations, self.changed(id, &history, Scope::Content)?))
    }

    /// Changes the pages and records it for undo. Returns where the pages it was about are now.
    pub fn edit_pages(
        &self,
        id: DocId,
        op: PageOp,
    ) -> Result<(Vec<PageIndex>, EditStatus), EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        let mut command = EngineCommand::new(EngineOp::Pages(op));
        command.apply(self.engine(), id)?;
        let pages = command.pages.clone().unwrap_or_default();
        history.push(Box::new(command));
        Ok((pages, self.changed(id, &history, Scope::Pages)?))
    }

    /// Brings back unsaved changes kept by [`Documents::unsaved_changes`], as one undo step.
    pub fn recover(&self, id: DocId, changes: UnsavedChanges) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        if self.status(id, &history)?.dirty {
            return Err(EngineError::InvalidRequest(
                "the document has other unsaved changes".into(),
            ));
        }
        let applied = self.engine().recover(id, changes)?;
        history.push(Box::new(EngineCommand::made(applied)));
        self.changed(id, &history, Scope::Pages)
    }

    /// What a crash would lose, or `None` when everything is saved.
    pub fn unsaved_changes(&self, id: DocId) -> Result<Option<UnsavedChanges>, EngineError> {
        let history = self.history(id)?;
        let history = lock(&history);
        if !self.status(id, &history)?.dirty {
            return Ok(None);
        }
        self.engine().unsaved_changes(id)
    }

    /// Runs any other kind of [`Command`] and records it for undo.
    pub fn run(&self, id: DocId, command: Box<dyn Command>) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        let scope = history.run(command, self.engine(), id)?;
        self.changed(id, &history, scope)
    }

    /// Undoes the last change, if there is one.
    pub fn undo(&self, id: DocId) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        match history.undo(self.engine(), id)? {
            Some(scope) => self.changed(id, &history, scope),
            None => self.status(id, &history),
        }
    }

    /// Makes the last undone change again, if there is one.
    pub fn redo(&self, id: DocId) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        match history.redo(self.engine(), id)? {
            Some(scope) => self.changed(id, &history, scope),
            None => self.status(id, &history),
        }
    }

    /// Writes the changes to the document's file. Undo still works afterwards.
    pub fn save(&self, id: DocId) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        self.engine().save(id)?;
        history.mark_saved();
        tracing::info!(doc = id, "document saved");
        self.status(id, &history)
    }

    /// Writes the document with its changes to a new file, which it belongs to from then on.
    pub fn save_as(&self, id: DocId, path: &Path) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        self.engine().save_as(id, path)?;
        history.mark_saved();
        self.with_session_mut(id, |s| s.moved_to(path))?;
        tracing::info!(doc = id, "document saved as a new file");
        self.status(id, &history)
    }

    fn status(&self, id: DocId, history: &History) -> Result<EditStatus, EngineError> {
        self.with_session(id, |s| history.status(s.revision()))
    }

    fn changed(
        &self,
        id: DocId,
        history: &History,
        scope: Scope,
    ) -> Result<EditStatus, EngineError> {
        let page_sizes = match scope {
            Scope::Content => None,
            Scope::Pages => Some(self.engine().page_sizes(id)?),
        };
        self.with_session_mut(id, |s| {
            if let Some(sizes) = &page_sizes {
                s.set_pages(sizes.clone());
            }
            EditStatus {
                page_sizes,
                ..history.status(s.bump_revision())
            }
        })
    }
}
