var TyrusEditor = (function () {
    var monacoEditor = null;

    function init(containerId) {
        return new Promise(function (resolve) {
            require.config({
                paths: { vs: 'https://cdn.jsdelivr.net/npm/monaco-editor@0.45.0/min/vs' }
            });

            require(['vs/editor/editor.main'], function () {
                var m = window.TyrusMonarch;

                monaco.languages.register({ id: 'tyrus' });

                monaco.languages.setMonarchTokensProvider('tyrus', {
                    keywords: m.keywords,
                    typeKeywords: m.typeKeywords,
                    literals: m.literals,
                    reserved: m.reserved,
                    operators: m.operators,
                    symbols: m.symbols,
                    tokenizer: m.tokenizer
                });

                monaco.editor.defineTheme('tyrus-dark', {
                    base: 'vs-dark',
                    inherit: true,
                    rules: [
                        { token: 'keyword', foreground: '569cd6' },
                        { token: 'type', foreground: '4ec9b0' },
                        { token: 'constant', foreground: '569cd6' },
                        { token: 'string', foreground: 'ce9178' },
                        { token: 'string.escape', foreground: 'd7ba7d' },
                        { token: 'number', foreground: 'b5cea8' },
                        { token: 'number.hex', foreground: 'b5cea8' },
                        { token: 'comment', foreground: '6a9955', fontStyle: 'italic' },
                        { token: 'operator', foreground: 'd4d4d4' },
                        { token: 'identifier', foreground: '9cdcfe' },
                    ],
                    colors: {
                        'editor.background': '#1e1e1e',
                        'editor.foreground': '#d4d4d4',
                        'editorLineNumber.foreground': '#858585',
                        'editorCursor.foreground': '#aeafad',
                    }
                });

                monaco.editor.defineTheme('tyrus-light', {
                    base: 'vs',
                    inherit: true,
                    rules: [
                        { token: 'keyword', foreground: '0000ff' },
                        { token: 'type', foreground: '267f99' },
                        { token: 'constant', foreground: '0000ff' },
                        { token: 'string', foreground: 'a31515' },
                        { token: 'string.escape', foreground: 'ee0000' },
                        { token: 'number', foreground: '098658' },
                        { token: 'number.hex', foreground: '098658' },
                        { token: 'comment', foreground: '008000', fontStyle: 'italic' },
                        { token: 'operator', foreground: '000000' },
                        { token: 'identifier', foreground: '001080' },
                    ],
                    colors: {
                        'editor.background': '#ffffff',
                        'editor.foreground': '#000000',
                        'editorLineNumber.foreground': '#237893',
                        'editorCursor.foreground': '#000000',
                    }
                });

                monacoEditor = monaco.editor.create(document.getElementById(containerId), {
                    value: '',
                    language: 'tyrus',
                    theme: 'tyrus-dark',
                    automaticLayout: true,
                    minimap: { enabled: false },
                    fontSize: 14,
                    fontFamily: "'Consolas', 'Monaco', 'Courier New', monospace",
                    tabSize: 4,
                    scrollBeyondLastLine: false,
                    renderWhitespace: 'selection',
                    bracketPairColorization: { enabled: true },
                    cursorBlinking: 'smooth',
                    smoothScrolling: true,
                    padding: { top: 10 },
                });

                resolve(monacoEditor);
            });
        });
    }

    function getEditor() {
        return monacoEditor;
    }

    function setTheme(theme) {
        if (monacoEditor) {
            monacoEditor.updateOptions({
                theme: theme === 'light' ? 'tyrus-light' : 'tyrus-dark'
            });
        }
    }

    return { init: init, getEditor: getEditor, setTheme: setTheme };
})();
