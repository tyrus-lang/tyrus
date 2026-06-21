import * as vscode from "vscode";
import * as path from "path";
import * as cp from "child_process";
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
      `Could not start the rsts Language Server: ${message}. ` +
        "Check rsts.server.path.",
    );
  }

  // Register the formatter provider
  if (configuration.get<boolean>("format.enable", true)) {
    context.subscriptions.push(
      vscode.languages.registerDocumentFormattingEditProvider("rsts", {
        async provideDocumentFormattingEdits(
          document: vscode.TextDocument,
        ): Promise<vscode.TextEdit[]> {
          const rstsPath = configuration.get<string>("server.path", "rsts");
          const text = document.getText();
          const filePath = document.uri.fsPath;

          try {
            const formatted = await runFormatter(rstsPath, filePath);
            if (formatted === text) {
              return [];
            }
            const fullRange = new vscode.Range(
              document.positionAt(0),
              document.positionAt(text.length),
            );
            return [vscode.TextEdit.replace(fullRange, formatted)];
          } catch (err) {
            const message = err instanceof Error ? err.message : String(err);
            console.error(`rsts fmt failed: ${message}`);
            return [];
          }
        },
      }),
    );
  }
}

export async function deactivate(): Promise<void> {
  await client?.stop();
  client = undefined;
}

function runFormatter(rstsPath: string, filePath: string): Promise<string> {
  return new Promise((resolve, reject) => {
    const cwd =
      vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ??
      path.dirname(filePath);
    const proc = cp.spawn(rstsPath, ["fmt", "--stdout", filePath], {
      cwd,
      stdio: ["ignore", "pipe", "pipe"],
    });

    let stdout = "";
    let stderr = "";

    proc.stdout.on("data", (chunk: Buffer) => {
      stdout += chunk.toString();
    });

    proc.stderr.on("data", (chunk: Buffer) => {
      stderr += chunk.toString();
    });

    proc.on("close", (code: number | null) => {
      if (code !== 0) {
        reject(new Error(stderr.trim() || `rsts fmt exited with code ${code}`));
        return;
      }
      resolve(stdout);
    });

    proc.on("error", (err: Error) => {
      reject(err);
    });
  });
}
