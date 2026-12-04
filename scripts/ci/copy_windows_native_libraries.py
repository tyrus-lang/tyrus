from __future__ import annotations

import argparse
import json
import os
import shutil
from pathlib import Path


def copy_libraries(manifest: Path, cargo_home: Path, destination: Path) -> None:
    arguments = json.loads(manifest.read_text(encoding="utf-8-sig"))["arguments"]
    names = sorted(
        {
            name
            for argument in arguments
            if (name := argument.removeprefix("-l"))
            if name.startswith("windows.")
            if name.endswith(".lib") or argument.startswith("-l")
        }
    )
    registry = cargo_home / "registry" / "src"
    for name in names:
        if not name.endswith(".lib"):
            name += ".lib"
        matches = sorted(registry.glob(f"*/windows_x86_64_msvc-*/lib/{name}"))
        if not matches:
            raise FileNotFoundError(
                f"Native Windows library {name} from {manifest} was not found under {registry}"
            )
        destination.mkdir(parents=True, exist_ok=True)
        shutil.copy2(matches[0], destination / name)


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Copy Rust's versioned Windows import libraries beside the Tyrus runtime."
    )
    parser.add_argument("manifest", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument(
        "--cargo-home", type=Path, default=Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    )
    args = parser.parse_args()
    copy_libraries(args.manifest, args.cargo_home, args.destination)


if __name__ == "__main__":
    main()
