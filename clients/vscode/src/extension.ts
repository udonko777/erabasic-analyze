import * as path from 'node:path';
import * as vscode from 'vscode';
import { LanguageClient, TransportKind } from 'vscode-languageclient/node';
import type { LanguageClientOptions, ServerOptions } from 'vscode-languageclient/node';

let client: LanguageClient | undefined;

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  const command = serverPath(context);
  const serverOptions: ServerOptions = {
    run: { command, transport: TransportKind.stdio },
    debug: { command, transport: TransportKind.stdio },
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ language: 'erabasic' }],
  };

  client = new LanguageClient('erabasic', 'erabasic Language Server', serverOptions, clientOptions);
  await client.start();
}

export function deactivate(): Thenable<void> | undefined {
  return client?.stop();
}

/** Resolves the server executable: setting > dev build of this repo > `PATH`. */
function serverPath(context: vscode.ExtensionContext): string {
  const configured = vscode.workspace.getConfiguration('erabasic').get<string>('server.path');
  if (configured) {
    return configured;
  }
  if (context.extensionMode === vscode.ExtensionMode.Development) {
    // clients/vscode -> repository root
    const exe = process.platform === 'win32' ? 'erabasic-ls.exe' : 'erabasic-ls';
    return path.join(context.extensionPath, '..', '..', 'target', 'debug', exe);
  }
  return 'erabasic-ls';
}
