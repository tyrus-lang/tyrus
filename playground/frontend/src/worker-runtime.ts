// No in-worker timeout: exports.main() runs synchronously, so a runaway
// `while (true) {}` can't be interrupted from in here. The real timeout is
// src/worker.ts terminating this Worker from the outside.
import type { WorkerRequest, WorkerResponse, ExecResult } from './protocol.js';

const WASM_MEMORY_PAGES_INITIAL = 4; // 256 KB
const WASM_MEMORY_PAGES_MAXIMUM = 128; // 8 MB

interface TyrusWasmExports {
    memory?: WebAssembly.Memory;
    main: () => number | void;
    tyrus_playground_stdout_ptr?: () => number;
    tyrus_playground_stdout_len?: () => number;
    tyrus_playground_stderr_ptr?: () => number;
    tyrus_playground_stderr_len?: () => number;
}

function readWasmString(memory: WebAssembly.Memory, ptr: number, len: number): string {
    const bytes = new Uint8Array(memory.buffer, ptr, len);
    return new TextDecoder('utf-8').decode(bytes);
}

function postResponse(response: WorkerResponse): void {
    self.postMessage(response);
}

async function handleRun(id: number, request: WorkerRequest & { type: 'run' }): Promise<void> {
    const memory = new WebAssembly.Memory({
        initial: WASM_MEMORY_PAGES_INITIAL,
        maximum: WASM_MEMORY_PAGES_MAXIMUM,
    });

    const imports = {
        env: { memory },
    };

    let instance: WebAssembly.Instance;
    try {
        const { stream, binary } = request;

        let module: WebAssembly.Module;
        if (stream) {
            const response = new Response(stream, { headers: { 'Content-Type': 'application/wasm' } });
            module = await WebAssembly.compileStreaming(response);
        } else if (binary instanceof Uint8Array) {
            module = await WebAssembly.compile(binary);
        } else {
            throw new Error('No WASM binary or stream provided');
        }

        instance = await WebAssembly.instantiate(module, imports);
    } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        throw new Error('WASM instantiation failed: ' + message, { cause: err });
    }

    const exports = instance.exports as unknown as TyrusWasmExports;
    const wasmMemory = exports.memory ?? memory;

    try {
        const result = exports.main();

        let stdout = '';
        let stderr = '';

        if (exports.tyrus_playground_stdout_len && exports.tyrus_playground_stdout_ptr) {
            const len = exports.tyrus_playground_stdout_len();
            if (len > 0) {
                stdout = readWasmString(wasmMemory, exports.tyrus_playground_stdout_ptr(), len);
            }
        }

        if (exports.tyrus_playground_stderr_len && exports.tyrus_playground_stderr_ptr) {
            const len = exports.tyrus_playground_stderr_len();
            if (len > 0) {
                stderr = readWasmString(wasmMemory, exports.tyrus_playground_stderr_ptr(), len);
            }
        }

        const execResult: ExecResult = {
            stdout,
            stderr,
            error: null,
            exitCode: (result as number) || 0,
        };
        postResponse({ id, result: execResult });
    } catch (err) {
        let errorMsg = 'Runtime error: ' + (err instanceof Error ? err.message : String(err));

        // Try to capture the Tyrus panic message from stderr before the
        // WASM trap discarded it.
        try {
            if (exports.tyrus_playground_stderr_len && exports.tyrus_playground_stderr_ptr) {
                const stderrLen = exports.tyrus_playground_stderr_len();
                if (stderrLen > 0) {
                    const stderrText = readWasmString(wasmMemory, exports.tyrus_playground_stderr_ptr(), stderrLen).trim();
                    if (stderrText) {
                        errorMsg = stderrText;
                    }
                }
            }
        } catch {}

        const execResult: ExecResult = {
            stdout: '',
            stderr: '',
            error: errorMsg,
            exitCode: 1,
        };
        postResponse({ id, result: execResult });
    }
}

self.addEventListener('message', async (e: MessageEvent<WorkerRequest>) => {
    const { id, type } = e.data;

    try {
        if (type === 'init') {
            postResponse({ id, result: { ready: true } });
            return;
        }

        if (type === 'run') {
            await handleRun(id, e.data as WorkerRequest & { type: 'run' });
            return;
        }

        throw new Error('Unknown message type: ' + String(type));
    } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        postResponse({ id, error: message });
    }
});
