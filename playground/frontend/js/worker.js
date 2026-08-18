var TyrusWorker = (function () {
    var worker = null;
    var messageId = 0;
    var pending = {};

    function init() {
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
        };

        return {
            postMessage: function (msg) {
                return new Promise(function (resolve, reject) {
                    var id = ++messageId;
                    var timer = setTimeout(function () {
                        delete pending[id];
                        reject(new Error('Worker timeout'));
                    }, 10000);

                    pending[id] = { resolve: resolve, reject: reject, timer: timer };

                    // Web Workers can receive Response objects via postMessage.
                    // The Response body (a ReadableStream) is transferred as-is,
                    // allowing WebAssembly.compileStreaming to compile directly
                    // from the network stream without buffering the entire WASM
                    // binary into a Uint8Array first.
                    var msgToSend = Object.assign({ id: id }, msg);
                    worker.postMessage(msgToSend);
                });
            },
            terminate: function () {
                if (worker) {
                    worker.terminate();
                    worker = null;
                }
            }
        };
    }

    return { init: init };
})();
