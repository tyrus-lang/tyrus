// Web Worker runtime — receives WASM binary and executes it in a sandbox.
//
// There is no in-worker timeout here: JavaScript is single-threaded, and
// exports.main() below runs synchronously to completion (or traps). A
// setTimeout scheduled before that call cannot fire until main() returns,
// so it can never interrupt a runaway `while (true) {}`. The real 5-second
// execution limit is enforced from the main thread (js/worker.js,
// RUN_TIMEOUT_MS) by terminating this Worker outright if no response
// arrives in time — the only mechanism that can reclaim a thread stuck in
// synchronous WASM execution.
var WASM_MEMORY_PAGES_INITIAL = 4;   // 256 KB
var WASM_MEMORY_PAGES_MAXIMUM = 128; // 8 MB

function readWasmString(memory, ptr, len) {
    var bytes = new Uint8Array(memory.buffer, ptr, len);
    return new TextDecoder('utf-8').decode(bytes);
}

self.addEventListener('message', async function (e) {
    var data = e.data;
    var id = data.id;
    var type = data.type;

    try {
        if (type === 'init') {
            self.postMessage({ id: id, result: { ready: true } });
            return;
        }

        if (type === 'run') {
            var memory = new WebAssembly.Memory({
                initial: WASM_MEMORY_PAGES_INITIAL,
                maximum: WASM_MEMORY_PAGES_MAXIMUM
            });

            var imports = {
                env: {
                    memory: memory
                }
            };

            var instance;
            try {
                // The main thread performs the actual network fetch and transfers
                // only the already-open response body stream here (this Worker
                // never initiates any network request of its own) — reconstructing
                // a Response around it lets WebAssembly.compileStreaming parse the
                // module as bytes arrive instead of waiting for a full buffered
                // ArrayBuffer, which matters for larger compiled programs.
                var stream = data.stream;
                var wasmBytes = data.binary;

                var module;
                if (stream) {
                    var response = new Response(stream, { headers: { 'Content-Type': 'application/wasm' } });
                    module = await WebAssembly.compileStreaming(response);
                } else if (wasmBytes instanceof Uint8Array) {
                    module = await WebAssembly.compile(wasmBytes);
                } else {
                    throw new Error('No WASM binary or stream provided');
                }

                instance = await WebAssembly.instantiate(module, imports);
            } catch (err) {
                throw new Error('WASM instantiation failed: ' + err.message, { cause: err });
            }

            var exports = instance.exports;
            var wasmMemory = exports.memory || memory;

            try {
                var result = exports.main();

                var stdout = '';
                var stderr = '';

                if (exports.tyrus_playground_stdout_len) {
                    var ptr = exports.tyrus_playground_stdout_ptr();
                    var len = exports.tyrus_playground_stdout_len();
                    if (len > 0) {
                        stdout = readWasmString(wasmMemory, ptr, len);
                    }
                }

                if (exports.tyrus_playground_stderr_len) {
                    var ptr2 = exports.tyrus_playground_stderr_ptr();
                    var len2 = exports.tyrus_playground_stderr_len();
                    if (len2 > 0) {
                        stderr = readWasmString(wasmMemory, ptr2, len2);
                    }
                }

                self.postMessage({
                    id: id,
                    result: {
                        stdout: stdout,
                        stderr: stderr,
                        error: null,
                        exitCode: result || 0
                    }
                });
            } catch (err) {
                var errorMsg = 'Runtime error: ' + (err.message || err);

                // Try to capture the Tyrus panic message from stderr before
                // the WASM trap discarded it.
                try {
                    if (exports.tyrus_playground_stderr_len) {
                        var stderrLen = exports.tyrus_playground_stderr_len();
                        if (stderrLen > 0) {
                            var stderrPtr = exports.tyrus_playground_stderr_ptr();
                            var stderrBytes = new Uint8Array(wasmMemory.buffer, stderrPtr, stderrLen);
                            var stderrText = new TextDecoder('utf-8').decode(stderrBytes).trim();
                            if (stderrText) {
                                errorMsg = stderrText;
                            }
                        }
                    }
                } catch {}

                self.postMessage({
                    id: id,
                    result: {
                        stdout: '',
                        stderr: '',
                        error: errorMsg,
                        exitCode: 1
                    }
                });
            }
            return;
        }

        throw new Error('Unknown message type: ' + type);
    } catch (err) {
        self.postMessage({ id: id, error: err.message });
    }
});
