// Client-side language features ported from vscode-erabasic (MIT, see THIRD-PARTY-NOTICES.txt).
// They stand in until erabasic-ls implements the same features.
import * as vscode from 'vscode';
import type {
  CancellationToken,
  CompletionItem,
  CompletionItemProvider,
  Definition,
  DefinitionProvider,
  DocumentSelector,
  DocumentSymbolProvider,
  ExtensionContext,
  Position,
  SymbolInformation,
  TextDocument,
  WorkspaceSymbolProvider,
} from 'vscode';

import {
  CompletionItemRepository,
  declToCompletionItem,
  GetBuiltinComplationItems,
} from './completion';
import { DeclarationProvider, readDeclarations } from './declaration';
import { DefinitionRepository } from './definition';
import { EraHoverProvider } from './hover';
import { EraBasicOption } from './options';
import { readSymbolInformations, SymbolInformationRepository } from './symbol';

export function activateLegacy(context: ExtensionContext): void {
  const selector: DocumentSelector = { language: 'erabasic' };
  const provider = new DeclarationProvider(context);
  context.subscriptions.push(
    provider,
    vscode.languages.registerCompletionItemProvider(
      selector,
      new EraBasicCompletionItemProvider(provider),
    ),
    vscode.languages.registerDefinitionProvider(selector, new EraBasicDefinitionProvider(provider)),
    vscode.languages.registerDocumentSymbolProvider(selector, new EraBasicDocumentSymbolProvider()),
    vscode.languages.registerWorkspaceSymbolProvider(new EraBasicWorkspaceSymbolProvider(provider)),
    vscode.languages.registerHoverProvider(selector, new EraHoverProvider(provider)),
  );
}

class EraBasicCompletionItemProvider implements CompletionItemProvider {
  private repo: CompletionItemRepository;
  private options = new EraBasicOption();

  constructor(provider: DeclarationProvider) {
    this.repo = new CompletionItemRepository(provider);
  }

  public provideCompletionItems(
    document: TextDocument,
    position: Position,
    _token: CancellationToken,
  ): Promise<CompletionItem[]> {
    if (!this.options.completionWorkspaceSymbols) {
      return Promise.resolve(
        GetBuiltinComplationItems().concat(
          readDeclarations(document.getText())
            .filter((d) => d.visible(position))
            .map((d) => declToCompletionItem(d)),
        ),
      );
    }

    return this.repo
      .sync()
      .then(() => GetBuiltinComplationItems().concat(...this.repo.find(document, position)));
  }
}

class EraBasicDefinitionProvider implements DefinitionProvider {
  private repo: DefinitionRepository;

  constructor(provider: DeclarationProvider) {
    this.repo = new DefinitionRepository(provider);
  }

  public provideDefinition(
    document: TextDocument,
    position: Position,
    _token: CancellationToken,
  ): Promise<Definition> {
    return this.repo.sync().then(() => Array.from(this.repo.find(document, position)));
  }
}

class EraBasicDocumentSymbolProvider implements DocumentSymbolProvider {
  public provideDocumentSymbols(
    document: TextDocument,
    _token: CancellationToken,
  ): SymbolInformation[] {
    return readSymbolInformations(document.uri, document.getText());
  }
}

class EraBasicWorkspaceSymbolProvider implements WorkspaceSymbolProvider {
  private repo: SymbolInformationRepository;

  constructor(provider: DeclarationProvider) {
    this.repo = new SymbolInformationRepository(provider);
  }

  public provideWorkspaceSymbols(
    query: string,
    _token: CancellationToken,
  ): Promise<SymbolInformation[]> {
    return this.repo.sync().then(() => Array.from(this.repo.find(query)));
  }
}
