import * as monaco from 'monaco-editor/editor/editor.api';
import EditorWorker from 'monaco-editor/editor/editor.worker?worker';
import { buildForTheme } from './tyrus-textmate.js';

// Tyrus has no dedicated Monaco language service (no completion/diagnostics
// worker) — only the base editor worker is needed for core editing features
// (indentation, bracket matching). Syntax highlighting comes from the
// TextMate tokenizer built in tyrus-textmate.js, not a language worker.
self.MonacoEnvironment = {
    getWorker() {
        return new EditorWorker();
    }
};

var monacoEditor = null;
var tokensProviders = { dark: null, light: null };

export function init(containerId) {
    monaco.languages.register({ id: 'tyrus' });
    monaco.languages.setLanguageConfiguration('tyrus', {
        brackets: [
            ['{', '}'],
            ['[', ']'],
            ['(', ')'],
        ],
        autoClosingPairs: [
            { open: '{', close: '}' },
            { open: '[', close: ']' },
            { open: '(', close: ')' },
            { open: '"', close: '"' },
            { open: "'", close: "'" },
            { open: '`', close: '`' },
        ],
        surroundingPairs: [
            { open: '{', close: '}' },
            { open: '[', close: ']' },
            { open: '(', close: ')' },
            { open: '"', close: '"' },
            { open: "'", close: "'" },
            { open: '`', close: '`' },
        ],
    });

    return Promise.all([
        buildForTheme('dark'),
        buildForTheme('light')
    ]).then(function (results) {
        tokensProviders.dark = results[0].tokensProvider;
        tokensProviders.light = results[1].tokensProvider;

        monaco.editor.defineTheme('tyrus-dark', results[0].themeData);
        monaco.editor.defineTheme('tyrus-light', results[1].themeData);
        monaco.languages.setTokensProvider('tyrus', tokensProviders.dark);

        monacoEditor = monaco.editor.create(document.getElementById(containerId), {
            value: '',
            language: 'tyrus',
            theme: 'tyrus-dark',
            automaticLayout: true,
            minimap: { enabled: false },
            fontSize: 14,
            fontFamily: "'JetBrains Mono', 'Consolas', 'Monaco', 'Courier New', monospace",
            tabSize: 4,
            scrollBeyondLastLine: false,
            renderWhitespace: 'selection',
            bracketPairColorization: { enabled: true },
            cursorBlinking: 'smooth',
            smoothScrolling: true,
            padding: { top: 10 },
        });

        return monacoEditor;
    });
}

export function getEditor() {
    return monacoEditor;
}

export function setTheme(theme) {
    if (!monacoEditor) return;
    var name = theme === 'light' ? 'light' : 'dark';
    if (tokensProviders[name]) {
        monaco.languages.setTokensProvider('tyrus', tokensProviders[name]);
    }
    monacoEditor.updateOptions({
        theme: name === 'light' ? 'tyrus-light' : 'tyrus-dark'
    });
}
