#!/usr/bin/env python3
"""Make the frozen hello-tyrus copy compile with this branch.

`../hello-tyrus` is shared by every branch and can contain examples written
against a feature that is not on this one, or examples that were never
compiled. The refactor needs a corpus that builds, so the frozen copy (never
the original) gets the smallest possible edit, and every edit is listed here
with the reason.

A fix that no longer matches is reported and skipped, not an error: it usually
means the example was corrected upstream. `tyrus check` on the frozen copy is
what decides whether the corpus is usable.

Usage: frozen-fixes.py <frozen-dir>
"""

import sys
from pathlib import Path

# (relative path, text to find, replacement, why)
FIXES = [
    (
        "src/arrays/functional.tyr",
        """    const scores: Score[] = [
        { name: "ana", points: 10 },
        { name: "bob", points: 20 },
    ];
    const toggledScores: Score[] = scores.toggle({ name: "bob", points: 999 }, "name");""",
        """    const keyedScores: Score[] = [
        { name: "ana", points: 10 },
        { name: "bob", points: 20 },
    ];
    const toggledScores: Score[] = keyedScores.toggle({ name: "bob", points: 999 }, "name");""",
        "E0428: `scores` is already declared in the same function, at line 79",
    ),
    (
        "src/http/server.tyr",
        """        const end: u8[]? = await body.read();
        console.log(end ? "more" : "end");
        console.log("assert:", "end");
        response.close();
    } catch (error: HttpError) {
        console.log(error.code);
        console.log("assert:", "ERR_HTTP_FETCH_CONNECT");
    } catch (error: StreamError) {
        console.log(error.code);
        console.log("assert:", "ERR_STREAM_SOURCE_FAILED");
    }""",
        """        const end: u8[]? = await body.read();
        console.log(end ? "more" : "end");
        console.log("assert:", "end");
        response.close();
    } catch (error: HttpError) {
        console.log(error.code);
        console.log("assert:", "ERR_HTTP_FETCH_CONNECT");
    }""",
        "one catch per try: the StreamError arm is dropped, the read stays under HttpError",
    ),
    (
        "src/http/server.tyr",
        """        const first: u8[]? = await body.read();""",
        """        const first: u8[]? = await body.read();  // StreamError arm removed above""",
        "marks where the dropped StreamError arm used to cover this read",
    ),
    (
        "src/http/server.tyr",
        """    try {
        const source: ReadableStream<u8[]> = readFileStream("src/http/server.tyr");
        const response: HttpClientResponse = await fetch.post(`${base}/stream-relay`, { bodyStream: source });
        const body: u8[] = response.bytes();
        console.log(body.length > 0);
        console.log("assert:", true);
        response.close();
    } catch (error: FsError) {
        console.log(error.code);
        console.log("assert:", "ERR_FS_NOT_FOUND");
    } catch (error: HttpError) {
        console.log(error.code);
        console.log("assert:", "ERR_HTTP_FETCH_CONNECT");
    }""",
        """    try {
        const source: ReadableStream<u8[]> = readFileStream("src/http/server.tyr");
        try {
            const response: HttpClientResponse = await fetch.post(`${base}/stream-relay`, { bodyStream: source });
            const body: u8[] = response.bytes();
            console.log(body.length > 0);
            console.log("assert:", true);
            response.close();
        } catch (error: HttpError) {
            console.log(error.code);
            console.log("assert:", "ERR_HTTP_FETCH_CONNECT");
        }
    } catch (error: FsError) {
        console.log(error.code);
        console.log("assert:", "ERR_FS_NOT_FOUND");
    }""",
        "one catch per try: the two error sources are nested instead of chained",
    ),
    (
        "src/main.tyr",
        """    runErrorHandlingExamples();
    await runAsyncErrorHandlingExamples();""",
        """    runErrorHandlingExamples();
    // E3000: `runSyncBatch2` is not async, so this call cannot be awaited here.
    // Dropped from the frozen copy; the module is still compiled on its own in
    // the IR corpus.""",
        "E3000: `await` inside the synchronous `runSyncBatch2`",
    ),
    (
        "src/http/stream-body.tyr",
        'import { createRouter, HttpRouter, HttpStatus, StreamBody } from "tyrus:http";',
        'import { createRouter, HttpReply, HttpRouter, HttpStatus, StreamBody } from "tyrus:http";',
        "E0412: the handler parameter needs `HttpReply`, which the example never imports",
    ),
]


def main(argv: list[str]) -> int:
    if len(argv) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    root = Path(argv[0])
    applied = skipped = 0
    for relative, old, new, reason in FIXES:
        path = root / relative
        if not path.exists():
            print(f"skipped (missing file) {relative}")
            skipped += 1
            continue
        text = path.read_text()
        if old not in text:
            print(f"skipped (no match) {relative}: {reason}")
            skipped += 1
            continue
        path.write_text(text.replace(old, new, 1))
        print(f"applied {relative}: {reason}")
        applied += 1
    print(f"{applied} fixes applied, {skipped} skipped")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
