//! Rust SDK + AI-agent tool SDK for the Zepa programming language CLI.
//!
//! Zero dependencies. Wraps the `zepa` binary (no shell, timeout via
//! polling, output cap) and parses `check --json` schema v1 + legacy.
//! The agent registry governs calls made through it only; it is not
//! an OS sandbox. Requires a zepa binary on PATH (or set `binary`).

pub mod agent;

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub code: Option<String>,
    pub kind: Option<String>,
    pub severity: String,
    pub file: Option<String>,
    pub line: Option<i64>,
    pub column: Option<i64>,
    pub message: String,
    pub help: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckResult {
    pub ok: bool,
    pub schema: Option<String>,
    pub schema_version: Option<i64>,
    pub project: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawResult {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CliError {
    pub message: String,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}
impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for CliError {}

/// Minimal JSON string-field extraction (zero-dep scaffold; a serde
/// feature is an owner decision, see Cargo.toml note).
fn json_string(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let mut rest = text;
    while let Some(i) = rest.find(&pat) {
        let after = rest[i + pat.len()..].trim_start();
        if let Some(after) = after.strip_prefix(':') {
            let after = after.trim_start();
            if after.starts_with("null") {
                return None;
            }
            if let Some(s) = after.strip_prefix('"') {
                let mut out = String::new();
                let mut chars = s.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => return Some(out),
                        '\\' => match chars.next() {
                            Some('n') => out.push('\n'),
                            Some('t') => out.push('\t'),
                            Some(other) => out.push(other),
                            None => break,
                        },
                        c => out.push(c),
                    }
                }
                return Some(out);
            }
            return None;
        }
        rest = &rest[i + pat.len()..];
    }
    None
}

fn json_int(text: &str, key: &str) -> Option<i64> {
    let pat = format!("\"{}\"", key);
    let i = text.find(&pat)?;
    let after = text[i + pat.len()..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start();
    let digits: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits.parse().ok()
}

fn json_bool(text: &str, key: &str) -> bool {
    let pat = format!("\"{}\"", key);
    if let Some(i) = text.find(&pat) {
        let after = text[i + pat.len()..].trim_start();
        if let Some(after) = after.strip_prefix(':') {
            return after.trim_start().starts_with("true");
        }
    }
    false
}

/// Parse schema v1 (`diagnostics[]`) and legacy flattened payloads.
/// Note: scaffold extracts the first diagnostic's fields; multi-
/// diagnostic fidelity needs a real JSON parser (serde feature).
pub fn parse_check_json(text: &str) -> Result<CheckResult, CliError> {
    if !text.trim_start().starts_with('{') {
        return Err(CliError {
            message: "zepa check --json did not return JSON".into(),
            code: None,
            stdout: text.into(),
            stderr: String::new(),
        });
    }
    let ok = json_bool(text, "ok");
    let has_diagnostics = text.contains("\"diagnostics\"");
    let mut diagnostics = Vec::new();
    if !ok {
        diagnostics.push(Diagnostic {
            code: json_string(text, "code"),
            kind: json_string(text, "kind"),
            severity: json_string(text, "severity").unwrap_or_else(|| "error".into()),
            file: json_string(text, "file"),
            line: json_int(text, "line"),
            column: json_int(text, "column"),
            message: json_string(text, "message")
                .or_else(|| json_string(text, "error"))
                .unwrap_or_else(|| "check failed".into()),
            help: json_string(text, "help"),
        });
    }
    Ok(CheckResult {
        ok,
        schema: if has_diagnostics {
            json_string(text, "schema")
        } else {
            None
        },
        schema_version: if has_diagnostics {
            json_int(text, "schema_version")
        } else {
            None
        },
        project: json_string(text, "project"),
        diagnostics,
        exit_code: None,
    })
}

pub struct Client {
    pub binary: String,
    pub timeout: Duration,
    pub max_output_bytes: usize,
    pub cwd: Option<String>,
}

impl Default for Client {
    fn default() -> Self {
        Client {
            binary: "zepa".into(),
            timeout: Duration::from_secs(30),
            max_output_bytes: 8 * 1024 * 1024,
            cwd: None,
        }
    }
}

impl Client {
    pub fn new(binary: &str) -> Self {
        Client {
            binary: binary.into(),
            ..Default::default()
        }
    }

    pub fn run_raw(&self, args: &[&str]) -> Result<RawResult, CliError> {
        let mut cmd = Command::new(&self.binary); // no shell
        cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(dir) = &self.cwd {
            cmd.current_dir(dir);
        }
        let mut child = cmd.spawn().map_err(|e| CliError {
            message: format!("cannot start zepa binary {:?}: {}", self.binary, e),
            code: None,
            stdout: String::new(),
            stderr: String::new(),
        })?;
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if start.elapsed() > self.timeout {
                        let _ = child.kill();
                        return Err(CliError {
                            message: format!("zepa {} timed out after {:?}", args[0], self.timeout),
                            code: None,
                            stdout: String::new(),
                            stderr: String::new(),
                        });
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => {
                    return Err(CliError {
                        message: e.to_string(),
                        code: None,
                        stdout: String::new(),
                        stderr: String::new(),
                    })
                }
            }
        };
        let mut stdout = String::new();
        let mut stderr = String::new();
        if let Some(mut out) = child.stdout.take() {
            let _ = out.read_to_string(&mut stdout);
        }
        if let Some(mut err) = child.stderr.take() {
            let _ = err.read_to_string(&mut stderr);
        }
        if stdout.len() + stderr.len() > self.max_output_bytes {
            return Err(CliError {
                message: format!(
                    "zepa {} output exceeded {} bytes",
                    args[0], self.max_output_bytes
                ),
                code: None,
                stdout: String::new(),
                stderr: String::new(),
            });
        }
        Ok(RawResult {
            code: status.code().unwrap_or(-1),
            stdout,
            stderr,
        })
    }

    pub fn check(&self, path: &str) -> Result<CheckResult, CliError> {
        let r = self.run_raw(&["check", "--json", path])?;
        if r.code == 2 {
            return Err(CliError {
                message: "zepa check usage error".into(),
                code: Some(2),
                stdout: r.stdout,
                stderr: r.stderr,
            });
        }
        let mut result = parse_check_json(&r.stdout)?;
        result.exit_code = Some(r.code);
        Ok(result)
    }

    pub fn run(&self, file: &str, args: &[&str]) -> Result<RawResult, CliError> {
        let mut all = vec!["run", file];
        all.extend_from_slice(args);
        self.run_raw(&all)
    }
    pub fn test(&self, path: &str) -> Result<RawResult, CliError> {
        self.run_raw(&["test", "--json", path])
    }
    pub fn build(&self, path: &str) -> Result<RawResult, CliError> {
        self.run_raw(&["build", "--json", path])
    }
    pub fn doctor(&self, dir: Option<&str>) -> Result<RawResult, CliError> {
        match dir {
            Some(d) => self.run_raw(&["doctor", "--json", d]),
            None => self.run_raw(&["doctor", "--json"]),
        }
    }
    pub fn lint(&self, file: &str) -> Result<RawResult, CliError> {
        self.run_raw(&["lint", "--json", file])
    }
    pub fn fmt(&self, file: &str, check: bool) -> Result<RawResult, CliError> {
        if check {
            self.run_raw(&["fmt", "--check", "--json", file])
        } else {
            self.run_raw(&["fmt", "--json", file])
        }
    }
    pub fn init(&self, name: &str) -> Result<RawResult, CliError> {
        self.run_raw(&["init", name])
    }
    pub fn add(&self, pkg: &str) -> Result<RawResult, CliError> {
        self.run_raw(&["add", pkg])
    }
    pub fn remove(&self, pkg: &str) -> Result<RawResult, CliError> {
        self.run_raw(&["remove", pkg])
    }
    pub fn clean(&self, path: &str) -> Result<RawResult, CliError> {
        self.run_raw(&["clean", path])
    }
    pub fn version(&self) -> Result<String, CliError> {
        let r = self.run_raw(&["--version"])?;
        if r.code != 0 {
            return Err(CliError {
                message: "zepa --version failed".into(),
                code: Some(r.code),
                stdout: r.stdout,
                stderr: r.stderr,
            });
        }
        Ok(r.stdout.trim().to_string())
    }
}
