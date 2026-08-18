// Tokenizes Tyrus source for Monaco using the real generated TextMate grammar
// (grammars/tyrus.tmLanguage.json, synced from editors/vscode/syntaxes/ by
// scripts/editors) and a vendored copy of a real VS Code color theme, via
// vscode-textmate + vscode-oniguruma. This gives the Playground the exact
// same colors VS Code itself would produce for the grammar, instead of a
// hand-picked palette applied to a hand-rolled tokenizer.
window.TyrusTextmate = (function () {
    var GRAMMAR_SCOPE = 'source.tyr';
    var GRAMMAR_URL = 'grammars/tyrus.tmLanguage.json';
    var ONIGURUMA_WASM_URL = 'vendor/vscode-oniguruma/onig.wasm';
    // Same themes docs/.vitepress/config.mts uses for code blocks (`markdown.theme`),
    // vendored from the real VS Code / Shiki theme files so colors match exactly.
    var THEME_URLS = {
        dark: 'vendor/themes/monokai.json',
        light: 'vendor/themes/light-plus.json'
    };

    // Bit layout of vscode-textmate's encoded token metadata (StackElementMetadata),
    // copied from node_modules/vscode-textmate/release/main.js: getForeground/getFontStyle.
    var FONT_STYLE_MASK = 30720; // bits 11-14
    var FONT_STYLE_OFFSET = 11;
    var FOREGROUND_MASK = 16744448; // bits 15-23
    var FOREGROUND_OFFSET = 15;
    var FONT_STYLE_COMBINATIONS = 16; // 4 flag bits (italic, bold, underline, strikethrough)

    var onigLibPromise = null;
    function loadOnigLib() {
        if (!onigLibPromise) {
            onigLibPromise = fetch(ONIGURUMA_WASM_URL)
                .then(function (response) { return onig.loadWASM(response); })
                .then(function () {
                    return {
                        createOnigScanner: onig.createOnigScanner,
                        createOnigString: onig.createOnigString
                    };
                });
        }
        return onigLibPromise;
    }

    var grammarJsonPromise = null;
    function loadGrammarJson() {
        if (!grammarJsonPromise) {
            grammarJsonPromise = fetch(GRAMMAR_URL).then(function (response) { return response.json(); });
        }
        return grammarJsonPromise;
    }

    function loadThemeJson(themeName) {
        return fetch(THEME_URLS[themeName]).then(function (response) { return response.json(); });
    }

    // vscode-textmate's Registry expects the classic tmTheme shape
    // (`{ name, settings: IRawThemeSetting[] }`), not the VS Code color
    // theme JSON shape (`{ name, colors, tokenColors }`) our vendored theme
    // files use. tokenColors entries already match IRawThemeSetting, so only
    // the scope-less default (editor.foreground/background) needs adding.
    function toRawTheme(vsCodeTheme) {
        var colors = vsCodeTheme.colors || {};
        var defaultSetting = {
            settings: {
                foreground: colors['editor.foreground'],
                background: colors['editor.background']
            }
        };
        return {
            name: vsCodeTheme.name,
            settings: [defaultSetting].concat(vsCodeTheme.tokenColors || [])
        };
    }

    function fontStyleToString(fontStyle) {
        var parts = [];
        if (fontStyle & 1) parts.push('italic');
        if (fontStyle & 2) parts.push('bold');
        if (fontStyle & 4) parts.push('underline');
        if (fontStyle & 8) parts.push('strikethrough');
        return parts.join(' ');
    }

    function tokenName(foregroundId, fontStyle) {
        return 'mtc' + foregroundId + '-' + fontStyle;
    }

    function buildThemeRules(colorMap, defaultForeground) {
        var rules = [{ token: '', foreground: defaultForeground }];
        for (var colorId = 1; colorId < colorMap.length; colorId++) {
            var color = colorMap[colorId];
            if (!color) continue;
            var hex = color.replace('#', '');
            for (var fontStyle = 0; fontStyle < FONT_STYLE_COMBINATIONS; fontStyle++) {
                rules.push({
                    token: tokenName(colorId, fontStyle),
                    foreground: hex,
                    fontStyle: fontStyleToString(fontStyle)
                });
            }
        }
        return rules;
    }

    // Builds a Monaco IStandaloneThemeData + a TokensProvider for one VS Code
    // theme. Returns a fresh Registry/Grammar pair per theme so that toggling
    // dark/light never invalidates a `ruleStack` produced under the other theme.
    function buildForTheme(themeName) {
        return Promise.all([loadOnigLib(), loadGrammarJson(), loadThemeJson(themeName)]).then(function (loaded) {
            var onigLib = loaded[0];
            var rawGrammar = loaded[1];
            var rawTheme = loaded[2];

            var registry = new vscodetextmate.Registry({
                onigLib: Promise.resolve(onigLib),
                loadGrammar: function (scopeName) {
                    return Promise.resolve(scopeName === GRAMMAR_SCOPE ? rawGrammar : null);
                },
                theme: toRawTheme(rawTheme)
            });

            return registry.loadGrammar(GRAMMAR_SCOPE).then(function (grammar) {
                var colorMap = registry.getColorMap();
                var defaultForeground = (rawTheme.colors && rawTheme.colors['editor.foreground']) || colorMap[1] || '#000000';

                var themeData = {
                    base: themeName === 'light' ? 'vs' : 'vs-dark',
                    inherit: false,
                    rules: buildThemeRules(colorMap, defaultForeground.replace('#', '')),
                    colors: rawTheme.colors || {}
                };

                var tokensProvider = {
                    getInitialState: function () {
                        return vscodetextmate.INITIAL;
                    },
                    tokenize: function (line, state) {
                        var result = grammar.tokenizeLine2(line, state);
                        var tokens = [];
                        for (var i = 0; i < result.tokens.length; i += 2) {
                            var startIndex = result.tokens[i];
                            var metadata = result.tokens[i + 1];
                            var foregroundId = (metadata & FOREGROUND_MASK) >>> FOREGROUND_OFFSET;
                            var fontStyle = (metadata & FONT_STYLE_MASK) >>> FONT_STYLE_OFFSET;
                            tokens.push({
                                startIndex: startIndex,
                                scopes: foregroundId ? tokenName(foregroundId, fontStyle) : ''
                            });
                        }
                        return { tokens: tokens, endState: result.ruleStack };
                    }
                };

                return { themeData: themeData, tokensProvider: tokensProvider };
            });
        });
    }

    return { buildForTheme: buildForTheme };
})();
