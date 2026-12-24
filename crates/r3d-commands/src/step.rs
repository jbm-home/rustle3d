//! Script steps: what the CLI `run` subcommand and MCP batch accept.
//!
//! A step is a JSON object with a `type`: a command name, a query name,
//! `history.undo`, `history.redo`, `history.list`, `history.go_to`
//! (`{"type": "history.go_to", "at": 3}`), or `batch` (`{"type": "batch",
//! "commands": [...]}`, executed atomically as one undo step, named by an
//! optional `label`), or `try` (`{"type": "try", "step": {...}}`: a command
//! or a batch checked as it would run, and nothing changed).

use serde_json::Value;

use crate::error::CommandError;
use crate::registry::{Action, Command, Query};

pub const UNDO: &str = "history.undo";
pub const REDO: &str = "history.redo";
pub const LIST: &str = "history.list";
pub const GO_TO: &str = "history.go_to";
pub const BATCH: &str = "batch";
pub const TRY: &str = "try";

/// One step of a script.
#[derive(Clone, Debug)]
pub enum Step {
    Command(Command),
    Query(Query),
    /// Writes files; needs a project folder (see `Workspace`).
    Action(Action),
    Undo,
    Redo,
    /// The steps of the history, and how many are done.
    List,
    /// Undo or redo until `at` steps are done.
    GoTo(usize),
    /// Commands run atomically as one undo step called `label`.
    Batch {
        label: String,
        commands: Vec<Command>,
    },
    /// Would these commands, run atomically, be accepted? Nothing changes.
    Try {
        commands: Vec<Command>,
    },
}

fn type_of(value: &Value) -> Result<String, CommandError> {
    value
        .get("type")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| CommandError::Malformed {
            name: "step".into(),
            detail: "expected an object with a string `type` field".into(),
        })
}

fn malformed(name: &str, e: serde_json::Error) -> CommandError {
    CommandError::Malformed {
        name: name.to_owned(),
        detail: e.to_string(),
    }
}

fn is_command(name: &str) -> bool {
    Command::registry().iter().any(|i| i.name == name)
}

fn is_query(name: &str) -> bool {
    Query::registry().iter().any(|i| i.name == name)
}

fn is_action(name: &str) -> bool {
    Action::registry().iter().any(|i| i.name == name)
}

/// Parse a command, with clear errors for unknown names. Every command
/// takes `confirm`: those that need no confirmation ignore it, so callers
/// need not know which ones do.
pub fn parse_command(mut value: Value) -> Result<Command, CommandError> {
    let name = type_of(&value)?;
    let Some(info) = Command::registry().into_iter().find(|i| i.name == name) else {
        return Err(CommandError::UnknownType { name });
    };
    if !info.destructive
        && let Some(args) = value.as_object_mut()
        && args.get("confirm").is_some_and(Value::is_boolean)
    {
        args.remove("confirm");
    }
    serde_json::from_value(value).map_err(|e| malformed(&name, e))
}

/// Parse a query, with clear errors for unknown names.
pub fn parse_query(value: Value) -> Result<Query, CommandError> {
    let name = type_of(&value)?;
    if !is_query(&name) {
        return Err(CommandError::UnknownType { name });
    }
    serde_json::from_value(value).map_err(|e| malformed(&name, e))
}

impl Step {
    pub fn from_value(value: Value) -> Result<Step, CommandError> {
        let name = type_of(&value)?;
        match name.as_str() {
            UNDO => Ok(Step::Undo),
            REDO => Ok(Step::Redo),
            GO_TO => value
                .get("at")
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .map(Step::GoTo)
                .ok_or_else(|| CommandError::Malformed {
                    name,
                    detail: "expected `at`, a whole number of steps".into(),
                }),
            LIST => Ok(Step::List),
            BATCH => {
                let Value::Object(mut obj) = value else {
                    return Err(CommandError::Malformed {
                        name,
                        detail: "expected an object".into(),
                    });
                };
                let label = match obj.remove("label") {
                    None => BATCH.to_owned(),
                    Some(Value::String(label)) if !label.trim().is_empty() => label,
                    Some(_) => {
                        return Err(CommandError::Malformed {
                            name,
                            detail: "`label` must be a non-empty string".into(),
                        });
                    }
                };
                let Some(Value::Array(items)) = obj.remove("commands") else {
                    return Err(CommandError::Malformed {
                        name,
                        detail: "expected a `commands` array".into(),
                    });
                };
                let commands = items
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| parse_command(v).map_err(|e| e.at(i)))
                    .collect::<Result<_, _>>()?;
                Ok(Step::Batch { label, commands })
            }
            TRY => {
                let step = value.get("step").cloned().unwrap_or_default();
                let commands = match Step::from_value(step)? {
                    Step::Command(c) => vec![c],
                    Step::Batch { commands, .. } => commands,
                    _ => {
                        return Err(CommandError::Malformed {
                            name,
                            detail: "expected `step`, a command or a batch".into(),
                        });
                    }
                };
                Ok(Step::Try { commands })
            }
            n if is_command(n) => parse_command(value).map(Step::Command),
            n if is_query(n) => parse_query(value).map(Step::Query),
            n if is_action(n) => serde_json::from_value(value)
                .map(Step::Action)
                .map_err(|e| malformed(&name, e)),
            _ => Err(CommandError::UnknownType { name }),
        }
    }
}
