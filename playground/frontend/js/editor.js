var TyrusEditor = (function () {
    var monacoEditor = null;

    function init(containerId) {
        return new Promise(function (resolve, reject) {
            var loadTimeout = setTimeout(function () {
                reject(new Error('Monaco Editor failed to load from CDN. Check your internet connection.'));
            }, 15000);

            require.config({
                paths: { vs: 'vs' }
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
                        { token: 'keyword', foreground: 'f92672' },
                        { token: 'type', foreground: '66d9ef' },
                        { token: 'constant', foreground: 'ae81ff' },
                        { token: 'string', foreground: 'e6db74' },
                        { token: 'string.escape', foreground: 'e6db74' },
                        { token: 'number', foreground: 'ae81ff' },
                        { token: 'number.hex', foreground: 'ae81ff' },
                        { token: 'comment', foreground: '75715e', fontStyle: 'italic' },
                        { token: 'operator', foreground: 'f92672' },
                        { token: 'identifier', foreground: 'f8f8f2' },
                    ],
                    colors: {
                        'editor.background': '#272822',
                        'editor.foreground': '#f8f8f2',
                        'editorLineNumber.foreground': '#90908a',
                        'editorCursor.foreground': '#f8f8f2',
                    }
                });

                monaco.editor.defineTheme('tyrus-light', {
                    base: 'vs',
                    inherit: true,
                    rules: [
                        { token: 'keyword', foreground: 'f92672' },
                        { token: 'type', foreground: '66d9ef' },
                        { token: 'constant', foreground: 'ae81ff' },
                        { token: 'string', foreground: 'e6db74' },
                        { token: 'string.escape', foreground: 'e6db74' },
                        { token: 'number', foreground: 'ae81ff' },
                        { token: 'number.hex', foreground: 'ae81ff' },
                        { token: 'comment', foreground: '75715e', fontStyle: 'italic' },
                        { token: 'operator', foreground: 'f92672' },
                        { token: 'identifier', foreground: '272822' },
                    ],
                    colors: {
                        'editor.background': '#f8f8f2',
                        'editor.foreground': '#272822',
                        'editorLineNumber.foreground': '#90908a',
                        'editorCursor.foreground': '#272822',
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

            require.onerror = function (err) {
                clearTimeout(loadTimeout);
                reject(new Error('Failed to load Monaco Editor: ' + (err.message || err)));
            };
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
