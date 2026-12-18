//! Cross-platform mock `fxc` script generators (`.cmd` on Windows, `.sh` on Unix).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn write_script(dir: &Path, name: &str, windows_body: &str, unix_body: &str) -> PathBuf {
    #[cfg(windows)]
    {
        let _ = unix_body;
        let path = dir.join(format!("{name}.cmd"));
        std::fs::write(&path, windows_body).expect("mock fxc writes");
        path
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = windows_body;
        let path = dir.join(format!("{name}.sh"));
        std::fs::write(&path, unix_body).expect("mock fxc writes");
        let mut perms = std::fs::metadata(&path).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod");
        path
    }
}

/// Write a mock `fxc` script that copies `bytes_file` to positional argument 8, or exits 1 with
/// a mock `error X3000` line on stderr when `bytes_file` is `None`.
pub fn write_mock_fxc(dir: &Path, name: &str, bytes_file: Option<&Path>) -> PathBuf {
    let (win, unix) = match bytes_file {
        Some(src) => (
            format!(
                "@echo off\r\ncopy /y \"{}\" \"%~8\" >nul\r\n",
                src.display()
            ),
            format!("#!/bin/sh\ncp \"{}\" \"$8\"\n", src.display()),
        ),
        None => (
            "@echo off\r\n>&2 echo mock.hlsl(1,1): error X3000: mock failure\r\nexit /b 1\r\n"
                .to_owned(),
            "#!/bin/sh\necho \"mock.hlsl(1,1): error X3000: mock failure\" >&2\nexit 1\n"
                .to_owned(),
        ),
    };
    write_script(dir, name, &win, &unix)
}

/// Write a mock `fxc` script that parses `/Fo <out>`, optionally logs all arguments to `args_log`,
/// and copies `compiled_file` to `<out>`.
pub fn write_fo_mock_fxc(
    dir: &Path,
    name: &str,
    compiled_file: &Path,
    args_log: Option<&Path>,
) -> PathBuf {
    let mut win = String::from("@echo off\r\nsetlocal enabledelayedexpansion\r\n");
    let mut unix = String::from("#!/bin/sh\n");
    if let Some(log) = args_log {
        let _ = write!(win, ">\"{}\" echo %*\r\n", log.display());
        let _ = writeln!(unix, "echo \"$*\" > \"{}\"", log.display());
    }
    let _ = write!(
        win,
        "set \"OUT=\"\r\n:loop\r\nif \"%~1\"==\"\" goto done\r\nif /i \"%~1\"==\"/Fo\" (\r\n  set \"OUT=%~2\"\r\n  shift\r\n)\r\nshift\r\ngoto loop\r\n:done\r\ncopy /y \"{}\" \"%OUT%\" >nul\r\n",
        compiled_file.display()
    );
    let _ = write!(
        unix,
        "OUT=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"/Fo\" ]; then OUT=\"$2\"; shift 2; continue; fi\n  shift\ndone\ncp \"{}\" \"$OUT\"\n",
        compiled_file.display()
    );
    write_script(dir, name, &win, &unix)
}

/// Write a mock `fxc` script that prints optional stdout and stderr messages and exits 1.
pub fn write_failing_mock_fxc(
    dir: &Path,
    name: &str,
    stderr_msg: &str,
    stdout_msg: &str,
) -> PathBuf {
    let mut win = String::from("@echo off\r\n");
    let mut unix = String::from("#!/bin/sh\n");
    if !stdout_msg.is_empty() {
        let _ = write!(win, "echo {stdout_msg}\r\n");
        let _ = writeln!(unix, "echo \"{stdout_msg}\"");
    }
    if !stderr_msg.is_empty() {
        let _ = write!(win, "1>&2 echo {stderr_msg}\r\n");
        let _ = writeln!(unix, "echo \"{stderr_msg}\" >&2");
    }
    win.push_str("exit /b 1\r\n");
    unix.push_str("exit 1\n");
    write_script(dir, name, &win, &unix)
}

/// Write a mock `fxc` script that blocks until `gate_file` exists, then parses `/Fo <out>` and
/// copies `compiled_file` to `<out>`.
pub fn write_delayed_mock_fxc(
    dir: &Path,
    name: &str,
    compiled_file: &Path,
    gate_file: &Path,
) -> PathBuf {
    let win = format!(
        "@echo off\r\npowershell -NoProfile -Command \"while (-not (Test-Path -LiteralPath '{}')) {{ Start-Sleep -Milliseconds 10 }}\"\r\nset \"OUT=\"\r\n:loop\r\nif \"%~1\"==\"\" goto done\r\nif /i \"%~1\"==\"/Fo\" (\r\n  set \"OUT=%~2\"\r\n  shift\r\n)\r\nshift\r\ngoto loop\r\n:done\r\ncopy /y \"{}\" \"%OUT%\" >nul\r\n",
        gate_file.display(),
        compiled_file.display(),
    );
    let unix = format!(
        "#!/bin/sh\nwhile [ ! -f \"{}\" ]; do sleep 0.01; done\nOUT=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"/Fo\" ]; then OUT=\"$2\"; shift 2; continue; fi\n  shift\ndone\ncp \"{}\" \"$OUT\"\n",
        gate_file.display(),
        compiled_file.display(),
    );
    write_script(dir, name, &win, &unix)
}

/// Write a mock `fxc` script that inspects input file argument 9 for `marker` and copies
/// `specialized_pso` if found or `default_pso` otherwise to positional argument 8.
pub fn write_specializing_mock_fxc(
    dir: &Path,
    name: &str,
    marker: &str,
    default_pso: &Path,
    specialized_pso: &Path,
) -> PathBuf {
    let win = format!(
        "@echo off\r\n\
         findstr /C:\"{marker}\" \"%~9\" >nul 2>&1\r\n\
         if errorlevel 1 (\r\n\
           copy /y \"{}\" \"%~8\" >nul\r\n\
         ) else (\r\n\
           copy /y \"{}\" \"%~8\" >nul\r\n\
         )\r\n",
        default_pso.display(),
        specialized_pso.display()
    );
    let unix = format!(
        "#!/bin/sh\n\
         if grep -q '{marker}' \"$9\"; then\n\
           cp \"{}\" \"$8\"\n\
         else\n\
           cp \"{}\" \"$8\"\n\
         fi\n",
        specialized_pso.display(),
        default_pso.display()
    );
    write_script(dir, name, &win, &unix)
}
