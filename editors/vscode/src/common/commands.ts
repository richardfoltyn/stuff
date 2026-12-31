// Adapted from astral-sh/ruff-vscode. See bundled/THIRD-PARTY-LICENSES.txt.
import * as vscode from "vscode";
import { ExecuteCommandRequest, type LanguageClient } from "vscode-languageclient/node";
import { DOCUMENT_SELECTOR } from "./constants";
import { showError } from "./logger";

export async function executeAutofix(
  client: LanguageClient | undefined,
  output: vscode.LogOutputChannel,
): Promise<void> {
  const document = vscode.window.activeTextEditor?.document;
  if (!document || !vscode.languages.match(DOCUMENT_SELECTOR, document)) {
    return;
  }
  if (!client?.isRunning()) {
    void showError(output, "Stuff is not running. Run Stuff: Restart Server and try again.");
    return;
  }

  const command = "stuff.applyAutofix";
  if (!client.initializeResult?.capabilities.executeCommandProvider?.commands.includes(command)) {
    void showError(
      output,
      "This Stuff executable lacks Fix All support. Update Stuff or use the bundled executable.",
    );
    return;
  }

  try {
    await client.sendRequest(ExecuteCommandRequest.type, {
      command,
      arguments: [client.code2ProtocolConverter.asVersionedTextDocumentIdentifier(document)],
    });
  } catch (error) {
    output.error(String(error));
    void showError(output, `Stuff could not apply lint fixes. ${error}`);
  }
}
