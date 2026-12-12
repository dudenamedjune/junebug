import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";
import { LanguageClient, LanguageClientOptions, ServerOptions, TransportKind } from "vscode-languageclient/node";

let client: LanguageClient | undefined;

export function activate(context: vscode.ExtensionContext): void {
  const serverOptions: ServerOptions = {
    command: resolveServer(),
    transport: TransportKind.stdio,
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ language: "junebug", scheme: "file" }],
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher("**/*.jb"),
    },
  };
  client = new LanguageClient("junebug", "Junebug", serverOptions, clientOptions);
  context.subscriptions.push({
    dispose: () => {
      void client?.stop();
    },
  });
  void client.start();
}

export function deactivate(): Thenable<void> | undefined {
  return client?.stop();
}

function resolveServer(): string {
  const configured = vscode.workspace.getConfiguration("junebug").get<string>("lspPath");
  if (configured && configured.trim().length > 0) {
    return configured.trim();
  }
  const names = process.platform === "win32" ? ["jb-lsp.exe"] : ["jb-lsp"];
  const candidates: string[] = [];
  for (const folder of vscode.workspace.workspaceFolders ?? []) {
    for (const name of names) {
      candidates.push(path.join(folder.uri.fsPath, "tools", "target", "debug", name));
      candidates.push(path.join(folder.uri.fsPath, "tools", "target", "release", name));
    }
  }
  if (process.env.HOME) {
    for (const name of names) {
      candidates.push(path.join(process.env.HOME, ".cargo", "bin", name));
    }
  }
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  return names[0];
}
