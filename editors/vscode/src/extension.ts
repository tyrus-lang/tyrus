import * as vscode from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
} from "vscode-languageclient/node";

let client: LanguageClient | undefined;

const errorLineDecoration = vscode.window.createTextEditorDecorationType({
  isWholeLine: true,
  backgroundColor: "rgba(255, 64, 64, 0.14)",
  overviewRulerColor: "rgba(255, 64, 64, 0.85)",
  overviewRulerLane: vscode.OverviewRulerLane.Full,
});

const warningLineDecoration = vscode.window.createTextEditorDecorationType({
  isWholeLine: true,
  backgroundColor: "rgba(255, 190, 0, 0.12)",
  overviewRulerColor: "rgba(255, 190, 0, 0.85)",
  overviewRulerLane: vscode.OverviewRulerLane.Full,
});

function supportsDiagnosticDecoration(document: vscode.TextDocument): boolean {
  return document.languageId === "tyrus" || document.languageId === "tyrus-env";
}

function updateDiagnosticDecorations(editor: vscode.TextEditor): void {
  const enabled = vscode.workspace
    .getConfiguration("tyrus", editor.document.uri)
    .get<boolean>("diagnostics.highlightWholeLine", true);
  if (!enabled || !supportsDiagnosticDecoration(editor.document)) {
    editor.setDecorations(errorLineDecoration, []);
    editor.setDecorations(warningLineDecoration, []);
    return;
  }

  const errorLines = new Set<number>();
  const warningLines = new Set<number>();
  for (const diagnostic of vscode.languages.getDiagnostics(editor.document.uri)) {
    const line = Math.min(
      diagnostic.range.start.line,
      Math.max(editor.document.lineCount - 1, 0),
    );
    if (diagnostic.severity === vscode.DiagnosticSeverity.Error) {
      errorLines.add(line);
      warningLines.delete(line);
    } else if (
      diagnostic.severity === vscode.DiagnosticSeverity.Warning &&
      !errorLines.has(line)
    ) {
      warningLines.add(line);
    }
  }

  const ranges = (lines: Set<number>): vscode.Range[] =>
    [...lines]
      .sort((left, right) => left - right)
      .map((line) => editor.document.lineAt(line).range);
  editor.setDecorations(errorLineDecoration, ranges(errorLines));
  editor.setDecorations(warningLineDecoration, ranges(warningLines));
}

function updateVisibleDiagnosticDecorations(): void {
  for (const editor of vscode.window.visibleTextEditors) {
    updateDiagnosticDecorations(editor);
  }
}

// Shapes of the WorkspaceEdit the language server serializes into Quick Fix
// code lens command arguments. Command arguments cross the wire as plain
// protocol JSON, so the client converts them itself.
interface LspPosition {
  line: number;
  character: number;
}

interface LspTextEdit {
  range: { start: LspPosition; end: LspPosition };
  newText: string;
}

interface LspWorkspaceEdit {
  changes?: Record<string, LspTextEdit[]>;
  documentChanges?: {
    textDocument: { uri: string };
    edits: LspTextEdit[];
  }[];
}

function isLspTextEdit(value: unknown): value is LspTextEdit {
  if (!value || typeof value !== "object") {
    return false;
  }
  const candidate = value as Partial<LspTextEdit>;
  return (
    typeof candidate.newText === "string" &&
    !!candidate.range &&
    typeof candidate.range.start?.line === "number" &&
    typeof candidate.range.end?.line === "number"
  );
}

// Maps an LSP TextEdit onto the document. A full-range replace covers plain
// edits and pure insertions (empty range) alike; the server produces no
// create/rename/delete document changes today, and those are skipped safely.
function applyLspTextEdits(
  edit: vscode.WorkspaceEdit,
  uri: vscode.Uri,
  textEdits: unknown[],
): void {
  for (const change of textEdits) {
    if (!isLspTextEdit(change)) {
      continue;
    }
    edit.replace(
      uri,
      new vscode.Range(
        new vscode.Position(change.range.start.line, change.range.start.character),
        new vscode.Position(change.range.end.line, change.range.end.character),
      ),
      change.newText,
    );
  }
}

function workspaceEditFromLsp(value: unknown): vscode.WorkspaceEdit | undefined {
  if (!value || typeof value !== "object") {
    return undefined;
  }
  const raw = value as LspWorkspaceEdit;
  const edit = new vscode.WorkspaceEdit();
  if (raw.changes) {
    for (const [uriString, textEdits] of Object.entries(raw.changes)) {
      if (!Array.isArray(textEdits)) {
        continue;
      }
      applyLspTextEdits(edit, vscode.Uri.parse(uriString), textEdits);
    }
  }
  if (Array.isArray(raw.documentChanges)) {
    for (const change of raw.documentChanges) {
      if (!change || typeof change !== "object") {
        continue;
      }
      const candidate = change as {
        textDocument?: { uri?: unknown };
        edits?: unknown;
      };
      if (
        typeof candidate.textDocument?.uri === "string" &&
        Array.isArray(candidate.edits)
      ) {
        applyLspTextEdits(
          edit,
          vscode.Uri.parse(candidate.textDocument.uri),
          candidate.edits,
        );
      }
    }
  }
  return edit;
}

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  const configuration = vscode.workspace.getConfiguration("tyrus");
  const command = configuration.get<string>("server.path", "tyrus");
  const serverOptions: ServerOptions = {
    command,
    args: ["lsp"],
    options: {
      cwd: vscode.workspace.workspaceFolders?.[0]?.uri.fsPath,
    },
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [
      { scheme: "file", language: "tyrus" },
      // Env files use their own language for highlighting; the server also
      // provides typed diagnostics and `@` decorator completion for them.
      { scheme: "file", language: "tyrus-env" },
    ],
    synchronize: {
      // Watch tyrus sources plus env files and project config, so the server
      // reloads the env schema and re-analyzes when any of them changes.
      fileEvents: vscode.workspace.createFileSystemWatcher(
        "**/{*.tyr,.env,.env.*,tyrus.json}",
      ),
    },
    // The server advertises document formatting (via tyrus-fmt) only when this
    // is enabled, so `tyrus.format.enable` keeps working through the LSP.
    // The same applies to Quick Fix code lenses behind
    // `tyrus.codeLens.quickFixes.enable`.
    initializationOptions: {
      formatEnable: configuration.get<boolean>("format.enable", true),
      codeLensQuickFixesEnable: configuration.get<boolean>(
        "codeLens.quickFixes.enable",
        true,
      ),
    },
    outputChannelName: "tyrus Language Server",
  };

  client = new LanguageClient(
    "tyrusLanguageServer",
    "tyrus Language Server",
    serverOptions,
    clientOptions,
  );
  context.subscriptions.push(
    client,
    errorLineDecoration,
    warningLineDecoration,
    vscode.languages.onDidChangeDiagnostics((event) => {
      const changed = new Set(event.uris.map((uri) => uri.toString()));
      for (const editor of vscode.window.visibleTextEditors) {
        if (changed.has(editor.document.uri.toString())) {
          updateDiagnosticDecorations(editor);
        }
      }
    }),
    vscode.window.onDidChangeVisibleTextEditors(() => {
      updateVisibleDiagnosticDecorations();
    }),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("tyrus.diagnostics.highlightWholeLine")) {
        updateVisibleDiagnosticDecorations();
      }
    }),
    // Applies the edit carried by a Quick Fix code lens. The argument arrives
    // as protocol JSON from `textDocument/codeLens`, never as a revived
    // vscode.WorkspaceEdit, hence the explicit conversion.
    vscode.commands.registerCommand("tyrus.applyFix", async (edit?: unknown) => {
      const workspaceEdit = workspaceEditFromLsp(edit);
      if (!workspaceEdit) {
        return;
      }
      await vscode.workspace.applyEdit(workspaceEdit);
    }),
  );
  try {
    await client.start();
  } catch (error) {
    client = undefined;
    const message = error instanceof Error ? error.message : String(error);
    void vscode.window.showErrorMessage(
      `Could not start the tyrus Language Server: ${message}. ` +
        "Check tyrus.server.path.",
    );
  }
  updateVisibleDiagnosticDecorations();
  // Formatting, diagnostics, hover, and completion are all provided by the
  // language server; the extension stays a thin client with no language logic.
}

export async function deactivate(): Promise<void> {
  await client?.stop();
  client = undefined;
}
