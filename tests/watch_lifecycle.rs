use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct WatchProcess(Child);

impl Drop for WatchProcess {
    fn drop(&mut self) {
        if self.0.try_wait().is_ok_and(|status| status.is_none()) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

enum OutputLine {
    Stderr(String),
    Stdout(String),
}

#[cfg(unix)]
#[test]
fn unix_signal_hook_reports_sigint_as_pending() {
    let mut signals = signal_hook::iterator::Signals::new([signal_hook::consts::SIGINT]).unwrap();
    let result = unsafe { libc::kill(libc::getpid(), libc::SIGINT) };
    assert_eq!(result, 0);
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if signals.pending().next().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the signal hook must expose SIGINT to the watch loop");
}

fn spawn_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    sender: mpsc::Sender<OutputLine>,
    stdout: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            let Ok(line) = line else {
                return;
            };
            let output = if stdout {
                OutputLine::Stdout(line)
            } else {
                OutputLine::Stderr(line)
            };
            if sender.send(output).is_err() {
                return;
            }
        }
    })
}

fn send_interrupt(child: &Child) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let result = unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
        if result == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    #[cfg(windows)]
    {
        let sent = unsafe {
            windows_sys::Win32::System::Console::GenerateConsoleCtrlEvent(
                windows_sys::Win32::System::Console::CTRL_BREAK_EVENT,
                child.id(),
            )
        } != 0;
        if sent {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = child;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "watch interrupt testing is unsupported on this target",
        ))
    }
}

#[test]
fn watch_captures_interrupt_and_stops_the_running_program() {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "Tyrus Watch 東京 with spaces-{}-{suffix}",
        std::process::id()
    ));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tyrus.json"),
        r#"{"project":{"name":"watch-interrupt-test","version":"0.1.0","authors":[],"description":"watch interrupt test"},"dependencies":{}}"#,
    )
    .unwrap();
    fs::write(
        root.join("src/main.tyr"),
        r#"import { sleepAsync } from "tyrus:task";

async function main(): Promise<void> {
    console.log("watch child started");
    await sleepAsync(60000);
}
"#,
    )
    .unwrap();

    let mut command = Command::new(env!("CARGO_BIN_EXE_tyrus"));
    command
        .args(["watch", "--run", "--debounce", "50"])
        .current_dir(&root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP);
    }
    let mut child = WatchProcess(command.spawn().unwrap());
    let (sender, receiver) = mpsc::channel();
    let stderr_reader = spawn_reader(child.0.stderr.take().unwrap(), sender.clone(), false);
    let stdout_reader = spawn_reader(child.0.stdout.take().unwrap(), sender, true);

    let deadline = Instant::now() + Duration::from_secs(90);
    let mut stderr = String::new();
    let mut watcher_ready = false;
    let mut program_started = false;
    while Instant::now() < deadline && !(watcher_ready && program_started) {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(OutputLine::Stderr(line)) => {
                watcher_ready |= line.contains("[Waiting]");
                stderr.push_str(&line);
                stderr.push('\n');
            }
            Ok(OutputLine::Stdout(line)) => {
                program_started |= line.contains("watch child started");
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(status) = child.0.try_wait().unwrap() {
                    panic!("watch exited before starting its program: {status}; stderr: {stderr}");
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    assert!(
        watcher_ready,
        "watch did not start the program before the deadline; stderr: {stderr}"
    );
    assert!(
        program_started,
        "the watched program did not report that it started before the deadline; stderr: {stderr}"
    );

    send_interrupt(&child.0).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "watch did not exit after Ctrl+C; stderr: {stderr}"
        );
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(OutputLine::Stderr(line)) => {
                stderr.push_str(&line);
                stderr.push('\n');
            }
            Ok(OutputLine::Stdout(_)) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break child.0.wait().unwrap(),
        }
    };
    stderr_reader.join().unwrap();
    for line in receiver.try_iter() {
        if let OutputLine::Stderr(line) = line {
            stderr.push_str(&line);
            stderr.push('\n');
        }
    }
    stdout_reader.join().unwrap();
    assert!(
        status.success(),
        "watch exited with {status}; stderr: {stderr}"
    );
    assert!(
        !stderr.contains("[Exited]"),
        "an interrupt is not an unexpected exit: {stderr}"
    );
    assert!(
        !stderr.contains("graceful shutdown exceeded"),
        "watch had to force-terminate its child: {stderr}"
    );
    let _ = fs::remove_dir_all(root);
}

/// Runs `tyrus <action>` on a project whose program ends by itself and returns
/// the watcher's stderr up to the line after the exit report.
fn report_of_a_program_that_ends(name: &str, target: &str, action: &[&str], main: &str) -> String {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("tyrus-{name}-{}-{suffix}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tyrus.json"),
        format!(
            r#"{{"project":{{"name":"{name}","version":"0.1.0","authors":[],"description":"watch exit test","target":"{target}"}},"dependencies":{{}}}}"#
        ),
    )
    .unwrap();
    fs::write(root.join("src/main.tyr"), main).unwrap();

    let mut watcher = WatchProcess(
        Command::new(env!("CARGO_BIN_EXE_tyrus"))
            .args(action)
            .current_dir(&root)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let (sender, receiver) = mpsc::channel();
    spawn_reader(watcher.0.stderr.take().unwrap(), sender, false);

    let deadline = Instant::now() + Duration::from_secs(90);
    let mut stderr = String::new();
    let mut quiet_after_exit = None;
    while Instant::now() < deadline && quiet_after_exit.is_none_or(|end| Instant::now() < end) {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(OutputLine::Stderr(line) | OutputLine::Stdout(line)) => {
                if line.contains("[Exited]") {
                    quiet_after_exit = Some(Instant::now() + Duration::from_millis(500));
                }
                stderr.push_str(&line);
                stderr.push('\n');
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    assert!(
        watcher.0.try_wait().unwrap().is_none(),
        "the watcher must outlive its program; stderr: {stderr}"
    );
    drop(watcher);
    let _ = fs::remove_dir_all(root);
    stderr
}

/// The watcher used to print `[Waiting]` and nothing else, so an API server that
/// had already exited looked exactly like one that was running.
#[test]
fn dev_warns_when_an_api_program_exits_even_successfully() {
    let stderr = report_of_a_program_that_ends(
        "dev-dead-server",
        "api",
        &["dev"],
        "const main = (): void => {\n    print(\"done\");\n};\n",
    );
    assert!(
        stderr.contains("[Exited]   `dev-dead-server` exited with code 0"),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("warning: `dev-dead-server` is an API project"),
        "stderr: {stderr}"
    );
}

#[test]
fn watch_reports_the_exit_code_of_a_program_that_fails() {
    let stderr = report_of_a_program_that_ends(
        "watch-failing-program",
        "script",
        &["watch", "--run"],
        "const main = (): void => {\n    process.exit(3);\n};\n",
    );
    assert!(
        stderr.contains("[Exited]   `watch-failing-program` exited with code 3"),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("warning: `watch-failing-program` is not running"),
        "stderr: {stderr}"
    );
}

#[test]
fn watch_does_not_warn_when_a_script_finishes_successfully() {
    let stderr = report_of_a_program_that_ends(
        "watch-finished-script",
        "script",
        &["watch", "--run"],
        "const main = (): void => {\n    print(\"done\");\n};\n",
    );
    assert!(
        stderr.contains("[Exited]   `watch-finished-script` exited with code 0"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("warning:"), "stderr: {stderr}");
}
