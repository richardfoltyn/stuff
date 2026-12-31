// Adapted from astral-sh/ruff-vscode. See bundled/THIRD-PARTY-LICENSES.txt.
import * as path from "node:path";
import * as vscode from "vscode";
import { LanguageClient, RevealOutputChannelOn } from "vscode-languageclient/node";
import which = require("which");
import { DOCUMENT_SELECTOR, STUFF_BINARY_NAME } from "./constants";
import { showError } from "./logger";
import type { ISettings } from "./settings";

export async function findStuffBinaryPath(
  settings: ISettings,
  bundled: string,
  trusted: boolean,
  output: vscode.LogOutputChannel,
): Promise<string> {
  if (trusted) {
    for (const candidate of settings.path) {
      if (path.isAbsolute(candidate) && (await which(candidate, { nothrow: true }))) {
        return candidate;
      }
      output.warn(`Ignoring invalid executable in stuff.path: ${candidate}`);
    }

    if (settings.importStrategy === "fromEnvironment") {
      const executable = await which(STUFF_BINARY_NAME, { nothrow: true });
      if (executable) {
        return executable;
      }
    }
  }

  if (!(await which(bundled, { nothrow: true }))) {
    throw new Error(
      `Missing or non-executable bundled Stuff at ${bundled}. Reinstall Stuff Formatter.`,
    );
  }
  return bundled;
}

export async function startServer(
  settings: ISettings,
  bundled: string,
  output: vscode.LogOutputChannel,
): Promise<LanguageClient> {
  const trusted = vscode.workspace.isTrusted;
  const command = await findStuffBinaryPath(settings, bundled, trusted, output);
  const args = trusted ? ["server"] : ["server", "--untrusted-workspace"];
  output.info(`Starting ${command} ${args.join(" ")}`);

  // The executable already speaks LSP over stdio. An explicit transport would
  // make vscode-languageclient append an unsupported --stdio argument.
  const client = new LanguageClient(
    "stuff",
    "Stuff Formatter",
    { command, args, options: { shell: false } },
    {
      documentSelector: DOCUMENT_SELECTOR,
      outputChannel: output,
      revealOutputChannelOn: RevealOutputChannelOn.Never,
      middleware: {
        provideCodeActions(document, range, context, token, next) {
          // Fix All is the only code action currently offered by stuff server.
          return settings.fixAll ? next(document, range, context, token) : [];
        },
        async provideDocumentFormattingEdits(document, options, token, next) {
          const version = document.version;
          try {
            const edits = await next(document, options, token);
            if (
              token.isCancellationRequested ||
              document.isClosed ||
              document.version !== version
            ) {
              return;
            }
            return edits;
          } catch (error) {
            // The language client already logged the full request error.
            if (!(error instanceof vscode.CancellationError) && !token.isCancellationRequested) {
              void showError(output, `Stuff could not format this file. ${error}`);
            }
            return;
          }
        },
      },
    },
  );

  try {
    await client.start();
    output.info(`Connected to Stuff ${client.initializeResult?.serverInfo?.version ?? ""}`);
    return client;
  } catch (error) {
    await client.dispose();
    throw error;
  }
}
