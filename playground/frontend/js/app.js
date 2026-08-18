(function () {
    var editor = null;
    var worker = null;
    var isRunning = false;

    function init() {
        setStatus('Loading editor...', 'running');

        TyrusEditor.init('editor').then(function (ed) {
            editor = ed;
            TyrusExamples.load('examples');

            worker = TyrusWorker.init();

            document.getElementById('run-btn').addEventListener('click', runCode);
            document.getElementById('share-btn').addEventListener('click', shareCode);
            document.getElementById('theme-toggle').addEventListener('click', toggleTheme);
            document.getElementById('clear-btn').addEventListener('click', clearOutput);

            document.addEventListener('keydown', function (e) {
                if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
                    e.preventDefault();
                    runCode();
                }
            });

            initResizeHandle();

            // Load shared snippet or start fresh
            var params = new URLSearchParams(window.location.search);
            var shortId = params.get('id');

            if (shortId) {
                loadSharedCode(shortId);
            } else {
                setStatus('Ready', '');
            }
        }).catch(function (err) {
            setStatus('Error: ' + err.message, 'error');
            console.error('Failed to initialize editor:', err);
        });
    }

    function runCode() {
        if (isRunning) return;

        var code = editor.getValue();
        var output = document.getElementById('output');
        var runBtn = document.getElementById('run-btn');
        var API_BASE = window.PLAYGROUND_API_URL || '';

        if (!code.trim()) {
            output.innerHTML = '<div class="output-line info">No code to run.</div>';
            return;
        }

        isRunning = true;
        runBtn.disabled = true;
        runBtn.textContent = '⏳ Running';
        output.innerHTML = '<div class="output-line info">Compiling...</div>';
        setStatus('Compiling...', 'running');

        fetch(API_BASE + '/api/playground/compile', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ code: code })
        }).then(function (response) {
            if (!response.ok) {
                return response.json().then(function (data) {
                    throw new Error(data.diagnostics || data.error || 'Compilation failed');
                }).catch(function (parseErr) {
                    if (parseErr.message && parseErr.message.indexOf('Compilation failed') === -1) {
                        throw parseErr;
                    }
                    throw parseErr;
                });
            }
            return response;
        }).then(function (response) {
            output.innerHTML = '<div class="output-line info">Running...</div>';
            setStatus('Running...', 'running');

            // Read the WASM bytes into an ArrayBuffer before sending to the Worker.
            // Response objects cannot be cloned across thread boundaries.
            return response.arrayBuffer();
        }).then(function (arrayBuffer) {
            var wasmBytes = new Uint8Array(arrayBuffer);
            return worker.postMessage({ type: 'run', binary: wasmBytes }, [wasmBytes.buffer]);
        }).then(function (execResult) {
            if (!execResult) return;

            var html = '';
            if (execResult.stdout) {
                html += '<div class="output-line">' + escapeHtml(execResult.stdout) + '</div>';
            }
            if (execResult.stderr) {
                html += '<div class="output-line error">' + escapeHtml(execResult.stderr) + '</div>';
            }
            if (execResult.error) {
                html += '<div class="output-line error">Error: ' + escapeHtml(execResult.error) + '</div>';
            }
            if (!html) {
                html = '<div class="output-line info">(no output)</div>';
            }

            output.innerHTML = html;
            setStatus('Done', '');
        }).catch(function (err) {
            output.innerHTML = '<div class="output-line error">' + escapeHtml(err.message) + '</div>';
            setStatus('Error', 'error');
        }).finally(function () {
            isRunning = false;
            runBtn.disabled = false;
            runBtn.textContent = '▶ Run';
        });
    }

    function cancelRun() {
        if (worker) {
            worker.terminate();
            worker = TyrusWorker.init();
        }
        isRunning = false;
        var runBtn = document.getElementById('run-btn');
        runBtn.disabled = false;
        runBtn.textContent = '▶ Run';
        document.getElementById('output').innerHTML += '<div class="output-line info">\nExecution cancelled.</div>';
        setStatus('Cancelled', 'error');
    }

    function shareCode() {
        var code = editor.getValue();
        var shareBtn = document.getElementById('share-btn');

        if (!code.trim()) {
            showShareModal(null, 'No code to share.');
            return;
        }

        shareBtn.disabled = true;
        shareBtn.textContent = '\u23F3 Sharing';

        TyrusShare.share(code).then(function (url) {
            showShareModal(url, null);
        }).catch(function (err) {
            showShareModal(null, err.message);
        }).finally(function () {
            shareBtn.disabled = false;
            shareBtn.textContent = 'Share';
        });
    }

    function loadSharedCode(shortId) {
        setStatus('Loading shared code...', 'running');

        TyrusShare.load(shortId).then(function (code) {
            editor.setValue(code);
            setStatus('Ready', '');
        }).catch(function (err) {
            var output = document.getElementById('output');
            output.innerHTML = '<div class="output-line error">Failed to load shared code: ' + escapeHtml(err.message) + '</div>';
            setStatus('Error', 'error');
        });
    }

    function showShareModal(url, error) {
        var overlay = document.createElement('div');
        overlay.className = 'modal-overlay';

        if (error) {
            overlay.innerHTML =
                '<div class="modal">' +
                '<h2>Share Code</h2>' +
                '<p class="modal-error">' + escapeHtml(error) + '</p>' +
                '<div class="actions">' +
                '<button class="close-btn">Close</button>' +
                '</div>' +
                '</div>';
        } else {
            overlay.innerHTML =
                '<div class="modal">' +
                '<h2>Share Code</h2>' +
                '<input type="text" value="' + escapeHtml(url) + '" readonly id="share-url">' +
                '<div class="actions">' +
                '<button class="close-btn">Close</button>' +
                '<button class="copy-btn">Copy URL</button>' +
                '</div>' +
                '</div>';
        }

        document.body.appendChild(overlay);

        overlay.querySelector('.close-btn').addEventListener('click', function () {
            overlay.remove();
        });

        var copyBtn = overlay.querySelector('.copy-btn');
        if (copyBtn) {
            copyBtn.addEventListener('click', function () {
                navigator.clipboard.writeText(url).then(function () {
                    copyBtn.textContent = 'Copied!';
                    setTimeout(function () { copyBtn.textContent = 'Copy URL'; }, 2000);
                });
            });
        }

        overlay.addEventListener('click', function (e) {
            if (e.target === overlay) overlay.remove();
        });
    }

    function clearOutput() {
        document.getElementById('output').innerHTML = '';
        setStatus('Ready', '');
    }

    function toggleTheme() {
        var body = document.body;
        var current = body.getAttribute('data-theme');
        var next = current === 'light' ? 'dark' : 'light';
        body.setAttribute('data-theme', next);
        document.getElementById('theme-toggle').textContent = next === 'dark' ? '\u2600\uFE0F' : '\uD83C\uDF19';
        TyrusEditor.setTheme(next);
    }

    function setStatus(text, state) {
        var el = document.getElementById('status');
        el.textContent = text;
        el.className = 'status' + (state ? ' ' + state : '');
    }

    function escapeHtml(str) {
        var div = document.createElement('div');
        div.textContent = str;
        return div.innerHTML;
    }

    function initResizeHandle() {
        var handle = document.getElementById('resize-handle');
        var main = document.querySelector('main');
        var editorContainer = document.getElementById('editor-container');
        var outputContainer = document.getElementById('output-container');
        var dragging = false;

        handle.addEventListener('mousedown', function (e) {
            e.preventDefault();
            dragging = true;
            handle.classList.add('active');
            document.body.style.cursor = 'col-resize';
            document.body.style.userSelect = 'none';
        });

        document.addEventListener('mousemove', function (e) {
            if (!dragging) return;
            var rect = main.getBoundingClientRect();
            var x = e.clientX - rect.left;
            var total = rect.width;
            var handleW = handle.offsetWidth;
            var minEditor = 200;
            var minOutput = 250;
            var maxEditor = total - minOutput - handleW;

            var editorW = Math.max(minEditor, Math.min(maxEditor, x));
            var outputW = total - editorW - handleW;

            editorContainer.style.flex = 'none';
            editorContainer.style.width = editorW + 'px';
            outputContainer.style.flex = 'none';
            outputContainer.style.width = outputW + 'px';

            if (editor) editor.layout();
        });

        document.addEventListener('mouseup', function () {
            if (!dragging) return;
            dragging = false;
            handle.classList.remove('active');
            document.body.style.cursor = '';
            document.body.style.userSelect = '';
        });
    }

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', init);
    } else {
        init();
    }
})();
