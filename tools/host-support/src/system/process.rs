use std::{ffi::OsStr, process::Command};

pub struct ProcessService;

impl ProcessService {
    pub fn command(program: impl AsRef<OsStr>) -> Command {
        let command = Command::new(program);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let mut command = command;
            command.creation_flags(CREATE_NO_WINDOW);
            command
        }
        #[cfg(not(windows))]
        command
    }
}
