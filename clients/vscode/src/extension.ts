import * as fs from 'node:fs';
import * as path from 'node:path';
import * as vscode from 'vscode';
import { LanguageClient, TransportKind } from 'vscode-languageclient/node';
import type { LanguageClientOptions, ServerOptions } from 'vscode-languageclient/node';
import { activateLegacy } from './legacy';

let client: LanguageClient | undefined;

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  activateLegacy(context);

  const command = serverPath(context);
  const serverOptions: ServerOptions = {
    run: { command, transport: TransportKind.stdio },
    debug: { command, transport: TransportKind.stdio },
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ language: 'erabasic' }],
    // Read again on every (re)start, so a restart picks up a changed setting.
    initializationOptions: () => ({ locale: diagnosticsLanguage() }),
  };

  client = new LanguageClient('erabasic', 'erabasic Language Server', serverOptions, clientOptions);
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration(async (e) => {
      // The server fixes the language of its messages at startup.
      if (e.affectsConfiguration('erabasic.diagnostics.language')) {
        await client?.restart();
      }
    }),
  );
  await client.start();
}

/** `erabasic.diagnostics.language`: `auto` lets the server follow the UI language (`InitializeParams.locale`). */
function diagnosticsLanguage(): string {
  return vscode.workspace.getConfiguration('erabasic').get<string>('diagnostics.language') ?? 'auto';
}

export function deactivate(): Thenable<void> | undefined {
  return client?.stop();
}

/**
 * Resolves the server executable: setting > dev build of this repo (Extension Development Host)
 * > binary bundled under `server/` (packaged by `cargo xtask dist`) > `PATH`.
 */
function serverPath(context: vscode.ExtensionContext): string {
  const configured = vscode.workspace.getConfiguration('erabasic').get<string>('server.path');
  if (configured) {
    return configured;
  }
  const exe = process.platform === 'win32' ? 'erabasic-ls.exe' : 'erabasic-ls';
  if (context.extensionMode === vscode.ExtensionMode.Development) {
    // clients/vscode -> repository root. Checked before `server/`, which may hold a stale
    // binary left over from an earlier `cargo xtask dist`.
    return path.join(context.extensionPath, '..', '..', 'target', 'debug', exe);
  }
  const bundled = path.join(context.extensionPath, 'server', exe);
  if (fs.existsSync(bundled)) {
    return bundled;
  }
  return 'erabasic-ls';
}
