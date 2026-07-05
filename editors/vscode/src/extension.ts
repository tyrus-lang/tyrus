import * as vscode from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
} from "vscode-languageclient/node";

let client: LanguageClient | undefined;

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  const configuration = vscode.workspace.getConfiguration("rsts");
  const command = configuration.get<string>("server.path", "rsts");
  const serverOptions: ServerOptions = {
    command,
    args: ["lsp"],
    options: {
      cwd: vscode.workspace.workspaceFolders?.[0]?.uri.fsPath,
    },
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [
      { scheme: "file", language: "rsts" },
      // Env files use their own language for highlighting; the server also
      // provides typed diagnostics and `@` decorator completion for them.
      { scheme: "file", language: "rsts-env" },
    ],
    synchronize: {
      // Watch rsts sources plus env files and project config, so the server
      // reloads the env schema and re-analyzes when any of them changes.
      fileEvents: vscode.workspace.createFileSystemWatcher(
        "**/{*.rsts,.env,.env.*,rsts.json}",
      ),
    },
    // The server advertises document formatting (via rsts-fmt) only when this
    // is enabled, so `rsts.format.enable` keeps working through the LSP.
    initializationOptions: {
      formatEnable: configuration.get<boolean>("format.enable", true),
    },
    outputChannelName: "rsts Language Server",
  };

  client = new LanguageClient(
    "rstsLanguageServer",
    "rsts Language Server",
    serverOptions,
    clientOptions,
  );
  context.subscriptions.push(client);
  try {
    await client.start();
  } catch (error) {
    client = undefined;
    const message = error instanceof Error ? error.message : String(error);
    void vscode.window.showErrorMessage(
      `Could not start the rsts Language Server: ${message}. ` +
        "Check rsts.server.path.",
    );
  }
  // Formatting, diagnostics, hover, and completion are all provided by the
  // language server; the extension stays a thin client with no language logic.
}

export async function deactivate(): Promise<void> {
  await client?.stop();
  client = undefined;
}
