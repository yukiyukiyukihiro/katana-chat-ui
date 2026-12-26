use std::{
    env,
    ffi::OsString,
    fs::OpenOptions,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Map, Value};
use tempfile::NamedTempFile;

const REAL_NPX: &str = "KCU_ACP_REAL_NPX";
const TRACE_DIR: &str = "KCU_ACP_RPC_TRACE_DIR";

fn main() -> Result<(), String> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let adapter = StdioBridge::adapter_name(&args);
    let (child, recorder) = StdioBridge::launch(&args, adapter, StdioBridge::trace_dir()?)?;
    StdioBridge::forward(child, recorder)
}

mod stdio_flow;
use stdio_flow::StdioBridge;
