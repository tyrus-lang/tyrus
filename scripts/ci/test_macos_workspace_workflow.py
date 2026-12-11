from __future__ import annotations

import os
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path


class MacosWorkspaceWorkflowTests(unittest.TestCase):
    def run_workspace_step(self, cargo_status: int, doc_status: int = 0) -> tuple[subprocess.CompletedProcess, str]:
        repository = Path(__file__).resolve().parents[2]
        workflow = (repository / ".github/workflows/release.yml").read_text(encoding="utf-8")
        step = workflow.split("      - name: Test workspace\n", 1)[1]
        step = step.split("\n      - ", 1)[0]
        script = textwrap.dedent(step.split("        run: |\n", 1)[1])
        with tempfile.TemporaryDirectory(prefix="tyrus-macos-workspace-") as directory:
            root = Path(directory)
            cargo = root / "cargo"
            cargo.write_text(
                "#!/bin/bash\n"
                "printf 'first cargo diagnostic\\n'\n"
                "printf 'arguments: %s\\n' \"$*\"\n"
                "printf 'runtime: %s\\n' \"$TYRUS_RUNTIME_LIB\"\n"
                "printf 'threads: %s\\n' \"$RUST_TEST_THREADS\"\n"
                "printf 'rustdoc: %s\\n' \"$RUSTDOCFLAGS\"\n"
                "for index in {1..100}; do printf 'test output %s\\n' \"$index\"; done\n"
                "printf 'last cargo diagnostic\\n' >&2\n"
                "if [[ \"$1\" == nextest ]]; then exit \"$FAKE_CARGO_STATUS\"; fi\n"
                "exit \"$FAKE_DOC_STATUS\"\n",
                encoding="utf-8",
            )
            cargo.chmod(0o755)
            env = dict(
                os.environ,
                PATH=f"{root}{os.pathsep}{os.environ['PATH']}",
                RUNNER_OS="macOS",
                RUNNER_TEMP=str(root),
                GITHUB_WORKSPACE=str(repository),
                RUSTFLAGS="-C link-arg=fixture",
                FAKE_CARGO_STATUS=str(cargo_status),
                FAKE_DOC_STATUS=str(doc_status),
            )
            result = subprocess.run(
                ["bash", "--noprofile", "--norc", "-e", "-o", "pipefail", "-c", script],
                env=env,
                capture_output=True,
                text=True,
                timeout=15,
            )
            log = (root / "cargo-test-workspace-macos.log").read_text(encoding="utf-8")
            return result, log

    @unittest.skipIf(os.name == "nt", "executes the macOS Bash step")
    def test_success_prints_the_complete_log_and_keeps_macos_environment(self) -> None:
        result, log = self.run_workspace_step(0)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, log)
        self.assertTrue(result.stdout.startswith("first cargo diagnostic\n"))
        self.assertTrue(result.stdout.endswith("last cargo diagnostic\n"))
        self.assertIn("arguments: nextest run --workspace --profile macos-ci --no-fail-fast --verbose\n", log)
        self.assertIn("arguments: test --workspace --doc --no-fail-fast --verbose\n", log)

    @unittest.skipIf(os.name == "nt", "executes the macOS Bash step")
    def test_doctest_failure_is_not_hidden_by_successful_workspace_tests(self) -> None:
        result, log = self.run_workspace_step(0, doc_status=23)
        self.assertEqual(result.returncode, 23, result.stderr)
        self.assertEqual(result.stdout, log)
        repository = Path(__file__).resolve().parents[2]
        self.assertIn(f"runtime: {repository}/target/debug/libtyrus_runtime.a\n", log)
        self.assertIn("threads: 4\n", log)
        self.assertIn("rustdoc: -C link-arg=fixture\n", log)

    @unittest.skipIf(os.name == "nt", "executes the macOS Bash step")
    def test_tee_preserves_cargo_failure_and_both_output_streams(self) -> None:
        result, log = self.run_workspace_step(37)
        self.assertEqual(result.returncode, 37, result.stderr)
        self.assertEqual(result.stdout, log)
        self.assertIn("first cargo diagnostic\n", log)
        self.assertIn("last cargo diagnostic\n", log)
        self.assertIn("arguments: test --workspace --doc --no-fail-fast --verbose\n", log)


if __name__ == "__main__":
    unittest.main()
