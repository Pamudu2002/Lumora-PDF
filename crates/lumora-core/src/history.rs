//! Undo and redo: the [`Command`] trait and the [`History`] of one document.

use lumora_engine::{
    Applied, DocId, EngineError, EngineOp, ObjectPatch, PageIndex, PageSize, PdfEngine,
};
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

    /// True when the change is about pages, so their number, order or sizes may differ after it
    /// is made or undone.
    fn changes_pages(&self) -> bool {
        false
    }
}

/// Runs one [`EngineOp`].
pub(crate) struct EngineCommand {
    op: Option<EngineOp>,
    /// Puts the document in the other state: undoes when applied, redoes when undone.
    patch: Option<ObjectPatch>,
    /// The annotations the change was about, once applied.
    pub(crate) annotations: Vec<String>,
    /// The pages it was about, for a change to pages.
    pub(crate) pages: Option<Vec<PageIndex>>,
}

impl EngineCommand {
    pub(crate) fn new(op: EngineOp) -> Self {
        Self {
            op: Some(op),
            patch: None,
            annotations: Vec::new(),
            pages: None,
        }
    }

    /// A change that has already been made.
    pub(crate) fn made(applied: Applied) -> Self {
        Self {
            op: None,
            patch: Some(applied.undo),
            annotations: applied.annotations,
            pages: applied.pages,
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
        let Some(op) = self.op.take() else {
            return self.restore(engine, doc);
        };
        let applied = engine.apply(doc, op)?;
        self.pages = applied.pages;
        self.patch = Some(applied.undo);
        self.annotations = applied.annotations;
        Ok(())
    }

    fn undo(&mut self, engine: &dyn PdfEngine, doc: DocId) -> Result<(), EngineError> {
        self.restore(engine, doc)
    }

    fn changes_pages(&self) -> bool {
        self.patch.as_ref().is_some_and(ObjectPatch::changes_pages)
    }
}

/// What the UI shows about a document's changes.
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Serialize)]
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
    /// The display size of every page, when their number, order or sizes may have changed.
    pub page_sizes: Option<Vec<PageSize>>,
}

/// What a change touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Things on pages.
    Content,
    /// The pages themselves.
    Pages,
}

impl Scope {
    pub(crate) fn of(command: &dyn Command) -> Self {
        if command.changes_pages() {
            Self::Pages
        } else {
            Self::Content
        }
    }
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
    ) -> Result<Scope, EngineError> {
        command.apply(engine, doc)?;
        let scope = Scope::of(command.as_ref());
        self.push(command);
        Ok(scope)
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

    /// Undoes the last change. Returns what it was about, or `None` when there is none.
    pub(crate) fn undo(
        &mut self,
        engine: &dyn PdfEngine,
        doc: DocId,
    ) -> Result<Option<Scope>, EngineError> {
        let Some((_, command)) = self.done.last_mut() else {
            return Ok(None);
        };
        command.undo(engine, doc)?;
        let scope = Scope::of(command.as_ref());
        self.undone.extend(self.done.pop());
        Ok(Some(scope))
    }

    /// Makes the last undone change again. Returns what it is about, or `None` when there is none.
    pub(crate) fn redo(
        &mut self,
        engine: &dyn PdfEngine,
        doc: DocId,
    ) -> Result<Option<Scope>, EngineError> {
        let Some((_, command)) = self.undone.last_mut() else {
            return Ok(None);
        };
        command.apply(engine, doc)?;
        let scope = Scope::of(command.as_ref());
        self.done.extend(self.undone.pop());
        Ok(Some(scope))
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
            page_sizes: None,
        }
    }
}
