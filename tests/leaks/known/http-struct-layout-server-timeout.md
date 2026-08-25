# Open: HTTP struct layout server does not answer

## Status

Open since 2026-08-25. Reproduced after updating the project to LLVM 22.1.8 and refreshing its crate dependencies.

## Reproducer

```console
cargo test -p tyrus --test struct_layout_runtime every_field_survives_an_http_round_trip -- --exact
```

The test successfully builds and starts the generated `struct-layout-http` binary, but `request_body` cannot obtain a response from `127.0.0.1` within its 20-second deadline and returns `None`.

```text
thread 'every_field_survives_an_http_round_trip' panicked at tests/struct_layout_runtime.rs:329:5:
assertion `left == right` failed: unexpected response body
  left: None
 right: Some("{\"amount\":2.5,\"count\":77,\"flag\":true,\"id\":900000000001,\"label\":\"edge\",\"ok\":false,\"small\":251}")
```

## Expected behavior

The generated server must answer `GET /padded` with status 200 and the expected JSON body before the deadline.

## Current evidence

- The compiler build invoked by the test succeeds.
- The failure reproduces when the test runs alone, so it is not caused by contention with the rest of `cargo test --workspace`.
- The test discards the generated server's stdout and stderr, so the current failure does not reveal whether the process exits early, panics, or remains alive without accepting connections.
- The root cause is unknown. Do not classify this as a memory leak until a sanitizer or Valgrind measurement demonstrates one.

## Next investigation

1. Capture the child process exit status and stderr while polling for the response.
2. Distinguish an early process exit from a live server that never binds or accepts connections.
3. Run the generated server directly with the same runtime archive and inspect its startup path after the dependency update.
4. Add a regression assertion for the identified cause, then move this record to `tests/leaks/clean/` when the isolated test passes reliably.

This Markdown record is intentionally not an executable leak-corpus case. `scripts/leak-check` can measure `.tyr` programs, but this reproducer requires a Rust integration test to launch a server and issue the client request.
