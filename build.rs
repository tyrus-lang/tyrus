fn find_staticlib() -> Option<std::path::PathBuf> {
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").ok()?);
    let profile_dir = out_dir.parent()?.parent()?.parent()?;
    let candidate = profile_dir.join("libtyrus_runtime.a");
    if candidate.is_file() {
        Some(candidate)
    } else {
        let deps_dir = profile_dir.join("deps");
        let mut candidates: Vec<_> = std::fs::read_dir(deps_dir)
            .ok()?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name.starts_with("libtyrus_runtime-") && name.ends_with(".a")
                    })
            })
            .collect();
        candidates.sort_by_key(|path| {
            std::fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok()
        });
        candidates.pop()
    }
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
    }
    // Export all symbols so LLVM MCJIT can resolve them via dlsym(3).
    println!("cargo:rustc-link-arg-bins=-Wl,--export-dynamic");
    println!("cargo:rustc-link-arg-tests=-Wl,--export-dynamic");
}
