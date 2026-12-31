// Adapted from astral-sh/ruff-vscode. See bundled/THIRD-PARTY-LICENSES.txt.
import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";
import { executeAutofix } from "./common/commands";
import { BUNDLED_STUFF_EXECUTABLE } from "./common/constants";
import { showError } from "./common/logger";
import { startServer } from "./common/server";
import { getWorkspaceSettings } from "./common/settings";

let client: LanguageClient | undefined;
let restartPromise = Promise.resolve();

async function stopServer(): Promise<void> {
  const previous = client;
  client = undefined;
  await previous?.dispose();
}

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  const output = vscode.window.createOutputChannel("Stuff Language Server", { log: true });
  const bundled = context.asAbsolutePath(BUNDLED_STUFF_EXECUTABLE);

  // Changes to trust and settings can arrive while a restart is in progress.
  // Stop the previous client before another one can register a formatter.
  function requestRestart(): Promise<void> {
    restartPromise = restartPromise.then(async () => {
      try {
        await stopServer();
        const settings = getWorkspaceSettings();
        if (settings.enable) {
          client = await startServer(settings, bundled, output);
        }
      } catch (error) {
        output.error(String(error));
        void showError(output, `Failed to start Stuff. ${error}`);
      }
    });
    return restartPromise;
  }

  context.subscriptions.push(
    output,
    vscode.commands.registerCommand("stuff.executeAutofix", () => executeAutofix(client, output)),
    vscode.commands.registerCommand("stuff.restart", requestRestart),
    vscode.commands.registerCommand("stuff.showLogs", () => output.show()),
    vscode.workspace.onDidGrantWorkspaceTrust(requestRestart),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("stuff")) {
        void requestRestart();
      }
    }),
  );
  await requestRestart();
}

export async function deactivate(): Promise<void> {
  await restartPromise;
  await stopServer();
}
