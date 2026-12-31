import * as vscode from "vscode";

export async function showError(output: vscode.LogOutputChannel, message: string): Promise<void> {
  const action = await vscode.window.showErrorMessage(message, "Show Logs");
  if (action) {
    output.show();
  }
}
