/// The profile directories the staticlib could be in, in search order.
///
/// The cross-compiled directory comes first. Searching only the host one is how
/// this went wrong once: `scripts/sanitizers` passes `--target`, found no
/// staticlib there, silently skipped the whole extraction, and left the JIT with
/// no runtime symbols to resolve — every call became a call to address zero. It
/// looked green for as long as a stale host-path staticlib from an earlier build
/// happened to be lying around to be found.
fn staticlib_roots() -> Vec<std::path::PathBuf> {
    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return Vec::new();
    };
    let out_dir = std::path::PathBuf::from(out_dir);
    // `OUT_DIR` is `<profile>/build/<pkg>-<hash>/out`, so the profile directory
    // is three levels up. A build script always runs on the host, so under an
    // explicit `--target` this is the *host* profile directory while the
    // artifacts the link needs live beside it under the target triple.
    let Some(profile_dir) = out_dir
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
    else {
        return Vec::new();
    };

    let mut roots = Vec::new();
    if let Ok(triple) = std::env::var("TARGET") {
        if let (Some(root), Some(profile)) = (profile_dir.parent(), profile_dir.file_name()) {
            roots.push(root.join(triple).join(profile));
        }
    }
    roots.push(profile_dir.to_path_buf());
    roots
}

fn find_staticlib() -> Option<std::path::PathBuf> {
    staticlib_roots()
        .into_iter()
        .find_map(|root| staticlib_in(&root))
}

/// The canonical staticlib in `root`, or the newest hashed one Cargo left in
/// its `deps` directory.
fn staticlib_in(root: &std::path::Path) -> Option<std::path::PathBuf> {
    let candidate = root.join("libtyrus_runtime.a");
    if candidate.is_file() {
        return Some(candidate);
    }
    let mut candidates: Vec<_> = std::fs::read_dir(root.join("deps"))
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("libtyrus_runtime-") && name.ends_with(".a"))
        })
        .collect();
    candidates.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    candidates.pop()
}

fn main() {
    // Watching the runtime's *sources*, not only the staticlib built from them.
    //
    // The staticlib is a build artifact of another crate, and the fingerprint
    // Cargo compares it against is the one recorded on the previous run — so on
    // the run that first produces a new staticlib, this script does not re-run
    // at all, and the objects extracted below stay a generation behind. That is
    // invisible until the generation gap adds a symbol: `dlsym(3)` then finds
    // nothing, and the JIT calls through a null function pointer the first time
    // generated code reaches it. Watching the sources closes the gap, because a
    // runtime change always touches one of them.
    println!("cargo:rerun-if-changed=crates/tyrus-runtime/src");

    // The LLVM MCJIT engine resolves symbols via dlsym(3) at runtime, but the
    // tyrus-runtime C ABI functions (tyrus_*) are not referenced by any Rust
    // code, so the linker never includes them from the rlib. To make them
    // available to JIT-compiled code, we extract all object files from the
    // tyrus-runtime staticlib and link each one directly.
    if let Some(ref staticlib) = find_staticlib() {
        // Belt and braces with the source watch above: this catches a
        // staticlib that changed without its sources changing, such as a
        // rebuild under different flags.
        println!("cargo:rerun-if-changed={}", staticlib.display());
        let out_dir = std::env::var("OUT_DIR").unwrap();
        let extract_dir = std::path::Path::new(&out_dir).join("runtime_objects");
        // Emptied first, because `ar x` unpacks over whatever is already here
        // rather than replacing it. Object file names carry a per-compilation
        // hash, so a rebuilt runtime writes *new* names beside the old ones and
        // leaves both linked -- and with `--allow-multiple-definition` the
        // stale definition can be the one that wins. That is a JIT calling
        // yesterday's version of a runtime function, which reads its arguments
        // under the old signature: not a link error, a crash somewhere else
        // entirely.
        let _ = std::fs::remove_dir_all(&extract_dir);
        std::fs::create_dir_all(&extract_dir).unwrap();
        let status = std::process::Command::new("ar")
            .args(["x", &staticlib.to_string_lossy()])
            .current_dir(&extract_dir)
            .status()
            .expect("ar extraction failed");
        if status.success() {
            let mut o_count = 0u32;
            let mut entries: Vec<_> = std::fs::read_dir(&extract_dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "o"))
                .collect();
            entries.sort();
            // Allow duplicate definitions: the rlib (linked by cargo) and these
            // extracted objects may define the same Rust-mangled symbols.
            println!("cargo:rustc-link-arg-bins=-Wl,--allow-multiple-definition");
            println!("cargo:rustc-link-arg-tests=-Wl,--allow-multiple-definition");
            for o in &entries {
                println!("cargo:rustc-link-arg-bins={}", o.display());
                println!("cargo:rustc-link-arg-tests={}", o.display());
                o_count += 1;
            }
            println!(
                "cargo:warning=linked {} runtime objects for JIT symbol resolution",
                o_count
            );
        }
    } else {
        // Watch the places the staticlib *would* be, so that the run which
        // finally produces it re-runs this script.
        //
        // Without this, not finding the staticlib is a state the build gets
        // stuck in. `cargo check` does not build a staticlib, but it does run
        // this script and record its output; the next `cargo test` sees a
        // fingerprint that is still fresh — the runtime sources have not
        // changed — reuses that output, and links a test binary with no runtime
        // objects at all. Every `tyrus_*` symbol then resolves to null and the
        // first JIT-compiled call jumps to address zero. That is how the whole
        // `--bin tyrus` suite came to die of SIGSEGV in `jit_basic_expression`
        // after a routine `cargo check --workspace --all-targets`, and why it
        // came back to life after an unrelated edit happened to touch this file.
        //
        // Cargo accepts `rerun-if-changed` for a path that does not exist yet
        // and re-runs when it appears, which is exactly the event that matters.
        for root in staticlib_roots() {
            println!(
                "cargo:rerun-if-changed={}",
                root.join("libtyrus_runtime.a").display()
            );
            println!("cargo:rerun-if-changed={}", root.join("deps").display());
        }
        // Loudly, because the failure this produces is silent and distant: with
        // no objects linked, the JIT resolves every `tyrus_*` symbol to null
        // and the first generated call jumps to address zero, in a test whose
        // program may not go anywhere near the feature that is missing. It cost
        // a full investigation once, under `scripts/sanitizers`, which passes
        // `--target` and so looked in a directory this search did not know
        // about. A warning here would have pointed at it immediately.
        println!(
            "cargo:warning=no tyrus-runtime staticlib found: JIT-compiled code will resolve every \
             runtime symbol to null. Build it with `cargo build -p tyrus-runtime`."
        );
    }
    // Export all symbols so LLVM MCJIT can resolve them via dlsym(3).
    println!("cargo:rustc-link-arg-bins=-Wl,--export-dynamic");
    println!("cargo:rustc-link-arg-tests=-Wl,--export-dynamic");

    record_toolchain_clang();
}

/// Bake in the `clang` that sits beside the LLVM this compiler was built
/// against, so the binary it produces is linked by a matching version.
///
/// The generated `.ll` is written by the LLVM `inkwell` is linked to, and an
/// older clang cannot be relied on to read a newer LLVM's textual IR. Searching
/// `PATH` for `clang-<n>` does not settle it either: a build against an LLVM
/// installed under its own prefix — the ordinary case for a release tarball —
/// has no matching `clang` on `PATH` at all, and putting one there would
/// capture every other project's `clang` calls too.
///
/// Absent when the prefix is unset, which is the distribution-package case:
/// `find_clang` then falls back to searching, as it always did.
fn record_toolchain_clang() {
    println!("cargo:rerun-if-env-changed=LLVM_SYS_221_PREFIX");
    let Ok(prefix) = std::env::var("LLVM_SYS_221_PREFIX") else {
        return;
    };
    let bin = std::path::PathBuf::from(prefix).join("bin");
    let clang = bin.join("clang");
    if clang.is_file() {
        println!("cargo:rustc-env=TYRUS_TOOLCHAIN_CLANG={}", clang.display());
    }
    // The WebAssembly path also consumes textual LLVM IR. Keep `llc` paired
    // with the inkwell LLVM exactly as `clang` is for native builds: an older
    // system `llc` can reject valid newer IR before the playground program
    // reaches its runtime or linker.
    let llc = bin.join("llc");
    if llc.is_file() {
        println!("cargo:rustc-env=TYRUS_TOOLCHAIN_LLC={}", llc.display());
    }
    let wasm_ld = bin.join("wasm-ld");
    if wasm_ld.is_file() {
        println!(
            "cargo:rustc-env=TYRUS_TOOLCHAIN_WASM_LD={}",
            wasm_ld.display()
        );
    }
    // `ld.lld` from the same toolchain, which is what makes link-time
    // optimization across the generated code and the runtime possible: it reads
    // the bitcode the runtime staticlib carries natively, where the system
    // linker would need a plugin. Recorded rather than searched for the same
    // reason as `clang` — a release tarball puts it under its own prefix, and
    // it is deliberately not on `PATH`.
    let lld = bin.join("ld.lld");
    if lld.is_file() {
        println!("cargo:rustc-env=TYRUS_TOOLCHAIN_LLD={}", lld.display());
    }
}
