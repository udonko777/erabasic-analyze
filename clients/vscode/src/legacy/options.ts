import * as vscode from 'vscode';

export class EraBasicOption {
  public get completionWorkspaceSymbols(): boolean {
    return vscode.workspace.getConfiguration('erabasic').get('completionWorkspaceSymbols', false);
  }

  public get completionWorkspaceByMultiProcess(): boolean {
    return vscode.workspace
      .getConfiguration('erabasic')
      .get('completionWorkspaceByMultiProcess', false);
  }
}
