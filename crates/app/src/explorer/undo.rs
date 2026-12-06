//! The undo stack for rename, move, copy and delete.
//!
//! Only the *last* operation is kept per entry, and the stack is in-memory:
//! restarting Vexlore clears it, matching Explorer's own file-operation undo.
//! Deletes are restored from the Recycle Bin through the identifiers listed by
//! the `trash` crate right after the deletion.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::Context;
use vexlore_fs::ops::{self, OpError};
use vexlore_fs::{TrashedItem, restore_trashed, trash_paths};

use super::Explorer;

const UNDO_LIMIT: usize = 64;

#[derive(Debug, Clone)]
pub(super) enum UndoAction {
    Rename { from: PathBuf, to: PathBuf },
    Move { pairs: Vec<(PathBuf, PathBuf)> },
    Copy { created: Vec<PathBuf> },
    Delete { items: Vec<TrashedItem> },
}

struct UndoOutcome {
    message: String,
    select: Option<PathBuf>,
}

impl Explorer {
    pub(super) fn record_undo(&mut self, action: UndoAction) {
        self.undo_stack.push(action);
        if self.undo_stack.len() > UNDO_LIMIT {
            self.undo_stack.remove(0);
        }
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(action) = self.undo_stack.pop() else {
            self.status = Some("Nothing to undo".to_owned());
            cx.notify();
            return;
        };
        self.status = Some("Undoing…".to_owned());
        cx.notify();
        let work = action.clone();
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move { apply_undo(&work) }).await;
            this.update(cx, |this, cx| match result {
                Ok(outcome) => {
                    this.finish_undo(&action, outcome, cx);
                }
                Err(err) => {
                    // Keep the entry so a transient lock can be retried.
                    this.undo_stack.push(action);
                    this.report_op("Undo", &err);
                }
            })
            .ok();
        })
        .detach();
    }

    fn finish_undo(&mut self, action: &UndoAction, outcome: UndoOutcome, cx: &mut Context<Self>) {
        match action {
            UndoAction::Rename { from, to } => self.relocate_tags(to, from, cx),
            UndoAction::Move { pairs } => {
                for (original, current) in pairs {
                    self.relocate_tags(current, original, cx);
                }
            }
            UndoAction::Copy { created } => {
                for path in created {
                    self.forget_tags(path, cx);
                }
            }
            UndoAction::Delete { .. } => {}
        }
        self.status = Some(outcome.message);
        if let Some(path) = outcome.select {
            self.pending_select = Some(path);
        }
        if self.state.search_mode {
            self.run_search(cx);
        }
        self.refresh(cx);
        cx.notify();
    }

    /// Moves tag records with a file/folder (rename, move and their undo).
    pub(super) fn relocate_tags(
        &mut self,
        from: &std::path::Path,
        to: &std::path::Path,
        cx: &mut Context<Self>,
    ) {
        let mut index = (*self.tags).clone();
        index.move_subtree(from, to);
        self.tags = Arc::new(index);
        self.persist_tags(cx);
    }

    pub(super) fn duplicate_tags(
        &mut self,
        from: &std::path::Path,
        to: &std::path::Path,
        cx: &mut Context<Self>,
    ) {
        let mut index = (*self.tags).clone();
        index.copy_subtree(from, to);
        self.tags = Arc::new(index);
        self.persist_tags(cx);
    }

    pub(super) fn forget_tags(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let mut index = (*self.tags).clone();
        index.remove_subtree(path);
        self.tags = Arc::new(index);
        self.persist_tags(cx);
    }
}

fn apply_undo(action: &UndoAction) -> Result<UndoOutcome, OpError> {
    match action {
        UndoAction::Rename { from, to } => {
            ops::move_to(to, from)?;
            Ok(UndoOutcome { message: "Undid rename".to_owned(), select: Some(from.clone()) })
        }
        UndoAction::Move { pairs } => {
            for (original, current) in pairs {
                ops::move_to(current, original)?;
            }
            Ok(UndoOutcome {
                message: format!("Moved {} item(s) back", pairs.len()),
                select: pairs.first().map(|(original, _)| original.clone()),
            })
        }
        UndoAction::Copy { created } => {
            let trashed = trash_paths(created)?;
            let count = if trashed.is_empty() { created.len() } else { trashed.len() };
            Ok(UndoOutcome { message: format!("Removed {count} copied item(s)"), select: None })
        }
        UndoAction::Delete { items } => {
            restore_trashed(items)?;
            Ok(UndoOutcome {
                message: format!("Restored {} item(s) from the Recycle Bin", items.len()),
                select: items.first().map(TrashedItem::original_path),
            })
        }
    }
}
