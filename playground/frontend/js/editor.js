var TyrusEditor = (function () {
    var monacoEditor = null;
    var tokensProviders = { dark: null, light: null };

    function init(containerId) {
        return new Promise(function (resolve, reject) {
            var loadTimeout = setTimeout(function () {
                reject(new Error('Monaco Editor failed to load. The vendored vs/ bundle may be missing or corrupted.'));
            }, 15000);

            require.config({
                paths: { vs: 'vs' }
            });

            require(['vs/editor/editor.main'], function () {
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

                Promise.all([
                    TyrusTextmate.buildForTheme('dark'),
                    TyrusTextmate.buildForTheme('light')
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

                    resolve(monacoEditor);
                }, reject);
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
        if (!monacoEditor) return;
        var name = theme === 'light' ? 'light' : 'dark';
        if (tokensProviders[name]) {
            monaco.languages.setTokensProvider('tyrus', tokensProviders[name]);
        }
        monacoEditor.updateOptions({
            theme: name === 'light' ? 'tyrus-light' : 'tyrus-dark'
        });
    }

    return { init: init, getEditor: getEditor, setTheme: setTheme };
})();
