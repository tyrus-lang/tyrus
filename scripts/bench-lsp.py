#!/usr/bin/env python3
"""Measure warmed LSP request latency over the stdio protocol."""

import argparse
import json
import math
import pathlib
import subprocess
import time
from urllib.parse import quote

PENDING_RESPONSES = {}
DIAGNOSTICS = []


def send(process, payload):
    body = json.dumps(payload, separators=(",", ":")).encode()
    process.stdin.write(f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
    process.stdin.flush()


def receive(process):
    headers = {}
    while True:
        line = process.stdout.readline()
        if not line:
            raise RuntimeError("LSP process closed stdout before replying")
        if line in (b"\r\n", b"\n"):
            break
        key, value = line.decode("ascii").split(":", 1)
        headers[key.lower()] = value.strip()
    length = int(headers["content-length"])
    body = bytearray()
    while len(body) < length:
        chunk = process.stdout.read(length - len(body))
        if not chunk:
            raise RuntimeError("LSP process returned a truncated message")
        body.extend(chunk)
    return json.loads(body)


def response_for(process, request_id):
    while True:
        if request_id in PENDING_RESPONSES:
            message = PENDING_RESPONSES.pop(request_id)
        else:
            message = receive(process)
        if message.get("method") == "textDocument/publishDiagnostics":
            DIAGNOSTICS.append((time.perf_counter(), message.get("params", {}).get("uri")))
            continue
        if message.get("id") == request_id:
            if "error" in message:
                raise RuntimeError(f"LSP request failed: {message['error']}")
            return message.get("result")
        if isinstance(message.get("id"), int):
            PENDING_RESPONSES[message["id"]] = message


def wait_for_diagnostic(process, uri, after_count):
    while True:
        matching = [timestamp for timestamp, published_uri in DIAGNOSTICS[after_count:] if published_uri == uri]
        if matching:
            return matching[0]
        message = receive(process)
        if message.get("method") == "textDocument/publishDiagnostics":
            DIAGNOSTICS.append((time.perf_counter(), message.get("params", {}).get("uri")))
        elif isinstance(message.get("id"), int):
            PENDING_RESPONSES[message["id"]] = message


def percentile(values, fraction):
    ordered = sorted(values)
    return ordered[max(0, math.ceil(fraction * len(ordered)) - 1)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=pathlib.Path("target/debug/tyrus"))
    parser.add_argument("--workspace", type=pathlib.Path, default=pathlib.Path.cwd())
    parser.add_argument("--iterations", type=int, default=30)
    args = parser.parse_args()
    if args.iterations < 1:
        parser.error("--iterations must be positive")
    binary = args.binary.resolve()
    workspace = args.workspace.resolve()
    source_path = workspace / "src" / "main.tyr"
    if not binary.is_file():
        parser.error(f"compiler binary not found: {binary}")
    if not source_path.is_file():
        parser.error(f"benchmark source not found: {source_path}")
    source = source_path.read_text(encoding="utf-8")
    uri = "file://" + quote(str(source_path))
    startup_started = time.perf_counter()
    process = subprocess.Popen(
        [str(binary), "lsp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL, bufsize=0,
    )
    request_id = 0

    def request(method, params):
        nonlocal request_id
        request_id += 1
        message = {"jsonrpc": "2.0", "id": request_id, "method": method}
        if params is not None:
            message["params"] = params
        send(process, message)
        started = time.perf_counter()
        response_for(process, request_id)
        return (time.perf_counter() - started) * 1000

    try:
        request("initialize", {
            "processId": None,
            "rootUri": "file://" + quote(str(workspace)),
            "workspaceFolders": [{"uri": "file://" + quote(str(workspace)), "name": workspace.name}],
            "capabilities": {},
            "initializationOptions": {"codeLensQuickFixesEnable": True},
        })
        print(f"processAndInitialize: {(time.perf_counter() - startup_started) * 1000:.3f}ms")
        send(process, {"jsonrpc": "2.0", "method": "initialized", "params": {}})
        send(process, {"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": {"uri": uri, "languageId": "tyrus", "version": 1, "text": source}
        }})
        open_started = time.perf_counter()
        open_diagnostics_before = len(DIAGNOSTICS)
        open_diagnostics_at = wait_for_diagnostic(process, uri, open_diagnostics_before)
        print(f"diagnosticsAfterOpen: {(open_diagnostics_at - open_started) * 1000:.3f}ms")
        document = {"uri": uri}
        requests = {
            "hover": ("textDocument/hover", {"textDocument": document, "position": {"line": 0, "character": 6}}),
            "completion": ("textDocument/completion", {"textDocument": document, "position": {"line": 1, "character": 10}}),
            "signatureHelp": ("textDocument/signatureHelp", {"textDocument": document, "position": {"line": 2, "character": 8}}),
            "definition": ("textDocument/definition", {"textDocument": document, "position": {"line": 0, "character": 6}}),
            "references": ("textDocument/references", {"textDocument": document, "position": {"line": 0, "character": 6}, "context": {"includeDeclaration": True}}),
            "rename": ("textDocument/rename", {"textDocument": document, "position": {"line": 0, "character": 6}, "newName": "renamedMain"}),
            "inlayHint": ("textDocument/inlayHint", {"textDocument": document, "range": {"start": {"line": 0, "character": 0}, "end": {"line": len(source.splitlines()), "character": 0}}}),
            "codeLens": ("textDocument/codeLens", {"textDocument": document}),
            "codeAction": ("textDocument/codeAction", {"textDocument": document, "range": {"start": {"line": 0, "character": 0}, "end": {"line": len(source.splitlines()), "character": 0}}, "context": {"diagnostics": []}}),
            "semanticTokens": ("textDocument/semanticTokens/full", {"textDocument": document}),
            "formatting": ("textDocument/formatting", {"textDocument": document, "options": {"tabSize": 4, "insertSpaces": True}}),
        }
        for name, (method, params) in requests.items():
            first = request(method, params)
            samples = [request(method, params) for _ in range(args.iterations)]
            print(f"{name}: first={first:.3f}ms p50={percentile(samples, 0.50):.3f}ms p95={percentile(samples, 0.95):.3f}ms n={len(samples)}")
        change_started = time.perf_counter()
        change_diagnostics_before = len(DIAGNOSTICS)
        send(process, {"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": source}],
        }})
        change_diagnostics_at = wait_for_diagnostic(process, uri, change_diagnostics_before)
        print(f"diagnosticsAfterChange: {(change_diagnostics_at - change_started) * 1000:.3f}ms")
        hover_change_started = time.perf_counter()
        hover_diagnostics_before = len(DIAGNOSTICS)
        send(process, {"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": uri, "version": 3},
            "contentChanges": [{"text": source}],
        }})
        params = {"textDocument": document, "position": {"line": 0, "character": 6}}
        hover_after_change = request("textDocument/hover", params)
        print(f"hoverAfterChange: request={hover_after_change:.3f}ms elapsed={(time.perf_counter() - hover_change_started) * 1000:.3f}ms")
        wait_for_diagnostic(process, uri, hover_diagnostics_before)
        request("shutdown", None)
        send(process, {"jsonrpc": "2.0", "method": "exit", "params": None})
    finally:
        if process.poll() is None:
            process.terminate()
        process.wait(timeout=5)


if __name__ == "__main__":
    main()
