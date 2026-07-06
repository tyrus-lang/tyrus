//! Zed extension that starts the rsts language server. All language
//! intelligence (diagnostics, completion, rename, references, signature help,
//! semantic tokens, ...) comes from `rsts lsp`; this crate only launches it.

use zed_extension_api as zed;

struct RstsExtension;

impl zed::Extension for RstsExtension {
    fn new() -> Self {
        RstsExtension
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        // Use the `rsts` binary from the project's environment / PATH.
        let path = worktree
            .which("rsts")
            .ok_or_else(|| "`rsts` was not found in PATH".to_string())?;
        Ok(zed::Command {
            command: path,
            args: vec!["lsp".to_string()],
            env: worktree.shell_env(),
        })
    }
}

zed::register_extension!(RstsExtension);
