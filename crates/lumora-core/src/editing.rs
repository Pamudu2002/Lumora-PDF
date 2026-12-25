//! Editing open documents: running changes, undo, redo and save.

use std::sync::{Arc, Mutex, MutexGuard};

use lumora_engine::{DocId, EngineError, EngineOp};

use crate::documents::Documents;
use crate::history::{Command, EditStatus, EngineCommand, History};

fn lock(history: &Mutex<History>) -> MutexGuard<'_, History> {
    history.lock().unwrap_or_else(|e| e.into_inner())
}

impl Documents {
    fn history(&self, id: DocId) -> Result<Arc<Mutex<History>>, EngineError> {
        self.with_session(id, |s| s.history())
    }

    /// Applies a change and records it for undo. Returns the annotation it is about.
    pub fn edit(&self, id: DocId, op: EngineOp) -> Result<(String, EditStatus), EngineError> {
        // Held until the change is recorded, so edits, undo and save can't interleave.
        let history = self.history(id)?;
        let mut history = lock(&history);
        let mut command = EngineCommand::new(op);
        command.apply(self.engine(), id)?;
        let annotation = command.annotation.clone().unwrap_or_default();
        history.push(Box::new(command));
        Ok((annotation, self.changed(id, &history)?))
    }

    /// Runs any other kind of [`Command`] and records it for undo.
    pub fn run(&self, id: DocId, command: Box<dyn Command>) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        history.run(command, self.engine(), id)?;
        self.changed(id, &history)
    }

    /// Undoes the last change, if there is one.
    pub fn undo(&self, id: DocId) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        if history.undo(self.engine(), id)? {
            self.changed(id, &history)
        } else {
            self.status(id, &history)
        }
    }

    /// Makes the last undone change again, if there is one.
    pub fn redo(&self, id: DocId) -> Result<EditStatus, EngineError> {
        let history = self.history(id)?;
        let mut history = lock(&history);
        if history.redo(self.engine(), id)? {
            self.changed(id, &history)
        } else {
            self.status(id, &history)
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

    fn status(&self, id: DocId, history: &History) -> Result<EditStatus, EngineError> {
        self.with_session(id, |s| history.status(s.revision()))
    }

    fn changed(&self, id: DocId, history: &History) -> Result<EditStatus, EngineError> {
        self.with_session_mut(id, |s| history.status(s.bump_revision()))
    }
}
