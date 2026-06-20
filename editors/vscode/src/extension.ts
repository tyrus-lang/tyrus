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
    documentSelector: [{ scheme: "file", language: "rsts" }],
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher("**/*.rsts"),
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
      `Não foi possível iniciar o rsts Language Server: ${message}. ` +
        "Verifique rsts.server.path.",
    );
  }
}

export async function deactivate(): Promise<void> {
  await client?.stop();
  client = undefined;
}
