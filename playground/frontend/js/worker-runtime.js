// Web Worker runtime — receives WASM binary and executes it in a sandbox.
var WASM_MEMORY_PAGES_INITIAL = 4;   // 256 KB
var WASM_MEMORY_PAGES_MAXIMUM = 128; // 8 MB
var EXECUTION_TIMEOUT_MS = 5000;

function readWasmString(memory, ptr, len) {
    var bytes = new Uint8Array(memory.buffer, ptr, len);
    var result = '';
    for (var i = 0; i < len; i++) {
        result += String.fromCharCode(bytes[i]);
    }
    return result;
}

self.onmessage = async function (e) {
    var data = e.data;
    var id = data.id;
    var type = data.type;

    try {
        if (type === 'init') {
            self.postMessage({ id: id, result: { ready: true } });
            return;
        }

        if (type === 'run') {
            var wasmBytes = data.binary;
            if (!wasmBytes || !(wasmBytes instanceof Uint8Array)) {
                throw new Error('No WASM binary provided');
            }

            var timedOut = false;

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
                var module = await WebAssembly.compile(wasmBytes);
                instance = await WebAssembly.instantiate(module, imports);
            } catch (err) {
                throw new Error('WASM instantiation failed: ' + err.message);
            }

            var exports = instance.exports;
            // Use the WASM module's own exported memory if available,
            // otherwise fall back to the one we provided via imports.
            var wasmMemory = exports.memory || memory;

            var timer = setTimeout(function () {
                timedOut = true;
            }, EXECUTION_TIMEOUT_MS);

            try {
                var result = exports.main();
                clearTimeout(timer);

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

                if (timedOut) {
                    stderr += (stderr ? '\n' : '') + 'Execution timed out after ' + (EXECUTION_TIMEOUT_MS / 1000) + ' seconds.';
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
                clearTimeout(timer);

                var errorMsg = 'Runtime error: ' + (err.message || err);
                if (err.message && err.message.indexOf('unreachable') !== -1) {
                    errorMsg = 'Runtime panic: the program encountered a fatal error.';
                }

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
};
