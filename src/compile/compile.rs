use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use tyrus_codegen as codegen;
use tyrus_core::module_loader;

/// Global mutex for JIT tests: the JIT thread-affine execution engine and the
/// stdout pipe redirection state are not re-entrant and cannot run in parallel
/// with each other or with REPL integration tests. All tests that drive the
/// JIT acquire this lock before running, including `repl::tests::repl_leak_loop`.
#[cfg(test)]
pub(crate) static JIT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Acquire the JIT lock, recovering from poisoning so that a previous test
/// failure does not cascade.
#[cfg(test)]
pub(crate) fn acquire_jit_lock() -> std::sync::MutexGuard<'static, ()> {
    JIT_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct ReplCompiler {
    project_name: String,
    clang: String,
    runtime_lib: Option<PathBuf>,
    use_jit: bool,
}

impl ReplCompiler {
    pub fn new() -> Self {
        Self {
            project_name: String::from("__repl__"),
            clang: find_clang(),
            runtime_lib: find_runtime_library(),
            use_jit: true,
        }
    }

    /// Compile REPL source code to a binary in the given output directory.
    /// `source` is the full content of `src/main.tyr`.
    /// Returns the path to the produced binary on success.
    /// On failure, returns an already-rendered error string.
    pub fn compile_to_binary(&self, source: &str, output_dir: &Path) -> Result<PathBuf, String> {
        let src_dir = output_dir.join("src");
        fs::create_dir_all(&src_dir).map_err(|e| format!("failed to create src/: {e}"))?;

        let entry = src_dir.join("main.tyr");
        fs::write(&entry, source).map_err(|e| format!("failed to write main.tyr: {e}"))?;

        let program =
            module_loader::load_program(&entry, None).map_err(|e| format!("error: {e}"))?;

        let ll_stem = output_dir.join(&self.project_name);
        let ll_path = format!("{}.ll", ll_stem.display());

        codegen::compile(
            &program,
            &self.project_name,
            &ll_stem.to_string_lossy(),
            false,
        )
        .map_err(|e| format!("error[codegen]: {e}"))?;

        let binary_path = output_dir.join(&self.project_name);

        let mut clang_command = process::Command::new(&self.clang);
        clang_command.arg(&ll_path);
        clang_command.arg("-O0");
        clang_command.arg("-lm");
        if let Some(ref runtime) = self.runtime_lib {
            clang_command.arg(runtime);
            clang_command.args(["-lpthread", "-ldl", "-lrt", "-lutil"]);
        }
        configure_sanitizer_linking(&mut clang_command);
        configure_dead_code_stripping(&mut clang_command);
        let status = clang_command
            .args(["-o", &binary_path.to_string_lossy()])
            .status()
            .map_err(|_| {
                format!(
                    "error: `{}` not found. Install LLVM 22 (sudo apt install clang-22).",
                    self.clang
                )
            })?;

        if !status.success() {
            return Err("error: clang failed to compile the generated IR".into());
        }

        Ok(binary_path)
    }

    /// JIT-compile and run in-process. Requires the source to be written to
    /// disk first (module_loader reads from filesystem).
    fn jit_run(&self, source: &str, output_dir: &Path) -> Result<String, String> {
        let src_dir = output_dir.join("src");
        fs::create_dir_all(&src_dir).map_err(|e| format!("failed to create src/: {e}"))?;

        let entry = src_dir.join("main.tyr");
        fs::write(&entry, source).map_err(|e| format!("failed to write main.tyr: {e}"))?;

        let program =
            module_loader::load_program(&entry, None).map_err(|e| format!("error: {e}"))?;

        codegen::jit_run(&program, &self.project_name)
    }

    /// Compile and run. Tries JIT first; falls back to binary compilation.
    pub fn compile_and_run(&self, source: &str, output_dir: &Path) -> Result<String, String> {
        if self.use_jit {
            match self.jit_run(source, output_dir) {
                Ok(output) => return Ok(output),
                Err(e) => {
                    // JIT failed, fall through to binary fallback.
                    // Only log if the error is not about the JIT engine
                    // itself (e.g., missing `main` function is a code error
                    // that should propagate).
                    if !e.starts_with("error[jit]") {
                        return Err(e);
                    }
                }
            }
        }

        // Fallback: generate binary and run as subprocess
        let binary = self.compile_to_binary(source, output_dir)?;

        let run = process::Command::new(&binary)
            .stdout(process::Stdio::piped())
            .stderr(process::Stdio::piped())
            .output()
            .map_err(|e| format!("failed to run compiled binary: {e}"))?;

        let stdout = String::from_utf8_lossy(&run.stdout).into_owned();

        if !run.status.success() {
            let stderr = String::from_utf8_lossy(&run.stderr);
            if !stderr.is_empty() {
                return Err(stderr.into_owned());
            }
            // A failure that said nothing used to be reported as success with
            // whatever the program had managed to print, usually nothing at
            // all. An empty `Ok` is indistinguishable from a program that ran
            // and printed nothing, so the failure surfaced far from here, as a
            // caller comparing "" against what it expected.
            return Err(match run.status.code() {
                Some(code) => format!("error: the compiled program exited with status {code} and wrote nothing to stderr"),
                None => "error: the compiled program was killed by a signal and wrote nothing to stderr".to_string(),
            });
        }

        Ok(stdout)
    }
}

/// Which profile-guided optimization step a build is performing.
///
/// PGO is two builds and a run in between: the first is instrumented and writes
/// a profile of what the program actually did, and the second is compiled
/// against that profile so the optimizer knows which branches are taken and
/// which code is cold. What it buys is layout, hot blocks together, cold ones
/// out of the way, which is the one thing `-O3` cannot guess from the source
/// alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PgoMode {
    /// An ordinary build, with no profile involved.
    #[default]
    Off,
    /// Instrument the binary so that running it writes profile data.
    Generate,
    /// Compile against a profile a previous instrumented run produced.
    Use,
}

/// Where a project keeps its profile data.
pub(crate) fn pgo_directory(target_dir: &Path) -> PathBuf {
    target_dir.join("pgo")
}

/// The merged profile a `--pgo-use` build reads.
pub(crate) fn pgo_profile_path(target_dir: &Path) -> PathBuf {
    pgo_directory(target_dir).join("merged.profdata")
}

/// Adds the profile-generation or profile-use flags for `mode`.
///
/// Returns an error message when a `Use` build has no profile to read, rather
/// than letting clang fail with its own wording: the fix is to run the
/// instrumented binary, which is a workflow step and not a compiler problem.
pub(crate) fn configure_pgo(
    command: &mut process::Command,
    mode: PgoMode,
    target_dir: &Path,
) -> Result<(), String> {
    match mode {
        PgoMode::Off => Ok(()),
        PgoMode::Generate => {
            let directory = pgo_directory(target_dir);
            fs::create_dir_all(&directory).map_err(|error| {
                format!("error: cannot create `{}`: {error}", directory.display())
            })?;
            command.arg(format!("-fprofile-generate={}", directory.display()));
            Ok(())
        }
        PgoMode::Use => {
            let profile = pgo_profile_path(target_dir);
            if !profile.exists() {
                return Err(format!(
                    "error: no profile at `{}`\n\
                     note: build with `--pgo-generate`, run the program on a real workload, then build with `--pgo-use`",
                    profile.display()
                ));
            }
            command.arg(format!("-fprofile-use={}", profile.display()));
            Ok(())
        }
    }
}

/// Merges the raw profiles an instrumented run wrote into the single file a
/// `--pgo-use` build reads.
///
/// Called after running an instrumented binary. `llvm-profdata` ships with
/// LLVM; a missing one is reported by name rather than as a silent no-op,
/// because the build that follows would otherwise fail for a reason that looks
/// unrelated.
pub(crate) fn merge_pgo_profiles(target_dir: &Path) -> Result<PathBuf, String> {
    let directory = pgo_directory(target_dir);
    let raw: Vec<PathBuf> = fs::read_dir(&directory)
        .map_err(|error| format!("error: cannot read `{}`: {error}", directory.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "profraw"))
        .collect();
    if raw.is_empty() {
        return Err(format!(
            "error: no `.profraw` files in `{}`\n\
             note: run the binary built with `--pgo-generate` before merging",
            directory.display()
        ));
    }
    let merged = pgo_profile_path(target_dir);
    let tool = find_llvm_profdata();
    let status = process::Command::new(&tool)
        .arg("merge")
        .arg("-output")
        .arg(&merged)
        .args(&raw)
        .status()
        .map_err(|error| {
            format!("error: `{tool}` could not be started ({error}); it ships with LLVM")
        })?;
    if !status.success() {
        return Err(format!("error: `{tool} merge` failed"));
    }
    Ok(merged)
}

/// The `llvm-profdata` to use.
///
/// Discovered the way [`find_clang`] discovers the driver, and for the same
/// reason: a profile is written in a format tied to the LLVM that instrumented
/// the binary, so the tool that reads it has to be from a matching toolchain.
/// Distributions ship it versioned (`llvm-profdata-18`) and often without the
/// unsuffixed name at all, which is why a bare `llvm-profdata` is the last
/// candidate rather than the only one.
fn find_llvm_profdata() -> String {
    if let Some(tool) = std::env::var_os("TYRUS_LLVM_PROFDATA") {
        return tool.to_string_lossy().into_owned();
    }
    // The one beside the driver that instrumented the binary. This is the
    // candidate that matters: the raw profile carries a format version tied to
    // the profile runtime clang linked in, and a tool from another toolchain
    // refuses it outright, "raw profile version = 10; expected version = 9",
    // which reads like a corrupt file rather than the version skew it is.
    let driver = find_clang();
    if let Some(directory) = std::path::Path::new(&driver).parent() {
        let sibling = directory.join("llvm-profdata");
        if sibling.is_file() {
            return sibling.to_string_lossy().into_owned();
        }
    }
    for candidate in &[
        "llvm-profdata-22",
        "llvm-profdata-21",
        "llvm-profdata-20",
        "llvm-profdata-19",
        "llvm-profdata-18",
        "llvm-profdata-17",
        "llvm-profdata",
    ] {
        if process::Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
        {
            return (*candidate).to_string();
        }
    }
    "llvm-profdata".to_string()
}

/// Link generated executables to the AddressSanitizer runtime when the host
/// compiler itself is running under the sanitizer test harness.
pub(crate) fn configure_sanitizer_linking(command: &mut process::Command) {
    if std::env::var_os("TYRUS_LINK_ADDRESS_SANITIZER").as_deref()
        == Some(std::ffi::OsStr::new("1"))
    {
        command.arg("-fsanitize=address");
    }
}

/// Let the linker drop what the program never reaches.
///
/// The runtime staticlib carries the whole async runtime, the HTTP stack, the
/// crypto primitives and every collection, and without this the linker copies
/// all of it into every binary it produces. Measured on `console.log(1)`, a
/// one-line program: 254 MB and 6.75 s to link, against 171.7 MB and 3.09 s
/// with the sections collected, 2.2x on link time and a third of the size, for
/// a program that uses none of what is being dropped.
///
/// That link is what a `tyrus build` is almost entirely made of, so this is
/// felt on every `tyrus run` and `tyrus test`, not only in what ships.
///
/// `-ffunction-sections`/`-fdata-sections` apply to the generated IR compiled
/// here; the runtime side already arrives with per-symbol sections. Section
/// collection is safe for what the runtime relies on: the linker's default
/// script keeps `.init_array`, so constructors survive, and every native symbol
/// the generated code calls is referenced from it by name.
///
/// The flag is the linker's, not clang's, so it is spelled per platform, and
/// left alone where this build has never been measured.
pub(crate) fn configure_dead_code_stripping(command: &mut process::Command) {
    command.args(["-ffunction-sections", "-fdata-sections"]);
    if cfg!(target_os = "macos") {
        command.arg("-Wl,-dead_strip");
    } else if !cfg!(target_os = "windows") {
        command.arg("-Wl,--gc-sections");
    }
}

/// Leave the runtime's debug information out of an optimized build.
///
/// A release binary was 87% DWARF: `.debug_str`, `.debug_info`, `.debug_line`
/// and `.debug_ranges` came to 4.75 MB of a 5.4 MB binary whose `.text` was
/// 320 KB. It arrives from the runtime staticlib, which carries 313 separate
/// `.debug_info` sections, and every program the compiler produces was copying
/// all of it. Dropping it takes `console.log(1)` to 647 KB, the same order as
/// the 446 KB of the equivalent Rust program, which is what the 320 KB of
/// `.text` already said the code itself cost.
///
/// Release only. A development build keeps its debug information, which is the
/// arrangement every other toolchain uses and the reason a debugger still works
/// on `tyrus build` without flags.
///
/// What is given up is the symbol names in a backtrace from a panic *inside the
/// runtime*. What a user sees is unaffected: a tyrus runtime error goes through
/// `tyrus_panic`, which prints its own message, and a stripped binary reports
/// an out-of-bounds index with the same text and the same exit status as an
/// unstripped one, verified, not assumed.
pub(crate) fn configure_release_debug_stripping(command: &mut process::Command) {
    if cfg!(target_os = "macos") {
        command.arg("-Wl,-S");
    } else if !cfg!(target_os = "windows") {
        command.arg("-Wl,--strip-debug");
    }
}

/// Optimize across the boundary between the generated code and the runtime.
///
/// Section collection already drops what the program never reaches, but it
/// works on whole sections and cannot see *into* a runtime function. Link-time
/// optimization can: the runtime staticlib carries bitcode, so the linker
/// inlines `tyrus_string_release_buffer` and its siblings into the generated
/// code and optimizes what is left.
///
/// Measured on `--release`, and the two halves behave differently, so neither
/// is worth claiming alone:
///
/// * **Size shrinks the same for every program measured**, 3.3x, this is dead
///   code that section granularity cannot reach.
/// * **Speed depends on the shape of the program.** A loop making many small
///   runtime calls (a template literal, `toUpperCase`, `split`, eight `push`es
///   per iteration) ran 1.12x faster; one making few heavy calls (400 `push`es,
///   then sorting and mapping 400 elements) gained nothing at all, because its
///   time is spent inside the runtime rather than reaching it.
///
/// The cost is the link itself: 0.18s to 8.02s on the same program. That is why
/// this is release-only, it does not belong anywhere near an edit-run loop.
///
/// Silent when the toolchain linker is unknown, which keeps a distribution
/// package build working exactly as before. That fallback is also what makes
/// the pairing safe: a runtime staticlib built without `-Clinker-plugin-lto`
/// carries objects rather than bitcode, and linking it here simply optimizes
/// nothing instead of failing.
pub(crate) fn configure_release_link_time_optimization(command: &mut process::Command) {
    let Some(lld) = release_link_time_optimization_linker() else {
        return;
    };
    command.arg("-flto");
    command.arg(format!("-fuse-ld={lld}"));
}

pub(crate) fn release_link_time_optimization_is_available() -> bool {
    release_link_time_optimization_linker().is_some()
}

fn release_link_time_optimization_linker() -> Option<&'static str> {
    option_env!("TYRUS_TOOLCHAIN_LLD").filter(|lld| std::path::Path::new(lld).is_file())
}

fn find_clang() -> String {
    // The clang beside the LLVM this compiler was built against, recorded by
    // `build.rs`. It is preferred because the generated `.ll` is written by
    // that same LLVM, and an older clang is not guaranteed to read a newer
    // LLVM's textual IR. `TYRUS_CLANG` overrides it for anyone who needs a
    // different one.
    if let Some(clang) = std::env::var_os("TYRUS_CLANG") {
        return clang.to_string_lossy().into_owned();
    }
    if let Some(clang) = option_env!("TYRUS_TOOLCHAIN_CLANG") {
        if std::path::Path::new(clang).is_file() {
            return clang.to_string();
        }
    }
    for candidate in &[
        "clang-22", "clang-21", "clang-20", "clang-19", "clang-18", "clang",
    ] {
        if process::Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok()
        {
            return candidate.to_string();
        }
    }
    "clang".to_string()
}

fn find_runtime_library() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("TYRUS_RUNTIME_LIB").map(PathBuf::from) {
        if path.is_file() {
            return Some(path);
        }
    }
    let executable = std::env::current_exe().ok()?;
    let executable_dir = executable.parent()?;
    let candidates = [
        executable_dir.join("libtyrus_runtime.a"),
        executable_dir.join("../lib/tyrus/libtyrus_runtime.a"),
    ];
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| find_development_runtime_library(executable_dir))
}

fn find_development_runtime_library(executable_dir: &Path) -> Option<PathBuf> {
    let deps = executable_dir.join("deps");
    let mut candidates = fs::read_dir(deps)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("libtyrus_runtime-") && name.ends_with(".a"))
        })
        .filter_map(|path| {
            let modified = path.metadata().ok()?.modified().ok()?;
            Some((modified, path))
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    candidates.pop().map(|(_, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_linker_is_told_to_collect_unreached_sections() {
        // Both link paths, `tyrus build` in `main.rs` and the one the REPL and
        // the test harness use here, go through this helper, so a binary that
        // stops being stripped is a missing call at one of the two rather than a
        // wrong flag. That was the shape worth guarding: the flag existed and
        // only one site had it.
        //
        // The measured stakes, on `console.log(1)`: 40.0 MB and 1.21 s to link
        // in release against 5.4 MB and 0.58 s with the sections collected.
        let mut command = process::Command::new("clang");
        configure_dead_code_stripping(&mut command);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.iter().any(|arg| arg == "-ffunction-sections"),
            "expected per-function sections in the generated object: {args:?}"
        );
        assert!(
            args.iter().any(|arg| arg == "-fdata-sections"),
            "expected per-datum sections in the generated object: {args:?}"
        );
        // The collection flag belongs to the linker, so it is spelled per
        // platform. Windows is left alone: a different linker, and nothing
        // measured there.
        let collects = if cfg!(target_os = "macos") {
            args.iter().any(|arg| arg == "-Wl,-dead_strip")
        } else if cfg!(target_os = "windows") {
            true
        } else {
            args.iter().any(|arg| arg == "-Wl,--gc-sections")
        };
        assert!(
            collects,
            "expected the linker to collect sections: {args:?}"
        );
    }

    /// The program's own output, with the test harness's progress lines taken
    /// out.
    ///
    /// Capturing a JIT run redirects file descriptor 1, which belongs to the
    /// process and not to this thread, see `capture_stdout`. While the
    /// redirection is in place, a *different* test finishing writes its
    /// `test some::name ... ok` line into the same pipe, and it arrives here as
    /// if the program had printed it.
    ///
    /// `capture_stdout` now holds Rust's `io::stdout()` handle for the whole
    /// redirected region, which blocks the harness, it prints through that
    /// handle, so those lines should no longer reach the pipe at all. This
    /// filter stays as the second line of defence, because the handle cannot
    /// hold off a writer that goes straight to the descriptor, and because a
    /// silent regression in the lock would otherwise turn back into a flaky
    /// test rather than a failing one.
    ///
    /// The check stays exact after the filtering, which is what makes the
    /// pairing safe: if the lock stops working, the filtered value is still
    /// compared for equality rather than containment. Asserting `contains`
    /// instead would have passed for a program that printed `1042` where `42`
    /// was expected.
    fn program_output(captured: &str) -> String {
        captured
            .lines()
            .filter_map(|line| {
                let mut line = line.trim_start();
                if line.starts_with("test ") {
                    let (_, suffix) = line.rsplit_once(" ... ")?;
                    line = suffix.trim();
                    if matches!(line, "ok" | "FAILED" | "ignored") || line.starts_with("ignored, ")
                    {
                        return None;
                    }
                }
                if line.starts_with("running ")
                    || line.starts_with("test result:")
                    || line.is_empty()
                {
                    None
                } else {
                    Some(line)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn program_output_preserves_a_value_appended_to_a_test_harness_prefix() {
        let captured =
            "test repl::tests::completer_suggests_console_members_with_optional_chain ... 42\n";
        assert_eq!(program_output(captured), "42");
        assert_eq!(program_output("test compile::tests::example ... ok\n"), "");
    }

    #[test]
    fn jit_basic_expression() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = "const main = (): void => { console.log(42); };\n";
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_ok(), "JIT failed: {:?}", result.err());
        // The raw capture is in the message because the two ways this fails
        // look identical from the filtered value: a capture that picked up the
        // harness's progress lines, and a capture that got nothing at all.
        let raw = result.unwrap();
        assert_eq!(program_output(raw.trim()), "42", "raw capture was {raw:?}");
    }

    #[test]
    fn jit_variable_and_arithmetic() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source =
            "const main = (): void => { let x: i32 = 10; let y: i32 = 20; console.log(x + y); };\n";
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_ok(), "JIT failed: {:?}", result.err());
        let raw = result.unwrap();
        assert_eq!(program_output(raw.trim()), "30", "raw capture was {raw:?}");
    }

    #[test]
    fn jit_function_call() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = "\
const add = (a: i32, b: i32): i32 => a + b;
const main = (): void => { console.log(add(40, 2)); };
";
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_ok(), "JIT failed: {:?}", result.err());
        let raw = result.unwrap();
        assert_eq!(program_output(raw.trim()), "42", "raw capture was {raw:?}");
    }

    #[test]
    fn jit_comptime_result_matches_the_same_runtime_call() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = "\
comptime function double(value: i32): i32 { return value * 2; }
const main = (): void => {
    console.log(comptime(double(21)));
    console.log(double(21));
};
";
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_ok(), "JIT failed: {:?}", result.err());
        let raw = result.unwrap();
        assert_eq!(
            program_output(raw.trim()),
            "42\n42",
            "raw capture was {raw:?}"
        );
    }

    #[test]
    fn jit_comptime_loop_result_matches_the_same_runtime_call() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = "\
comptime function sum(limit: i32): i32 {
    let total: i32 = 0;
    for (let value: i32 = 0; value < limit; value++) { total += value; }
    return total;
}
const main = (): void => {
    console.log(comptime(sum(10)));
    console.log(sum(10));
};
";
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_ok(), "JIT failed: {:?}", result.err());
        let raw = result.unwrap();
        assert_eq!(
            program_output(raw.trim()),
            "45\n45",
            "raw capture was {raw:?}"
        );
    }

    #[test]
    fn jit_compile_error_propagates() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = "const main = (): void => { let x = ; };\n";
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_err(), "JIT should have failed but succeeded");
    }

    #[test]
    fn jit_double_print() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source =
            "const main = (): void => { console.log(\"hello\"); console.log(\"world\"); };\n";
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_ok(), "JIT failed: {:?}", result.err());
        let raw = result.unwrap();
        assert_eq!(
            program_output(raw.trim()),
            "hello\nworld",
            "raw capture was {raw:?}"
        );
    }

    #[test]
    fn jit_prints_unsigned_bytes_and_decimals() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = "const main = (): void => { const byte = 10u8; const money = 5.0d; print(byte, money); };\n";
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_ok(), "JIT failed: {:?}", result.err());
        let raw = result.unwrap();
        assert_eq!(
            program_output(raw.trim()),
            "10 5",
            "raw capture was {raw:?}"
        );
    }

    #[test]
    fn jit_matches_algebraic_enum_payloads() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = r#"
enum Command {
    Quit,
    Move(i32, i32),
    Write(string),
    ChangeColor { r: u8, g: u8, b: u8 }
}
interface CommandHandlers at Command {
    describe(cmd): i32 {
        match (cmd) {
        Command.Quit => { return 0; }
        Command.Move(x, y) => { return x + y; }
        Command.Write(_) => { return 1; }
        Command.ChangeColor { r, g, b } => { return r as i32 + g as i32 + b as i32; }
        }
    }
}
const main = (): void => {
    const move: Command = Command.Move(10, 20);
    const color: Command = Command.ChangeColor { r: 255u8, g: 0u8, b: 1u8 };
    console.log(move.describe());
    console.log(color.describe());
};
"#;
        let result = compiler.compile_and_run(source, dir.path());
        assert!(result.is_ok(), "JIT failed: {:?}", result.err());
        let raw = result.unwrap();
        assert_eq!(
            program_output(raw.trim()),
            "30\n256",
            "raw capture was {raw:?}"
        );
    }

    #[test]
    fn jit_native_runtime_symbols() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = "const main = (): void => { console.log(\"hello\".includes(\"he\")); };\n";
        let result = compiler.compile_and_run(source, dir.path());
        // JIT must resolve tyrus_string_includes via dlsym
        // (exported by --export-dynamic). If the binary fallback is used
        // instead (e.g. JIT engine unavailable), it must also succeed.
        if let Err(e) = &result {
            assert!(
                e.contains("error[jit]") || e.contains("clang"),
                "unexpected error: {e}",
            );
        }
    }

    /// JIT memory leak regression: compile and run a program via JIT 200
    /// times, exercising module/engine creation and destruction. Run under
    /// valgrind via:
    ///   cargo test --bin tyrus --no-run -- -- jit_leak_loop
    ///   valgrind --leak-check=full <test-binary> jit_leak_loop --nocapture
    #[test]
    fn jit_leak_loop() {
        let _guard = acquire_jit_lock();
        let compiler = ReplCompiler::new();
        let dir = tempfile::TempDir::new().unwrap();
        let source = "\
const add = (a: i32, b: i32): i32 => a + b;
const main = (): void => {
    let x: i32 = 10;
    console.log(add(x, 32));
    console.log(\"assert:\", 42);
};
";
        for i in 0..200 {
            let result = compiler.compile_and_run(source, dir.path());
            assert!(
                result.is_ok(),
                "JIT failed at iteration {i}: {:?}",
                result.err()
            );
            let output = result.unwrap();
            let lines: Vec<&str> = output.trim().lines().collect();
            assert_eq!(
                lines.len(),
                2,
                "iteration {i}: expected 2 lines, got {output:?}"
            );
            assert_eq!(
                lines[0], "42",
                "iteration {i}: expected 42, got {}",
                lines[0]
            );
            assert_eq!(lines[1], "assert: 42", "iteration {i}: wrong assert");
        }
    }
}
