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
                    source.write_text("int tyrus_probe(void) { return 42; }\n", encoding="utf-8")
                    obj = profile / "runtime.o"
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
                    self.assertIn(export, exports.read_text(encoding="utf-8"))
                    self.assertFalse((out / "runtime_objects").exists())


if __name__ == "__main__":
    unittest.main()
