use std::{
    fs,
    path::{Path, PathBuf},
};

use katana_chat_ui::{
    ChatOutputKind, ChatSession, ChatUiAction, CodeOutput, DiffCandidateOutput,
    FileCandidateOutput, HostActionKind, OutputStatus, PermissionRequestOutput, TextOutput,
    ToolResultOutput, VendorUiState,
};

use crate::{
    ChatHistoryStore, ChatHostEffect, ChatHostError, ChatHostState, ChatOutputExecutor,
    ChatProviderPoll,
};
mod tests_shared_output;
mod tests_shared_projection;
mod tests_shared_state;
use tests_shared_output::*;
use tests_shared_projection::*;
use tests_shared_state::*;

mod tests_action_history;
mod tests_state_behaviors;
mod tests_surface_projection;
