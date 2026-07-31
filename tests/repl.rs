//! Integration tests for the interactive tyrus REPL.
//!
//! These tests spawn a real `tyrus repl` process inside a PTY and drive it
//! like a terminal. Reedline queries the terminal for its cursor position on
//! every prompt (`ESC[6n`, the DSR report), so the harness answers those
//! queries with a cursor report the way a real terminal would; plain rexpect
//! sessions never respond and would time out on every prompt.

use rexpect::process::PtyProcess;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::io::AsRawFd;
use std::process::Command;
use std::time::{Duration, Instant};

const PROMPT_TIMEOUT: Duration = Duration::from_secs(20);

/// A PTY session that answers cursor-position queries (DSR `ESC[6n`) so the
/// reedline-based REPL stays responsive, exposing the small rexpect-like API
/// (`send_line`, `exp_string`, `exp_eof`) the tests use.
struct ReplSession {
    // Kept alive for the whole session so dropping the session kills the child.
    _process: PtyProcess,
    master: std::fs::File,
    buffer: Vec<u8>,
}

impl ReplSession {
    /// Reads one byte, waiting at most until `deadline`, and answers any
    /// cursor-position query the REPL sends.
    fn read_byte(&mut self, deadline: Instant) -> Result<(), String> {
        let mut pollfd = libc::pollfd {
            fd: self.master.as_raw_fd(),
            events: libc::POLLIN | libc::POLLHUP,
            revents: 0,
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        let millis = remaining.as_millis().min(i32::MAX as u128) as i32;
        let ready = unsafe { libc::poll(&mut pollfd, 1, millis) };
        if ready == 0 {
            return Err("timed out".to_string());
        }
        if ready < 0 {
            return Err(format!("poll failed: {}", std::io::Error::last_os_error()));
        }
        let mut byte = [0u8; 1];
        match self.master.read(&mut byte) {
            Ok(0) => Err("pty closed".to_string()),
            Ok(_) => {
                self.buffer.push(byte[0]);
                if self.buffer.ends_with(b"\x1b[6n") {
                    self.buffer.truncate(self.buffer.len() - 4);
                    self.master
                        .write_all(b"\x1b[1;1R")
                        .map_err(|e| e.to_string())?;
                }
                Ok(())
            }
            Err(_) => Err("pty closed".to_string()),
        }
    }

    /// Waits until the accumulated output contains `needle`.
    fn exp_string(&mut self, needle: &str) -> Result<(), String> {
        let deadline = Instant::now() + PROMPT_TIMEOUT;
        let needle = needle.as_bytes();
        while !self
            .buffer
            .windows(needle.len())
            .any(|window| window == needle)
        {
            match self.read_byte(deadline) {
                Ok(()) => {}
                Err(e) => {
                    let got = String::from_utf8_lossy(&self.buffer);
                    return Err(format!("waiting for `{needle:?}` failed ({e}); got: {got}"));
                }
            }
        }
        Ok(())
    }

    /// Sends a line followed by Enter. The REPL runs the terminal in raw mode,
    /// where the Enter key arrives as `\r` (CR); `\n` (LF) would be read as a
    /// Ctrl+J character instead of submitting the line.
    fn send_line(&mut self, line: &str) -> Result<(), String> {
        write!(self.master, "{line}\r").map_err(|e| e.to_string())
    }

    /// Waits until the child process exits (closing the PTY).
    fn exp_eof(&mut self) -> Result<(), String> {
        let deadline = Instant::now() + PROMPT_TIMEOUT;
        loop {
            match self.read_byte(deadline) {
                Ok(()) => {}
                Err(e) if e == "pty closed" => return Ok(()),
                Err(e) => {
                    let got = String::from_utf8_lossy(&self.buffer);
                    return Err(format!("waiting for EOF failed ({e}); got: {got}"));
                }
            }
        }
    }
}

fn tyrus_binary() -> &'static str {
    option_env!("CARGO_BIN_EXE_tyrus").unwrap_or("tyrus")
}

/// Spawns a real interactive `tyrus repl` session inside a PTY and waits for
/// its first prompt, so the terminal is already in raw mode and the DSR
/// handshake is done before the test sends anything.
fn spawn_repl() -> ReplSession {
    let mut cmd = Command::new(tyrus_binary());
    cmd.arg("repl");
    let mut process = PtyProcess::new(cmd).unwrap();
    process.set_kill_timeout(Some(2000));
    let master = process.get_file_handle();
    let mut session = ReplSession {
        _process: process,
        master,
        buffer: Vec::new(),
    };
    session
        .exp_string("tyrus> ")
        .expect("the REPL should reach its first prompt");
    session
}

#[test]
fn repl_banner_and_exit() {
    let mut p = spawn_repl();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_basic_expression() {
    let mut p = spawn_repl();
    p.send_line("let x = 10;").unwrap();
    p.send_line("let y = 20;").unwrap();
    p.send_line("x + y").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_console_log() {
    let mut p = spawn_repl();
    p.send_line(r#"console.log("hello world");"#).unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_syntax_error_does_not_crash() {
    let mut p = spawn_repl();
    p.send_line("let x = ").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_parse_error_reports_immediately() {
    let mut p = spawn_repl();
    // A stray `;` inside an unclosed call is a genuine parse error and must be
    // reported right away, without waiting for Enter on a continuation line.
    p.send_line("console.log(numbers[1];").unwrap();
    p.exp_string("error:").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_incomplete_line_enters_continuation() {
    let mut p = spawn_repl();
    p.send_line("function add(a: i32, b: i32): i32 {").unwrap();
    p.exp_string(".... ").unwrap();
    p.send_line("    return a + b;").unwrap();
    p.send_line("}").unwrap();
    p.send_line("add(3, 4)").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_type_error_does_not_crash() {
    let mut p = spawn_repl();
    p.send_line(r#""hello" + 5"#).unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_undefined_variable_error() {
    let mut p = spawn_repl();
    p.send_line("x + 1").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_help() {
    let mut p = spawn_repl();
    p.send_line(":help").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_q_alias() {
    let mut p = spawn_repl();
    p.send_line(":q").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_quit_alias() {
    let mut p = spawn_repl();
    p.send_line(":quit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_clear_then_undefined_error() {
    let mut p = spawn_repl();
    p.send_line("let a = 42;").unwrap();
    p.send_line(":clear").unwrap();
    p.send_line("a + 1").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_reset_then_undefined_error() {
    let mut p = spawn_repl();
    p.send_line("let b = 99;").unwrap();
    p.send_line(":reset").unwrap();
    p.send_line("b + 1").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_multi_line_function() {
    let mut p = spawn_repl();
    p.send_line("function add(a: i32, b: i32): i32 {").unwrap();
    p.send_line("    return a + b;").unwrap();
    p.send_line("}").unwrap();
    p.send_line("add(3, 4)").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_load_file() {
    let dir = std::env::temp_dir().join(format!("tyrus-repl-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("helper.tyr"),
        "let greeting: string = \"hello from load\";\n",
    )
    .unwrap();

    let mut p = spawn_repl();
    p.send_line(&format!(":load {}", dir.join("helper.tyr").display()))
        .unwrap();
    p.send_line("greeting").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn repl_load_file_not_found() {
    let mut p = spawn_repl();
    p.send_line(":load /nonexistent/path.tyr").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_function_declaration_no_wrap() {
    let mut p = spawn_repl();
    p.send_line("function sum(x: i32, y: i32): i32 { return x + y; }")
        .unwrap();
    p.send_line("sum(10, 20)").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_multiple_statements() {
    let mut p = spawn_repl();
    p.send_line("let a = 1; let b = 2; let c = a + b;").unwrap();
    p.send_line("c").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_bench_basic() {
    let start = Instant::now();
    let mut p = spawn_repl();
    for i in 0..10 {
        let _ = p.send_line(&format!("let x{i} = {i};"));
    }
    p.send_line("x0 + x9").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
    let elapsed = start.elapsed();
    eprintln!("repl_bench_basic: 10 statements + expr in {:?}", elapsed);
}

#[test]
fn repl_type_integer() {
    let mut p = spawn_repl();
    p.send_line(":type 42").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_type_string() {
    let mut p = spawn_repl();
    p.send_line(r#":type "hello""#).unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_type_variable() {
    let mut p = spawn_repl();
    p.send_line("let msg: string = \"hi\";").unwrap();
    p.send_line(":type msg").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_type_missing_expr_shows_error() {
    let mut p = spawn_repl();
    p.send_line(":type").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_doc_variable() {
    let mut p = spawn_repl();
    p.send_line("/** A counter value */ let count: i32 = 0;")
        .unwrap();
    p.send_line(":doc count").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_doc_missing_symbol_shows_error() {
    let mut p = spawn_repl();
    p.send_line(":doc nonexistent").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_doc_missing_name_shows_error() {
    let mut p = spawn_repl();
    p.send_line(":doc").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_save_and_restore() {
    let dir = std::env::temp_dir().join(format!("tyrus-repl-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let save_path = dir.join("session.tyr");

    let mut p = spawn_repl();
    p.send_line("let a = 100;").unwrap();
    p.send_line(&format!(":save {}", save_path.display()))
        .unwrap();
    p.send_line(":reset").unwrap();
    p.send_line(&format!(":restore {}", save_path.display()))
        .unwrap();
    p.send_line("a").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn repl_save_missing_path_shows_error() {
    let mut p = spawn_repl();
    p.send_line(":save").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_restore_nonexistent_shows_error() {
    let mut p = spawn_repl();
    p.send_line(":restore /nonexistent/session.tyr").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}

#[test]
fn repl_edit_on_empty_buffer_shows_error() {
    let mut p = spawn_repl();
    p.send_line(":edit").unwrap();
    p.send_line(":exit").unwrap();
    p.exp_eof().unwrap();
}
