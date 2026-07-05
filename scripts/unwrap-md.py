#!/usr/bin/env python3
"""Unwrap hard-wrapped Markdown into one physical line per logical line.

The rsts repository keeps every list item, paragraph, and table cell on a
single physical line; visual wrapping is the editor's job (soft-wrap), never a
manual line break. This tool joins soft-wrapped continuation lines back into
their logical line while leaving structural blocks untouched:

- fenced code blocks (``` or ~~~) are copied verbatim;
- table rows, headings, blockquotes, thematic breaks (---/***/___), and HTML
  blocks are never merged into or absorbed by surrounding text;
- only paragraph text and list items absorb their continuation lines.

The transform is idempotent: running it again on already-unwrapped files is a
no-op.

Usage:
    scripts/unwrap-md.py [--check] <path.md | dir> ...

With --check the files are not modified; the tool exits non-zero and lists the
files that would change (useful for CI or a pre-commit check).
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

FENCE_RE = re.compile(r"^\s*(```|~~~)")
BLOCK_START_RE = re.compile(
    r"""^\s*(
        \#{1,6}\s          # ATX heading
        | [-*+]\s          # unordered list item
        | \d+[.)]\s        # ordered list item
        | >                # blockquote
        | \|               # table row
        | <                # HTML block
        | (-{3,}|\*{3,}|_{3,}|={3,})\s*$   # thematic break / setext underline
    )""",
    re.VERBOSE,
)


def line_kind(line: str) -> str:
    """Classifies a non-fence, non-blank line for join decisions."""
    stripped = line.strip()
    if re.match(r"^\s*\#{1,6}\s", line):
        return "heading"
    if re.match(r"^\s*[-*+]\s", line) or re.match(r"^\s*\d+[.)]\s", line):
        return "list"
    if stripped.startswith(">"):
        return "quote"
    if stripped.startswith("|"):
        return "table"
    if stripped.startswith("<"):
        return "html"
    if re.match(r"^\s*(-{3,}|\*{3,}|_{3,}|={3,})\s*$", line):
        return "hr"
    return "text"


def unwrap(text: str) -> str:
    lines = text.split("\n")
    out: list[str] = []
    kinds: list[str] = []
    in_fence = False

    for line in lines:
        if FENCE_RE.match(line):
            # Toggle fence state; the fence marker line itself is verbatim.
            in_fence = not in_fence
            out.append(line)
            kinds.append("fence")
            continue
        if in_fence:
            out.append(line)
            kinds.append("fence")
            continue
        if line.strip() == "":
            out.append(line)
            kinds.append("blank")
            continue

        is_continuation = (
            out
            and kinds[-1] in ("text", "list")
            and not BLOCK_START_RE.match(line)
        )
        if is_continuation:
            out[-1] = out[-1].rstrip() + " " + line.strip()
            # The merged line keeps the kind of the line it joined into.
        else:
            out.append(line)
            kinds.append(line_kind(line))

    return "\n".join(out)


def iter_markdown(paths: list[str]):
    for raw in paths:
        path = Path(raw)
        if path.is_dir():
            yield from sorted(path.rglob("*.md"))
        else:
            yield path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+", help="Markdown files or directories")
    parser.add_argument(
        "--check",
        action="store_true",
        help="Do not write; exit non-zero if any file would change",
    )
    args = parser.parse_args()

    changed: list[Path] = []
    for path in iter_markdown(args.paths):
        original = path.read_text(encoding="utf-8")
        result = unwrap(original)
        if result != original:
            changed.append(path)
            if not args.check:
                path.write_text(result, encoding="utf-8")

    if args.check:
        if changed:
            print("Would unwrap:")
            for path in changed:
                print(f"  {path}")
            return 1
        return 0

    for path in changed:
        print(f"unwrapped {path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
