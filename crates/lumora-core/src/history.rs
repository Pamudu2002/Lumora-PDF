//! Undo and redo: the [`Command`] trait and the [`History`] of one document.

use lumora_engine::{Applied, DocId, EngineError, EngineOp, ObjectPatch, PdfEngine};
use serde::Serialize;

/// Steps kept for undo; older ones are forgotten.
const MAX_STEPS: usize = 1_000;

/// A change to a document that can be undone. Every document change goes through one (plan
/// section 3.4).
pub trait Command: Send {
    /// Makes the change, for the first time or again after an undo.
    fn apply(&mut self, engine: &dyn PdfEngine, doc: DocId) -> Result<(), EngineError>;

    /// Reverses the change.
    fn undo(&mut self, engine: &dyn PdfEngine, doc: DocId) -> Result<(), EngineError>;
}

/// Runs one [`EngineOp`].
pub(crate) struct EngineCommand {
    op: Option<EngineOp>,
    /// Puts the document in the other state: undoes when applied, redoes when undone.
    patch: Option<ObjectPatch>,
    /// The annotations the change was about, once applied.
    pub(crate) annotations: Vec<String>,
}

impl EngineCommand {
    pub(crate) fn new(op: EngineOp) -> Self {
        Self {
            op: Some(op),
            patch: None,
            annotations: Vec::new(),
        }
    }

    /// A change that has already been made.
    pub(crate) fn made(applied: Applied) -> Self {
        Self {
            op: None,
            patch: Some(applied.undo),
            annotations: applied.annotations,
        }
    }

    fn restore(&mut self, engine: &dyn PdfEngine, doc: DocId) -> Result<(), EngineError> {
        let patch = self
            .patch
            .clone()
            .ok_or_else(|| EngineError::Internal("the change was never made".into()))?;
        self.patch = Some(engine.restore(doc, patch)?);
        Ok(())
    }
}

impl Command for EngineCommand {
    fn apply(&mut self, engine: &dyn PdfEngine, doc: DocId) -> Result<(), EngineError> {
        // Redo restores the exact objects instead of running the op again, so ids stay the same.
        let Some(op) = &self.op else {
            return self.restore(engine, doc);
        };
        let applied = engine.apply(doc, op.clone())?;
        self.op = None;
        self.patch = Some(applied.undo);
        self.annotations = applied.annotations;
        Ok(())
    }

    fn undo(&mut self, engine: &dyn PdfEngine, doc: DocId) -> Result<(), EngineError> {
        self.restore(engine, doc)
    }
}

/// What the UI shows about a document's changes.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditStatus {
    /// The document's revision after the change (part of every tile URL).
    pub revision: u32,
    /// True when there are changes the file doesn't have.
    pub dirty: bool,
    /// True when there is something to undo.
    pub can_undo: bool,
    /// True when there is something to redo.
    pub can_redo: bool,
}

/// The changes made to one document.
#[derive(Default)]
pub(crate) struct History {
    done: Vec<(u64, Box<dyn Command>)>,
    undone: Vec<(u64, Box<dyn Command>)>,
    next_step: u64,
    /// The last step included in the saved file; 0 is the file as opened.
    saved_step: u64,
    /// The last step forgotten because of [`MAX_STEPS`].
    forgotten_step: u64,
}

impl History {
    /// The step the document is at.
    fn current(&self) -> u64 {
        self.done.last().map_or(self.forgotten_step, |(id, _)| *id)
    }

    pub(crate) fn run(
        &mut self,
        mut command: Box<dyn Command>,
        engine: &dyn PdfEngine,
        doc: DocId,
    ) -> Result<(), EngineError> {
        command.apply(engine, doc)?;
        self.push(command);
        Ok(())
    }

    /// Records a command that has just been applied.
    pub(crate) fn push(&mut self, command: Box<dyn Command>) {
        self.undone.clear();
        self.next_step += 1;
        self.done.push((self.next_step, command));
        if self.done.len() > MAX_STEPS {
            self.forgotten_step = self.done.remove(0).0;
        }
    }

    /// Undoes the last change. Returns false when there is none.
    pub(crate) fn undo(&mut self, engine: &dyn PdfEngine, doc: DocId) -> Result<bool, EngineError> {
        let Some((_, command)) = self.done.last_mut() else {
            return Ok(false);
        };
        command.undo(engine, doc)?;
        self.undone.extend(self.done.pop());
        Ok(true)
    }

    /// Makes the last undone change again. Returns false when there is none.
    pub(crate) fn redo(&mut self, engine: &dyn PdfEngine, doc: DocId) -> Result<bool, EngineError> {
        let Some((_, command)) = self.undone.last_mut() else {
            return Ok(false);
        };
        command.apply(engine, doc)?;
        self.done.extend(self.undone.pop());
        Ok(true)
    }

    pub(crate) fn mark_saved(&mut self) {
        self.saved_step = self.current();
    }

    pub(crate) fn status(&self, revision: u32) -> EditStatus {
        EditStatus {
            revision,
            dirty: self.current() != self.saved_step,
            can_undo: !self.done.is_empty(),
            can_redo: !self.undone.is_empty(),
        }
    }
}
