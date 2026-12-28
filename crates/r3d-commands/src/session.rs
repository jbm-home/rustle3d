//! A project being edited: the document plus its history.

use std::collections::BTreeMap;

use r3d_core::integrity::IntegrityError;
use r3d_core::{FacingLink, Panel, PanelId, Project, Transaction};
use serde_json::{Value, json};

use crate::error::{CommandError, Invalid};
use crate::history::{History, Moved};
use crate::progress::Progress;
use crate::registry::{Command, Query};
use crate::spec::{CommandOutput, to_value};
use crate::step::Step;

/// Linked facings and their links.
type Links = BTreeMap<PanelId, FacingLink>;

/// How a list of commands runs as one undo step.
struct Run<'a> {
    label: &'a str,
    merge_key: Option<String>,
    /// Errors say which command failed (a batch).
    indexed: bool,
    progress: &'a Progress,
}

/// A project plus its undo history. All front-ends edit through this.
#[derive(Debug)]
pub struct Session {
    project: Project,
    history: History,
    /// The facings unlinked by the last step, and their links: while it is
    /// a drag that goes on, they are linked again if their piece has room
    /// for them after all.
    let_go: Links,
    dirty: bool,
    revision: u64,
}

impl Session {
    pub fn new(project: Project) -> Self {
        Self {
            project,
            history: History::default(),
            let_go: Links::new(),
            dirty: false,
            revision: 0,
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// End the current merge run of the history.
    pub fn seal_history(&mut self) {
        self.history.seal();
    }

    /// Unsaved changes since the last [`Session::mark_saved`].
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    /// A number that changes with every change to the document (a
    /// command, an undo, a redo): what was derived from it at one
    /// revision holds until the next.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Put `project` in place of the document (a version brought back):
    /// the undo history starts again, as when a project is opened.
    pub(crate) fn replace(&mut self, project: Project) {
        self.project = project;
        self.history = History::default();
        self.changed();
    }

    fn changed(&mut self) {
        self.dirty = true;
        self.revision += 1;
    }

    /// Execute one command as one undo step.
    pub fn execute(&mut self, cmd: &Command) -> Result<CommandOutput, CommandError> {
        self.execute_with(cmd, &Progress::default())
    }

    /// [`Session::execute`], reporting to `progress` and stopping when it
    /// asks (long commands only; see [`Progress`]).
    pub fn execute_with(
        &mut self,
        cmd: &Command,
        progress: &Progress,
    ) -> Result<CommandOutput, CommandError> {
        let step = Run {
            label: cmd.name(),
            merge_key: cmd.merge_key(),
            indexed: false,
            progress,
        };
        self.execute_all(std::slice::from_ref(cmd), step)
            .map(|mut outs| outs.pop().unwrap_or_default())
    }

    /// Execute commands atomically as a single undo step named `label`. If
    /// any command fails, nothing is changed and the error says which one.
    fn execute_batch_with(
        &mut self,
        label: &str,
        cmds: &[Command],
        progress: &Progress,
    ) -> Result<Vec<CommandOutput>, CommandError> {
        let step = Run {
            label,
            merge_key: None,
            indexed: true,
            progress,
        };
        self.execute_all(cmds, step)
    }

    fn execute_all(
        &mut self,
        cmds: &[Command],
        step: Run<'_>,
    ) -> Result<Vec<CommandOutput>, CommandError> {
        let again = if self.history.goes_on(step.merge_key.as_deref()) {
            self.let_go.clone()
        } else {
            Links::new()
        };
        let (tx, outputs, let_go) =
            apply_all(&mut self.project, cmds, &again, step.indexed, step.progress)?;
        let changes = tx.commit();
        self.let_go = let_go;
        if !changes.is_empty() {
            self.changed();
        }
        self.history.push(step.label, step.merge_key, changes);
        Ok(outputs)
    }

    /// Whether `cmds`, run atomically, would be accepted: checked as they
    /// would run, then taken back. The document, its revision and its
    /// history stay as they are.
    fn try_all(&mut self, cmds: &[Command], progress: &Progress) -> Result<(), CommandError> {
        let indexed = cmds.len() > 1;
        apply_all(&mut self.project, cmds, &Links::new(), indexed, progress).map(drop)
    }

    /// Undo the last step.
    pub fn undo(&mut self) -> Result<Moved, CommandError> {
        let moved = self
            .history
            .undo(&mut self.project)
            .ok_or(CommandError::NothingToUndo)?;
        self.changed();
        Ok(moved)
    }

    /// Redo the last undone step.
    pub fn redo(&mut self) -> Result<Moved, CommandError> {
        let moved = self
            .history
            .redo(&mut self.project)
            .ok_or(CommandError::NothingToRedo)?;
        self.changed();
        Ok(moved)
    }

    /// Undo or redo until `at` steps of the history are done.
    pub fn go_to(&mut self, at: usize) -> Result<Moved, CommandError> {
        let len = self.history.len();
        if at > len {
            return Err(CommandError::invalid("at", Invalid::Range(0.0, len as f64)));
        }
        let moved = self
            .history
            .go_to(&mut self.project, at)
            .unwrap_or_default();
        if !moved.label.is_empty() {
            self.changed();
        }
        Ok(moved)
    }

    /// The steps of the history, oldest first, and how many are done.
    pub fn history_list(&self) -> Value {
        let steps: Vec<Value> = self
            .history
            .labels()
            .into_iter()
            .map(|label| json!({ "label": label }))
            .collect();
        json!({ "steps": steps, "at": self.history.undo_len() })
    }

    pub fn query(&self, q: &Query) -> Result<Value, CommandError> {
        q.run(&self.project)
    }

    /// Run any script step and return its JSON result.
    pub fn run_step(&mut self, step: &Step) -> Result<Value, CommandError> {
        self.run_step_with(step, &Progress::default())
    }

    /// [`Session::run_step`], reporting to `progress` and stopping when it
    /// asks (long steps only; see [`Progress`]).
    pub fn run_step_with(
        &mut self,
        step: &Step,
        progress: &Progress,
    ) -> Result<Value, CommandError> {
        match step {
            Step::Command(c) => to_value(&self.execute_with(c, progress)?),
            Step::Batch { label, commands } => {
                to_value(&self.execute_batch_with(label, commands, progress)?)
            }
            Step::Try { commands } => {
                self.try_all(commands, progress)?;
                Ok(json!({ "accepted": true }))
            }
            Step::Query(q) => self.query(q),
            Step::Undo => {
                let m = self.undo()?;
                Ok(json!({ "undone": m.label, "panels": m.panels }))
            }
            Step::Redo => {
                let m = self.redo()?;
                Ok(json!({ "redone": m.label, "panels": m.panels }))
            }
            Step::GoTo(at) => {
                let m = self.go_to(*at)?;
                Ok(json!({ "at": self.history.undo_len(), "panels": m.panels }))
            }
            Step::List => Ok(self.history_list()),
            Step::Action(a) => Err(CommandError::NeedsProject { name: a.name() }),
        }
    }
}

/// Apply `cmds` to `project` and settle what follows from them, in a
/// transaction left to commit; dropped, it takes everything back.
fn apply_all<'a>(
    project: &'a mut Project,
    cmds: &[Command],
    again: &Links,
    indexed: bool,
    progress: &Progress,
) -> Result<(Transaction<'a>, Vec<CommandOutput>, Links), CommandError> {
    let wrap = |i: usize, e: CommandError| if indexed { e.at(i) } else { e };
    for (i, cmd) in cmds.iter().enumerate() {
        if cmd.destructive() && !cmd.confirmed() {
            return Err(wrap(
                i,
                CommandError::ConfirmationRequired {
                    command: cmd.name(),
                },
            ));
        }
    }
    let was_between = crate::commands::between_buttons(project);
    let was_shared = crate::commands::one_layer_shared(project);
    let was_folding = crate::commands::lapel_fault(project).is_none();
    let linked = project
        .panels()
        .iter()
        .filter_map(|(id, p)| Some((*id, p.facing.clone()?)));
    let mut links: Links = linked.chain(again.clone()).collect();
    let mut tx = Transaction::begin(project);
    for (id, link) in again {
        let panel = tx.project().panel(*id).cloned();
        if let Some(panel) = panel.filter(|p| p.contour.len() == link.edges.len()) {
            let facing = Some(link.clone());
            tx.put_panel(*id, Panel { facing, ..panel });
        }
    }
    let mut outputs = Vec::with_capacity(cmds.len());
    for (i, cmd) in cmds.iter().enumerate() {
        outputs.push(cmd.apply(&mut tx, progress).map_err(|e| wrap(i, e))?);
    }
    // Constraints hold after every step; shirring rows follow their
    // pieces' outlines; then the derived geometry follows.
    crate::commands::settle_constraints(&mut tx)?;
    crate::commands::settle_trims(&mut tx);
    crate::commands::settle_shirring(&mut tx);
    crate::commands::settle_details(&mut tx);
    crate::commands::settle_lapels(&mut tx);
    crate::commands::sync_derived(&mut tx)?;
    crate::commands::settle_layers(&mut tx);
    crate::commands::settle_prints(&mut tx);
    let on_its_own = |id: &PanelId| tx.project().panel(*id).is_some_and(|p| p.facing.is_none());
    links.retain(|id, _| on_its_own(id));
    if let Some(last) = outputs.last_mut() {
        last.unlinked = links.keys().copied().collect();
    }
    // Whatever brought it there: a seam, a button, a piece reshaped.
    if was_between.is_none() && crate::commands::between_buttons(tx.project()).is_some() {
        return Err(CommandError::invalid("panel", Invalid::BetweenButtons));
    }
    if was_shared.is_none() && crate::commands::one_layer_shared(tx.project()).is_some() {
        return Err(CommandError::invalid("panel", Invalid::SharedLayer));
    }
    if was_folding && let Some(why) = crate::commands::lapel_fault(tx.project()) {
        return Err(CommandError::invalid("panel", why));
    }
    // Never commit a document that breaks an invariant: but for a size
    // asked for, that would be a bug in a command. The transaction is
    // rolled back on return.
    tx.project().check_integrity().map_err(|e| match e {
        IntegrityError::TooLarge { entity } => CommandError::TooLarge { id: entity },
        e => CommandError::Internal {
            detail: e.to_string(),
        },
    })?;
    Ok((tx, outputs, links))
}
