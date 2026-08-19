var TyrusWorker = (function () {
    // Must stay >= worker-runtime.js's EXECUTION_TIMEOUT_MS plus margin for
    // postMessage/instantiate overhead. This is the ONLY mechanism that can
    // actually reclaim control from a WASM guest stuck in an infinite loop:
    // execution inside the Worker is synchronous, so a Promise rejection
    // alone would leave the runaway code burning CPU in the background —
    // only WebAssembly.Instance.exports.main() returning, or terminating the
    // Worker thread itself, stops it.
    var DEFAULT_TIMEOUT_MS = 10000;
    var RUN_TIMEOUT_MS = 6000;

    function init() {
        var worker = null;
        var messageId = 0;
        var pending = {};

        function rejectAllPending(reason) {
            Object.keys(pending).forEach(function (id) {
                var entry = pending[id];
                clearTimeout(entry.timer);
                delete pending[id];
                entry.reject(reason instanceof Error ? reason : new Error(String(reason)));
            });
        }

        function spawn() {
            worker = new Worker('js/worker-runtime.js');

            worker.onmessage = function (e) {
                var data = e.data;
                var id = data.id;
                var entry = pending[id];

                if (entry) {
                    delete pending[id];
                    clearTimeout(entry.timer);

                    if (data.error) {
                        entry.reject(new Error(data.error));
                    } else {
                        entry.resolve(data.result);
                    }
                }
            };

            worker.onerror = function (e) {
                console.error('Worker error:', e.message);
                rejectAllPending(new Error('Worker crashed: ' + (e.message || 'unknown error')));
            };
        }

        function respawn() {
            if (worker) worker.terminate();
            spawn();
        }

        spawn();

        return {
            postMessage: function (msg, transfer, timeoutMs) {
                var effectiveTimeout = timeoutMs || DEFAULT_TIMEOUT_MS;

                return new Promise(function (resolve, reject) {
                    var id = ++messageId;
                    var timer = setTimeout(function () {
                        delete pending[id];
                        // Terminate and replace the underlying Worker so the next
                        // run starts clean instead of racing a runaway one still
                        // executing in the background.
                        respawn();
                        reject(new Error('Execution timed out after ' + (effectiveTimeout / 1000) + ' seconds.'));
                    }, effectiveTimeout);

                    pending[id] = { resolve: resolve, reject: reject, timer: timer };

                    var msgToSend = Object.assign({ id: id }, msg);
                    worker.postMessage(msgToSend, transfer);
                });
            },
            terminate: function () {
                rejectAllPending(new Error('Worker terminated'));
                if (worker) {
                    worker.terminate();
                    worker = null;
                }
            },
            reset: function () {
                rejectAllPending(new Error('Execution cancelled'));
                respawn();
            }
        };
    }

    return { init: init, RUN_TIMEOUT_MS: RUN_TIMEOUT_MS };
})();
