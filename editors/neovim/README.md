# rsts for Neovim

Neovim support for **rsts** reuses the same `rsts lsp` language server as the VS Code extension, so diagnostics, hover, completion, go to definition, find references, rename, signature help, inlay hints, formatting, and semantic-token highlighting all come from the compiler — nothing is reimplemented here.

This directory provides only the editor glue:

- `ftdetect/rsts.vim` — associates `*.rsts` with the `rsts` filetype;
- `syntax/rsts.vim` — base keyword/type/string highlighting. It is **generated** from the compiler lexicon by `cargo run -p xtask`; do not edit it by hand.

## Requirements

- Neovim 0.9+ (LSP semantic tokens are applied automatically from 0.9);
- the `rsts` executable on your `PATH` (build it with `./scripts/rsts`).

## Install

Point your plugin manager at this directory, or add it to the runtime path directly. With [lazy.nvim](https://github.com/folke/lazy.nvim):

```lua
{ dir = "/path/to/rsts/editors/neovim" }
```

Or without a plugin manager, in `init.lua`:

```lua
vim.opt.runtimepath:append("/path/to/rsts/editors/neovim")
```

## Start the language server

On Neovim 0.11+ (built-in `vim.lsp.config`):

```lua
vim.lsp.config.rsts = {
  cmd = { "rsts", "lsp" },
  filetypes = { "rsts" },
  root_markers = { "rsts.json", ".git" },
}
vim.lsp.enable("rsts")
```

On older Neovim, start it per buffer:

```lua
vim.api.nvim_create_autocmd("FileType", {
  pattern = "rsts",
  callback = function(args)
    vim.lsp.start({
      name = "rsts",
      cmd = { "rsts", "lsp" },
      root_dir = vim.fs.root(args.buf, { "rsts.json", ".git" }),
    })
  end,
})
```

With the server attached you get the full feature set over LSP, including project-wide **rename** (`vim.lsp.buf.rename()`) and **references** (`vim.lsp.buf.references()`). Formatting uses `vim.lsp.buf.format()`.

## How to test

1. Build the compiler and language server, and put `rsts` on your `PATH`: run `./scripts/rsts` from the repo root.
2. Regenerate the editor artifacts (only needed after changing the lexicon/grammar): `./scripts/editors`.
3. Add `editors/neovim` to the runtime path and register the server (snippets above), then open a real example, e.g. `nvim ../hello-rsts/src/bitwise/examples.rsts`.
4. Check: keywords/types/strings are colored (from `syntax/rsts.vim`); `K` shows hover types; `<C-x><C-o>` or your completion shows symbols; errors underline; `:lua vim.lsp.buf.rename()` renames across files; `:lua vim.lsp.buf.references()` lists uses.
