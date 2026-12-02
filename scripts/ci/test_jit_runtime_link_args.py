"""Exercise the real build script with Mach-O and COFF runtime archives."""
from __future__ import annotations

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path


def llvm_tool(name: str) -> str | None:
    prefix = os.environ.get("LLVM_SYS_231_PREFIX")
    if prefix and (candidate := Path(prefix) / "bin" / name).is_file():
        return str(candidate)
    for candidate in (name, f"{name}.exe"):
        resolved = shutil.which(candidate)
        if resolved:
            return resolved
    return None


class JitRuntimeLinkArgsTests(unittest.TestCase):
    def test_native_exports_use_rust_dependency_without_staticlib_objects(self) -> None:
        clang = llvm_tool("clang") or llvm_tool("clang.exe")
        ar = llvm_tool("llvm-ar") or llvm_tool("llvm-ar.exe")
        if not clang or not ar:
            self.skipTest("requires Clang and llvm-ar")
        repository = Path(__file__).resolve().parents[2]
        with tempfile.TemporaryDirectory(prefix="tyrus-jit-link-args-") as directory:
            root = Path(directory)
            script = root / ("build-script.exe" if os.name == "nt" else "build-script")
            subprocess.run(
                ["rustc", "--edition=2024", str(repository / "build.rs"), "-o", str(script)],
                check=True, capture_output=True,
            )
            for target, target_os, target_env, archive, export in [
                ("aarch64-apple-darwin", "macos", "", "libtyrus_runtime.a", "_tyrus_probe"),
                ("x86_64-pc-windows-msvc", "windows", "msvc", "tyrus_runtime.lib", "tyrus_probe"),
            ]:
                with self.subTest(target=target):
                    host_profile = root / "target" / "debug"
                    out = host_profile / "build" / "tyrus-fixture" / "out"
                    out.mkdir(parents=True, exist_ok=True)
                    profile = root / "target" / target / "debug"
                    profile.mkdir(parents=True)
                    source = profile / "runtime.c"
                    source.write_text(
                        "int tyrus_probe(void) { return 42; }\n"
                        "int __tyrus_probe(void) { return 43; }\n",
                        encoding="utf-8",
                    )
                    obj = profile / "tyrus_runtime-fixture.rcgu.o"
                    subprocess.run(
                        [clang, "-target", target, "-c", str(source), "-o", str(obj)],
                        check=True,
                        capture_output=True,
                    )
                    staticlib = profile / archive
                    subprocess.run(
                        [ar, "rcs", str(staticlib), str(obj)],
                        check=True,
                        capture_output=True,
                    )
                    env = dict(
                        os.environ,
                        TARGET=target,
                        CARGO_CFG_TARGET_OS=target_os,
                        CARGO_CFG_TARGET_ENV=target_env,
                        OUT_DIR=str(out),
                    )
                    result = subprocess.run(
                        [str(script)], env=env, check=True, capture_output=True, text=True
                    )
                    link_args = [
                        line
                        for line in result.stdout.splitlines()
                        if line.startswith("cargo:rustc-link-arg-")
                    ]
                    self.assertTrue(link_args)
                    self.assertTrue(
                        all(
                            line.startswith(
                                ("cargo:rustc-link-arg-bins=", "cargo:rustc-link-arg-tests=")
                            )
                            for line in link_args
                        ),
                        link_args,
                    )
                    self.assertFalse(
                        any(
                            str(staticlib) in line
                            or "runtime_objects" in line
                            or "FORCE:MULTIPLE" in line
                            for line in link_args
                        ),
                        link_args,
                    )
                    exports = out / ("runtime_exports.def" if target_env else "runtime_exports.list")
                    export_text = exports.read_text(encoding="utf-8")
                    self.assertIn(export, export_text)
                    extra_export = "___tyrus_probe" if target_os == "macos" else "__tyrus_probe"
                    self.assertIn(extra_export, export_text)
                    self.assertNotIn(".rcgu.o", export_text)
                    self.assertFalse((out / "runtime_objects").exists())

    def test_rust_rlib_exports_link_on_macos_and_msvc_targets(self) -> None:
        clang = llvm_tool("clang") or llvm_tool("clang.exe")
        if not clang:
            self.skipTest("requires Clang")
        with tempfile.TemporaryDirectory(prefix="tyrus-jit-rlib-link-") as directory:
            root = Path(directory)
            runtime_source = root / "runtime.rs"
            runtime_source.write_text(
                "#![no_std]\n#[unsafe(no_mangle)] pub extern \"C\" fn tyrus_probe() -> i32 { 42 }\n#[unsafe(no_mangle)] pub extern \"C\" fn __tyrus_probe() -> i32 { 43 }\n",
                encoding="utf-8",
            )
            for target, platform, archive, symbol, double_underscore_symbol in [
                (
                    "aarch64-apple-darwin",
                    "macos",
                    "libfixture_runtime.rlib",
                    "_tyrus_probe",
                    "___tyrus_probe",
                ),
                (
                    "x86_64-pc-windows-msvc",
                    "windows",
                    "fixture_runtime.rlib",
                    "tyrus_probe",
                    "__tyrus_probe",
                ),
            ]:
                with self.subTest(target=target):
                    target_libdir = subprocess.run(
                        ["rustc", "--print", "target-libdir", "--target", target],
                        check=True,
                        capture_output=True,
                        text=True,
                    ).stdout.strip()
                    if not Path(target_libdir).is_dir():
                        self.skipTest(f"Rust target {target} is not installed")
                    subprocess.run(
                        [
                            "rustc", "--edition=2024", "--target", target,
                            "--crate-name", "fixture_runtime", "--crate-type=rlib",
                            str(runtime_source), "-o", str(root / archive),
                        ],
                        check=True,
                        capture_output=True,
                    )
                    main_source = root / "main.c"
                    entry = "main" if platform == "macos" else "mainCRTStartup"
                    main_source.write_text(f"void {entry}(void) {{}}\n", encoding="utf-8")
                    main_object = root / ("main.o" if platform == "macos" else "main.obj")
                    subprocess.run(
                        [clang, "-target", target, "-c", str(main_source), "-o", str(main_object)],
                        check=True,
                        capture_output=True,
                    )
                    output = root / ("probe-macos" if platform == "macos" else "probe.exe")
                    if platform == "macos":
                        linker = llvm_tool("ld64.lld")
                        if not linker:
                            self.skipTest("requires ld64.lld")
                        exports = root / "exports.list"
                        exports.write_text(
                            f"{symbol}\n{double_underscore_symbol}\n", encoding="utf-8"
                        )
                        command = [
                            linker, "-arch", "arm64", "-platform_version", "macos",
                            "14.0", "14.0", "-e", "_main", "-u", symbol,
                            "-u", double_underscore_symbol, str(main_object), str(root / archive),
                            "-exported_symbols_list", str(exports), "-o", str(output),
                        ]
                    else:
                        linker = llvm_tool("lld-link") or llvm_tool("lld-link.exe")
                        if not linker:
                            self.skipTest("requires lld-link")
                        exports = root / "exports.def"
                        exports.write_text(
                            f"EXPORTS\n{symbol}\n{double_underscore_symbol}\n",
                            encoding="utf-8",
                        )
                        command = [
                            linker, "/nologo", "/subsystem:console", "/entry:mainCRTStartup",
                            "/nodefaultlib", f"/def:{exports}", str(main_object),
                            str(root / archive), f"/out:{output}",
                        ]
                    result = subprocess.run(command, capture_output=True, text=True)
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                    self.assertTrue(output.is_file())


if __name__ == "__main__":
    unittest.main()
