//! Every project `tyrus new` generates has to build as generated.
//!
//! The scaffold tests inspect the text of the files, which let both templates
//! ship code the compiler refuses: `process.env.TYRUS_ENV` bound to a local was
//! reported as a move out of a field, and so was `request.body` in the `api`
//! controller. Building the generated project is the only check that sees that.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Tells this binary's scratch projects apart. A name built only from a
/// timestamp collided whenever two tests reached it inside the same tick, and
/// since `Drop` removes the whole directory, the loser's binary was gone by the
/// time it tried to run: `NotFound` from a build that had just succeeded. The
/// process id and this counter make the name unique by construction, and the
/// timestamp stays to keep a directory left behind by a crashed run, under a
/// process id the system later reused, from being adopted as if it were ours.
static PROJECT_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(label: &str) -> Self {
        let suffix = format!(
            "{}-{}-{}",
            std::process::id(),
            PROJECT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let root = std::env::temp_dir().join(format!(
            "Tyrus Workspace 東京 with spaces/tyrus-new-{label}-{suffix}"
        ));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn tyrus(&self, directory: &PathBuf, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tyrus"));
        command
            .args(args)
            .current_dir(directory)
            .env("XDG_CACHE_HOME", self.cache_root())
            .env("HOME", &self.root)
            .env("LOCALAPPDATA", self.root.join("AppData/Local"));
        command.output().unwrap()
    }

    fn cache_root(&self) -> PathBuf {
        if cfg!(target_os = "windows") {
            self.root.join("AppData/Local")
        } else if cfg!(target_os = "macos") {
            self.root.join("Library/Caches")
        } else {
            self.root.join(".cache")
        }
    }

    fn seed_web_icon_cache(&self) {
        let cache = self.cache_root().join("tyrus/icons/lucide-static-1.75.0");
        fs::create_dir_all(&cache).unwrap();
        let icons = [
            (
                "minus",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 12h14"/></svg>"#,
            ),
            (
                "plus",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>"#,
            ),
            (
                "screen-share",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M13 3H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h3"/></svg>"#,
            ),
        ];
        let mut entries = Vec::new();
        for (slug, svg) in icons {
            let digest = STANDARD.encode(Sha256::digest(svg.as_bytes()));
            entries.push(format!(
                "{{\"path\":\"/icons/{slug}.svg\",\"size\":{},\"type\":\"image/svg+xml\",\"integrity\":\"sha256-{digest}\"}}",
                svg.len()
            ));
            fs::write(cache.join(format!("{slug}.svg")), svg).unwrap();
        }
        let index = format!(
            "{{\"package\":\"lucide-static\",\"version\":\"1.75.0\",\"prefix\":\"/icons/\",\"files\":[{}]}}",
            entries.join(",")
        );
        fs::write(cache.join("icons-index.json"), index).unwrap();
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn assert_success(output: &Output, step: &str) {
    assert!(
        output.status.success(),
        "{step} failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn build_generated_project(target: &str) -> (Workspace, PathBuf) {
    let workspace = Workspace::new(target);
    let name = format!("generated-{target}");
    let created = workspace.tyrus(&workspace.root, &["new", &name, "--target", target]);
    assert_success(&created, "tyrus new");
    let created_stdout = String::from_utf8_lossy(&created.stdout);
    let expected_command = if target == "web" {
        "    tyrus dev\n"
    } else {
        "    tyrus run\n"
    };
    assert!(
        created_stdout.contains(expected_command),
        "{created_stdout}"
    );
    assert!(!created_stdout.contains("    tyrus test\n"));
    let config: serde_json::Value =
        serde_json::from_slice(&fs::read(workspace.root.join(&name).join("tyrus.json")).unwrap())
            .unwrap();
    assert_eq!(config["scripts"]["test"], "tyrus test");
    let project = workspace.root.join(&name);
    if target == "web" {
        workspace.seed_web_icon_cache();
    }
    let built = workspace.tyrus(&project, &["build"]);
    assert_success(&built, "tyrus build");
    let build_stdout = String::from_utf8_lossy(&built.stdout);
    let build_stderr = String::from_utf8_lossy(&built.stderr);
    assert!(!build_stdout.contains("Compiling "), "{build_stdout}");
    assert!(!build_stdout.contains("Finished →"), "{build_stdout}");
    assert!(build_stderr.contains("Compiling "), "{build_stderr}");
    assert!(build_stderr.contains("Finished →"), "{build_stderr}");
    (workspace, project)
}

#[test]
fn the_script_project_builds_and_runs_as_generated() {
    let (workspace, project) = build_generated_project("script");
    let run = workspace.tyrus(&project, &["run"]);
    assert_success(&run, "tyrus run");
    assert_eq!(
        String::from_utf8(run.stdout.clone()).unwrap(),
        "Hello World!\n"
    );
    let run_stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run_stderr.contains("Compiling "), "{run_stderr}");
    assert!(run_stderr.contains("Finished →"), "{run_stderr}");

    let binary = project
        .join("target/debug")
        .join(format!("generated-script{}", std::env::consts::EXE_SUFFIX));
    let output = Command::new(binary).current_dir(&project).output().unwrap();
    assert_success(&output, "running the generated script");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "Hello World!\n");
}

#[test]
fn debug_and_release_builds_keep_separate_artifacts() {
    let (_workspace, project) = build_generated_project("script");
    let release = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .args(["build", "--release"])
        .current_dir(&project)
        .output()
        .unwrap();
    assert_success(&release, "tyrus build --release");
    for profile in ["debug", "release"] {
        let directory = project.join("target").join(profile);
        assert!(
            directory
                .join(format!("generated-script{}", std::env::consts::EXE_SUFFIX))
                .is_file()
        );
        assert!(directory.join("generated-script.ll").is_file());
    }
}

#[test]
fn misspelled_release_flag_is_rejected() {
    let workspace = Workspace::new("unknown-build-flag");
    let output = workspace.tyrus(&workspace.root, &["build", "--realease"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown option `--realease`"));
}

#[test]
fn missing_tailwind_choice_is_rejected() {
    let workspace = Workspace::new("missing-tailwind-choice");
    let output = workspace.tyrus(
        &workspace.root,
        &["new", "web-app", "--target", "web", "--tailwind"],
    );
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("`--tailwind` requires a `true` or `false` value")
    );
    assert!(!workspace.root.join("web-app").exists());
}

#[test]
fn the_cli_project_builds_as_generated() {
    build_generated_project("cli");
}

/// Kills the generated server even when an assertion panics, so a failed run
/// never leaves a process holding the test port for whatever runs next.
struct ServerProcess(Option<Child>);

impl ServerProcess {
    fn exited(&mut self) -> Option<std::process::ExitStatus> {
        self.0
            .as_mut()
            .expect("the child is only taken at the end")
            .try_wait()
            .unwrap()
    }

    fn collect_output(&mut self) -> Output {
        let mut child = self.0.take().expect("the child is taken exactly once");
        let _ = child.kill();
        child.wait_with_output().unwrap()
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// One raw HTTP request over a plain socket: the scaffold needs no HTTP client
/// dependency to prove it answers, and `Connection: close` lets the read run
/// to the end of the response.
fn get_user(port: u16) -> Option<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream
        .write_all(b"GET /users/42 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw).ok()?;
    Some(raw)
}

#[test]
fn the_api_project_builds_as_generated() {
    let (workspace, project) = build_generated_project("api");
    let lint = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .args(["lint"])
        .current_dir(&project)
        .output()
        .unwrap();
    assert_success(&lint, "linting the generated API project");

    // Regression guard: the generated server used to exit on its own as soon
    // as `main` returned, so `tyrus new --target api` produced a project that
    // built, linted, and then served nothing. Building is not enough; the
    // binary has to stay up and answer. Only the port literal changes, to a
    // free one, so the test never collides with a server the developer is
    // running or with a parallel test.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let main_path = project.join("src/main.tyr");
    let main_source = fs::read_to_string(&main_path).unwrap();
    let main_source = main_source.replacen("(3000)", &format!("({port})"), 1);
    assert!(
        main_source.contains(&format!("({port})")),
        "the generated main.tyr no longer listens on the literal port 3000:\n{main_source}"
    );
    fs::write(&main_path, main_source).unwrap();
    let rebuilt = workspace.tyrus(&project, &["build"]);
    assert_success(&rebuilt, "rebuilding the generated API project");

    let binary = project
        .join("target/debug")
        .join(format!("generated-api{}", std::env::consts::EXE_SUFFIX));
    let child = Command::new(&binary)
        .current_dir(&project)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut server = ServerProcess(Some(child));

    let deadline = Instant::now() + Duration::from_secs(30);
    let response = loop {
        if let Some(status) = server.exited() {
            let output = server.collect_output();
            panic!(
                "the generated API server exited on its own with {status} \
                 before answering:\nstdout:\n{}\nstderr:\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        if let Some(response) = get_user(port).filter(|response| !response.is_empty()) {
            break response;
        }
        assert!(
            Instant::now() < deadline,
            "the generated API server never answered on port {port}"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    let status = response
        .split_whitespace()
        .nth(1)
        .expect("the response has a status line");
    assert_eq!(status, "200", "unexpected response:\n{response}");
    assert!(
        response.contains("Ada Lovelace"),
        "unexpected response body:\n{response}"
    );

    // A second instance cannot bind the same port. It must fail with a status
    // a supervisor can act on, not print the error and report success.
    let conflicting = Command::new(&binary)
        .current_dir(&project)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&conflicting.stderr);
    assert_eq!(conflicting.status.code(), Some(1), "stderr: {stderr}");
    assert!(stderr.contains("ERR_HTTP_LISTEN"), "stderr: {stderr}");
}

#[test]
fn the_web_project_generates_the_starter_and_builds() {
    let (workspace, project) = build_generated_project("web");
    let formatted = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .args(["fmt", "--check"])
        .current_dir(&project)
        .output()
        .unwrap();
    assert_success(&formatted, "checking generated web source formatting");
    let config: serde_json::Value =
        serde_json::from_slice(&fs::read(project.join("tyrus.json")).unwrap()).unwrap();
    assert_eq!(config["project"]["target"], "web");
    assert_eq!(config["css"]["tailwind"], false);
    let env = fs::read_to_string(project.join(".env")).unwrap();
    assert!(!env.contains("\nTYRUS_ENV="));
    assert!(env.contains("TYRUS_PUBLIC_TYRUS_ENV=development"));
    assert_eq!(env.matches("TYRUS_PUBLIC_TYRUS_ENV=").count(), 1);
    assert!(
        fs::read_to_string(project.join(".gitignore"))
            .unwrap()
            .lines()
            .any(|line| line == "dist/")
    );
    assert!(project.join("public/tyrus-logo.png").is_file());
    assert!(project.join("public/favicon.png").is_file());
    assert!(!project.join("licenses").exists());
    assert!(project.join("dist/index.html").is_file());
    assert!(project.join("dist/app.css").is_file());
    assert!(project.join("target/web/app.css").is_file());
    let app = fs::read_to_string(project.join("src/main.tyr")).unwrap();
    let home_brand = fs::read_to_string(project.join("src/components/HomeBrand.tyr")).unwrap();
    let docs_card = fs::read_to_string(project.join("src/components/DocsCard.tyr")).unwrap();
    let counter_component =
        fs::read_to_string(project.join("src/components/CounterCard.tyr")).unwrap();
    let html = fs::read_to_string(project.join("index.html")).unwrap();
    assert!(app.contains("import { CounterCard } from \"#/components/CounterCard\";"));
    assert!(app.contains("import { DocsCard } from \"#/components/DocsCard\";"));
    assert!(app.contains("import { HomeBrand } from \"#/components/HomeBrand\";"));
    assert!(!project.join("src/counter.tyr").exists());
    assert!(home_brand.contains("width=\"120\"\n"));
    assert!(home_brand.contains("height=\"120\"\n"));
    assert!(home_brand.contains("class=\"hero-title\""));
    assert!(home_brand.contains("class=\"environment-pill\""));
    assert!(home_brand.contains("process.env.TYRUS_PUBLIC_TYRUS_ENV"));
    assert!(docs_card.contains("https://tyruslang.org/modules/web/"));
    assert!(!project.join("src/pages").exists());
    assert!(html.contains("./public/favicon.png"));
    let dist_html = fs::read_to_string(project.join("dist/index.html")).unwrap();
    assert!(dist_html.contains("href=\"./app.css\""));
    let dist_css = fs::read_to_string(project.join("dist/app.css")).unwrap();
    let dist_app = fs::read_to_string(project.join("dist/app.js")).unwrap();
    assert!(counter_component.matches("size=\"32\"").count() == 2);
    assert!(dist_css.contains("var(--bg-color)"));
    assert!(dist_css.contains(".counter-card"));
    assert!(dist_css.contains(".docs-card"));
    assert!(dist_app.contains("M5 12h14"));
    assert!(dist_app.contains("M12 5v14"));
    let dev_css = fs::read_to_string(project.join("target/web/app.css")).unwrap();
    assert!(dev_css.contains("var(--bg-color)"));
    assert!(dev_css.contains(".counter-card"));
    let stylesheet = fs::read_to_string(project.join("style.css")).unwrap();
    assert!(stylesheet.contains(":root {\n"));
    assert!(stylesheet.contains("--card-bg: rgba(16, 29, 49, 0.82);"));
    assert!(stylesheet.contains("#app {\n"));
    assert!(stylesheet.contains(".app-root {\n"));
    assert!(stylesheet.contains("radial-gradient"));
    assert!(stylesheet.contains(".content-grid"));
    assert!(stylesheet.contains("@media (max-width: 780px)"));
    assert!(stylesheet.contains("@media (max-width: 780px) and (max-height: 720px)"));
    assert!(stylesheet.contains("grid-template-columns: minmax(0, 1fr) minmax(0, 0.9fr);"));
    assert!(stylesheet.contains("min-height: 100svh;"));
    assert!(!stylesheet.contains(".counter-card"));
    assert!(!stylesheet.contains(".docs-card"));
    assert!(!project.join("src/main.css").exists());
    assert!(!project.join("src/components/counter.tyr").exists());
    assert!(!project.join("src/pages/home.css").exists());
    assert!(project.join("src/components/CounterCard.css").is_file());
    assert!(project.join("src/components/HomeBrand.css").is_file());
    assert!(project.join("src/components/DocsCard.css").is_file());
    let counter_styles =
        fs::read_to_string(project.join("src/components/CounterCard.css")).unwrap();
    let docs_styles = fs::read_to_string(project.join("src/components/DocsCard.css")).unwrap();
    assert!(!counter_styles.contains(".counter-live"));
    assert!(counter_styles.contains("focus-visible"));
    assert!(counter_styles.contains("align-items: center;"));
    assert!(counter_styles.contains("justify-content: center;"));
    assert!(docs_styles.contains(".docs-card-arrow"));
    assert!(docs_styles.contains("width: 100%;"));
    assert!(docs_styles.contains("min-height: 54px;"));
    assert!(counter_component.contains("count++"));
    assert!(counter_component.contains("count--"));
    assert!(counter_component.contains("setCount(0)"));
    assert!(counter_component.contains("Signal counter"));
    assert!(!counter_component.contains("Live"));
    assert!(counter_component.contains("aria-label=\"Current count\""));
    assert!(counter_component.contains("import { Minus, Plus } from \"tyrus:icons/lucide\";"));
    assert!(counter_component.contains("<Minus size=\"32\" />"));
    assert!(counter_component.contains("<Plus size=\"32\" />"));
    assert!(app.contains("class=\"content-grid\""));
    assert!(app.contains("class=\"app-footer\""));
    assert!(!app.contains("VNode"));
    assert!(!counter_component.contains("VNode"));

    let icon_usage = counter_component
        .replace(
            "import { Minus, Plus } from \"tyrus:icons/lucide\";",
            "import { Minus, Plus, ScreenShare } from \"tyrus:icons/lucide\";",
        )
        .replace(
            "<Plus size=\"32\" />",
            "<Plus size=\"48\" /><ScreenShare size=\"32\" color=\"tomato\" strokeWidth={3} class=\"screen-share\" ariaLabel=\"Share screen\" />",
        );
    fs::write(project.join("src/components/CounterCard.tyr"), &icon_usage).unwrap();
    assert!(icon_usage.contains("<Plus size=\"48\" />"));
    assert!(icon_usage.contains("strokeWidth={3}"));
    assert!(icon_usage.contains("ariaLabel=\"Share screen\""));
    let rebuilt = workspace.tyrus(&project, &["build"]);
    assert_success(
        &rebuilt,
        "building web project with a sized ScreenShare icon",
    );
    let rebuilt_app = fs::read_to_string(project.join("dist/app.js")).unwrap();
    assert!(rebuilt_app.contains("M13 3H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h3"));
}
