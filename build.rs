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
    // Keep `tyrus-runtime` as a build dependency as well as a normal runtime
    // dependency. Cargo builds build dependencies before executing this script,
    // which guarantees that the staticlib searched below exists even in a
    // completely clean target directory. Without that ordering, the first
    // build only exported host symbols but linked no runtime objects, and MCJIT
    // jumped through a null address for the first generated `tyrus_*` call.
    // The LLVM MCJIT engine resolves symbols via dlsym(3) at runtime, but the
    // tyrus-runtime C ABI functions (tyrus_*) are not referenced by any Rust
    // code, so the linker never includes them from the rlib. To make them
    // available to JIT-compiled code, we extract all object files from the
    // tyrus-runtime staticlib and link each one directly.
    let staticlib = find_staticlib().expect(
        "tyrus-runtime staticlib is required for JIT symbol resolution; keep it in [build-dependencies]",
    );
    {
        // Without this, Cargo only reruns this script when a file inside
        // this crate's own package changes -- it has no way to know this
        // script also reads `libtyrus_runtime.a`, a build artifact of a
        // different crate. A `tyrus-runtime` change that touches nothing in
        // this package (adding a new `#[no_mangle]` runtime function, say)
        // would then leave the objects extracted below stale: the new
        // symbol exists in the staticlib but never gets force-linked into
        // this binary, so `dlsym(3)` finds nothing and the JIT calls through
        // a null function pointer the first time generated code reaches it.
        println!("cargo:rerun-if-changed={}", staticlib.display());
        let out_dir = std::env::var("OUT_DIR").unwrap();
        let extract_dir = std::path::Path::new(&out_dir).join("runtime_objects");
        if extract_dir.exists() {
            std::fs::remove_dir_all(&extract_dir).unwrap();
        }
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
