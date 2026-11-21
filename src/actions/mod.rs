//! Context-sensitive action catalog, command execution, and shell helpers.

mod catalog;
mod exec;
mod shell;
#[cfg(test)]
mod tests;

pub use catalog::actions_for_item;
pub use exec::{
    ExecOutcome, batch_hunk_diff_command, execute_action, execute_batch_default, spawn_agent_at,
};
pub(crate) use shell::{copy_to_clipboard, shell_escape};
