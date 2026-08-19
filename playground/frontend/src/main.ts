import '../css/styles.css';
import * as TyrusEditor from './editor.js';
import * as TyrusExamples from './examples.js';
import * as TyrusWorker from './worker.js';
import * as TyrusShare from './share.js';
import type { TyrusWorkerHandle } from './worker.js';
import type * as monaco from 'monaco-editor/editor/editor.api';

function $<T extends HTMLElement>(id: string): T {
    const el = document.getElementById(id);
    if (!el) {
        throw new Error('Expected element #' + id + ' to exist in index.html');
    }
    return el as T;
}

let editor: monaco.editor.IStandaloneCodeEditor | null = null;
let worker: TyrusWorkerHandle | null = null;
let isRunning = false;

function init(): void {
    setStatus('Loading editor...', 'running');

    TyrusEditor.init('editor')
        .then((ed) => {
            editor = ed;
            TyrusExamples.load('examples');

            worker = TyrusWorker.init();

            $('run-btn').addEventListener('click', () => {
                if (isRunning) {
                    cancelRun();
                } else {
                    runCode();
                }
            });
            $('share-btn').addEventListener('click', shareCode);
            $('theme-toggle').addEventListener('click', toggleTheme);
            $('clear-btn').addEventListener('click', clearOutput);

            document.addEventListener('keydown', (e) => {
                if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
                    e.preventDefault();
                    if (!isRunning) runCode();
                    return;
                }
                if (e.key === 'Escape' && isRunning) {
                    e.preventDefault();
                    cancelRun();
                }
            });

            initResizeHandle();

            const params = new URLSearchParams(window.location.search);
            const shortId = params.get('id');

            if (shortId) {
                loadSharedCode(shortId);
            } else {
                setStatus('Ready', '');
            }
        })
        .catch((err: Error) => {
            setStatus('Error: ' + err.message, 'error');
            console.error('Failed to initialize editor:', err);
        });
}

interface CompileDiagnostic {
    code?: string;
    message: string;
}

function parseCompileError(response: Response): Promise<Error> {
    return response
        .json()
        .then((data: { diagnostics?: CompileDiagnostic[]; error?: string }) => {
            if (Array.isArray(data.diagnostics) && data.diagnostics.length) {
                return new Error(data.diagnostics.map((d) => (d.code ? d.code + ': ' : '') + d.message).join('\n'));
            }
            return new Error(data.error || 'Compilation failed');
        })
        .catch(() => new Error('Compilation failed'));
}

function runCode(): void {
    if (isRunning || !editor || !worker) return;

    const code = editor.getValue();
    const output = $<HTMLDivElement>('output');
    const runBtn = $<HTMLButtonElement>('run-btn');
    const activeWorker = worker;

    if (!code.trim()) {
        output.innerHTML = '<div class="output-line info">No code to run.</div>';
        return;
    }

    isRunning = true;
    runBtn.disabled = false;
    runBtn.textContent = '⏹ Cancel';
    output.innerHTML = '<div class="output-line info">Compiling...</div>';
    setStatus('Compiling...', 'running');

    fetch('/api/playground/compile', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code }),
    })
        .then((response) => {
            if (!response.ok) {
                return parseCompileError(response).then((err) => {
                    throw err;
                });
            }
            return response;
        })
        .then((response) => {
            if (!isRunning) return null; // cancelled while compiling

            output.innerHTML = '<div class="output-line info">Running...</div>';
            setStatus('Running...', 'running');

            // Transfer the stream so the Worker can WebAssembly.compileStreaming()
            // it directly, instead of the Worker making its own network request.
            const stream = response.body;
            if (!stream) {
                throw new Error('Compile response had no body');
            }
            return activeWorker.postMessage({ type: 'run', stream }, [stream], TyrusWorker.RUN_TIMEOUT_MS);
        })
        .then((execResult) => {
            if (!execResult) return;

            let html = '';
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
        })
        .catch((err: Error) => {
            if (!isRunning) return; // already reported by cancelRun()
            output.innerHTML = '<div class="output-line error">' + escapeHtml(err.message) + '</div>';
            setStatus('Error', 'error');
        })
        .finally(() => {
            isRunning = false;
            runBtn.disabled = false;
            runBtn.textContent = '▶ Run';
        });
}

function cancelRun(): void {
    if (!isRunning) return;
    isRunning = false;
    if (worker) worker.reset();
    const runBtn = $<HTMLButtonElement>('run-btn');
    runBtn.disabled = false;
    runBtn.textContent = '▶ Run';
    $('output').innerHTML += '<div class="output-line info">Execution cancelled.</div>';
    setStatus('Cancelled', 'error');
}

function shareCode(): void {
    if (!editor) return;
    const code = editor.getValue();
    const shareBtn = $<HTMLButtonElement>('share-btn');

    if (!code.trim()) {
        showShareModal(null, 'No code to share.');
        return;
    }

    shareBtn.disabled = true;
    shareBtn.textContent = '⏳ Sharing';

    TyrusShare.share(code)
        .then((url) => {
            showShareModal(url, null);
        })
        .catch((err: Error) => {
            showShareModal(null, err.message);
        })
        .finally(() => {
            shareBtn.disabled = false;
            shareBtn.textContent = 'Share';
        });
}

function loadSharedCode(shortId: string): void {
    setStatus('Loading shared code...', 'running');

    TyrusShare.load(shortId)
        .then((code) => {
            editor?.setValue(code);
            setStatus('Ready', '');
        })
        .catch((err: Error) => {
            const output = $('output');
            output.innerHTML = '<div class="output-line error">Failed to load shared code: ' + escapeHtml(err.message) + '</div>';
            setStatus('Error', 'error');
        });
}

function showShareModal(url: string | null, error: string | null): void {
    const overlay = document.createElement('div');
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
            '<input type="text" value="' + escapeHtml(url ?? '') + '" readonly id="share-url">' +
            '<div class="actions">' +
            '<button class="close-btn">Close</button>' +
            '<button class="copy-btn">Copy URL</button>' +
            '</div>' +
            '</div>';
    }

    document.body.appendChild(overlay);

    overlay.querySelector('.close-btn')?.addEventListener('click', () => {
        overlay.remove();
    });

    const copyBtn = overlay.querySelector<HTMLButtonElement>('.copy-btn');
    if (copyBtn && url) {
        copyBtn.addEventListener('click', () => {
            navigator.clipboard.writeText(url).then(() => {
                copyBtn.textContent = 'Copied!';
                setTimeout(() => {
                    copyBtn.textContent = 'Copy URL';
                }, 2000);
            });
        });
    }

    overlay.addEventListener('click', (e) => {
        if (e.target === overlay) overlay.remove();
    });
}

function clearOutput(): void {
    $('output').innerHTML = '';
    setStatus('Ready', '');
}

function toggleTheme(): void {
    const body = document.body;
    const current = body.getAttribute('data-theme');
    const next = current === 'light' ? 'dark' : 'light';
    body.setAttribute('data-theme', next);
    $('theme-toggle').textContent = next === 'dark' ? '☀️' : '🌙';
    TyrusEditor.setTheme(next);
}

function setStatus(text: string, state: string): void {
    const el = $('status');
    el.textContent = text;
    el.className = 'status' + (state ? ' ' + state : '');
}

function escapeHtml(str: string): string {
    const div = document.createElement('div');
    div.textContent = str;
    return div.innerHTML;
}

function initResizeHandle(): void {
    const handle = $('resize-handle');
    const main = document.querySelector<HTMLElement>('main');
    const editorContainer = $('editor-container');
    const outputContainer = $('output-container');
    let dragging = false;

    if (!main) return;

    handle.addEventListener('mousedown', (e) => {
        e.preventDefault();
        dragging = true;
        handle.classList.add('active');
        document.body.style.cursor = 'col-resize';
        document.body.style.userSelect = 'none';
    });

    document.addEventListener('mousemove', (e) => {
        if (!dragging) return;
        const rect = main.getBoundingClientRect();
        const x = e.clientX - rect.left;
        const total = rect.width;
        const handleW = handle.offsetWidth;
        const minEditor = 200;
        const minOutput = 250;
        const maxEditor = total - minOutput - handleW;

        const editorW = Math.max(minEditor, Math.min(maxEditor, x));
        const outputW = total - editorW - handleW;

        editorContainer.style.flex = 'none';
        editorContainer.style.width = editorW + 'px';
        outputContainer.style.flex = 'none';
        outputContainer.style.width = outputW + 'px';

        if (editor) editor.layout();
    });

    document.addEventListener('mouseup', () => {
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
