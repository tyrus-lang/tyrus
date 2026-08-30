# Open: ASan stack overflow while generating an HTTP reply handler

## Status

Open since 2026-08-29. AddressSanitizer reports a stack overflow in the codegen unit test for a chained HTTP reply handler.

## Reproducer

```console
./scripts/sanitizers --package tyrus-codegen --lib emits_http_reply_status_send_handlers -- --exact --nocapture
```

The failure occurs in `tests::emits_http_reply_status_send_handlers` while `Codegen::emit_http_inline_handler` generates a handler containing `reply.setCookie(...).clearCookie(...).status(...).send(...)`.

```text
ERROR: AddressSanitizer: stack-overflow
SUMMARY: AddressSanitizer: stack-overflow
```

## Expected behavior

The sanitizer run must complete the codegen test without exhausting the test thread stack.

## Current evidence

- The report identifies `tests::emits_http_reply_status_send_handlers` as the failing test.
- The stack includes recursive cloning of `Type` and `Field` values while codegen emits the inline HTTP handler.
- Running the same instrumented test with `RUST_MIN_STACK=16777216` completes the test, so the immediate failure is stack exhaustion under ASan rather than an invalid memory access report.
- Increasing the test thread stack is a workaround, not a root-cause fix for the codegen path's stack use.
- This is distinct from `http-struct-layout-server-timeout.md`, which concerns a generated server not answering a request.

## Next investigation

1. Revisit the stack profile after the HTTP module redesign, especially type cloning and inline handler lowering.
2. Determine whether the recursive `Type` and `Field` cloning can be replaced with references, cached metadata, or a bounded iterative representation.
3. Add a regression test that runs the affected handler under AddressSanitizer with the normal test-thread stack.
4. Move this record to `tests/leaks/clean/` only after the sanitizer reproducer passes without `RUST_MIN_STACK`.
