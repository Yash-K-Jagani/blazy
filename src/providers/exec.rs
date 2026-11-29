use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u128,
}

impl CommandOutput {
    pub fn success(&self) -> bool {
        self.exit_code == Some(0)
    }
}

/// Locate an executable on PATH, respecting PATHEXT on Windows.
pub fn find_executable(names: &[&str]) -> Option<String> {
    let path_var = std::env::var_os("PATH")?;
    let pathext: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD;.PS1".to_string())
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };

    for dir in std::env::split_paths(&path_var) {
        for name in names {
            if cfg!(windows) {
                for ext in &pathext {
                    let candidate = dir.join(format!("{name}{ext}"));
                    if is_executable_file(&candidate) {
                        return Some(candidate.to_string_lossy().into_owned());
                    }
                }
            }
            let direct = dir.join(name);
            if is_executable_file(&direct) {
                return Some(direct.to_string_lossy().into_owned());
            }
        }
    }
    None
}

fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

pub fn build_command(program: &str, args: &[String]) -> Command {
    let lower = program.to_ascii_lowercase();
    if cfg!(windows) && (lower.ends_with(".cmd") || lower.ends_with(".bat")) {
        let mut cmd = Command::new("cmd.exe");
        cmd.arg("/C").arg(program).args(args);
        cmd
    } else if cfg!(windows) && lower.ends_with(".ps1") {
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", program])
            .args(args);
        cmd
    } else {
        let mut cmd = Command::new(program);
        cmd.args(args);
        cmd
    }
}

pub async fn run_command(
    program: &str,
    args: &[String],
    timeout_secs: u64,
) -> Result<CommandOutput, String> {
    let started = Instant::now();
    let mut cmd = build_command(program, args);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn '{}': {e}", PathBuf::from(program).display()))?;

    let waited = tokio::time::timeout(
        Duration::from_secs(timeout_secs),
        child.wait_with_output(),
    )
    .await;

    match waited {
        Ok(Ok(output)) => Ok(CommandOutput {
            exit_code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            duration_ms: started.elapsed().as_millis(),
        }),
        Ok(Err(e)) => Err(format!("failed waiting for '{program}': {e}")),
        Err(_) => Err(format!(
            "command '{program} {}' timed out after {timeout_secs}s",
            args.join(" ")
        )),
    }
}

pub fn first_non_empty_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(ToString::to_string)
}

pub async fn run_command_streaming<F>(
    program: &str,
    args: &[String],
    timeout_secs: u64,
    mut on_line: F,
) -> Result<CommandOutput, String>
where
    F: FnMut(&'static str, &str),
{
    use tokio::io::{AsyncBufReadExt, BufReader};

    let started = Instant::now();
    let mut cmd = build_command(program, args);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn '{}': {e}", PathBuf::from(program).display()))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let mut out_lines = stdout.map(|s| BufReader::new(s).lines());
    let mut err_lines = stderr.map(|s| BufReader::new(s).lines());

    let mut collected_out = String::new();
    let mut collected_err = String::new();
    let deadline = tokio::time::sleep(Duration::from_secs(timeout_secs));
    tokio::pin!(deadline);

    loop {
        let out_done = out_lines.is_none();
        let err_done = err_lines.is_none();
        if out_done && err_done {
            break;
        }

        tokio::select! {
            _ = &mut deadline => {
                let _ = child.kill().await;
                return Err(format!("command '{program} {}' timed out after {timeout_secs}s", args.join(" ")));
            }
            res = async {
                match out_lines.as_mut() {
                    Some(r) => r.next_line().await,
                    None => std::future::pending().await,
                }
            }, if out_lines.is_some() => {
                match res {
                    Ok(Some(line)) => {
                        on_line("stdout", &line);
                        collected_out.push_str(&line);
                        collected_out.push('\n');
                    }
                    _ => out_lines = None,
                }
            }
            res = async {
                match err_lines.as_mut() {
                    Some(r) => r.next_line().await,
                    None => std::future::pending().await,
                }
            }, if err_lines.is_some() => {
                match res {
                    Ok(Some(line)) => {
                        on_line("stderr", &line);
                        collected_err.push_str(&line);
                        collected_err.push('\n');
                    }
                    _ => err_lines = None,
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("failed waiting for '{program}': {e}"))?;

    Ok(CommandOutput {
        exit_code: status.code(),
        stdout: collected_out,
        stderr: collected_err,
        duration_ms: started.elapsed().as_millis(),
    })
}
