import * as assert from "node:assert/strict";
import * as fs from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import * as vscode from "vscode";

export async function openFile(file: string, source: string): Promise<vscode.TextEditor> {
  fs.writeFileSync(file, source);
  const document = await vscode.workspace.openTextDocument(file);
  return vscode.window.showTextDocument(document, { preview: false });
}

export async function replace(editor: vscode.TextEditor, text: string): Promise<void> {
  const doc = editor.document;
  const range = new vscode.Range(doc.positionAt(0), doc.positionAt(doc.getText().length));
  assert.ok(await editor.edit((edit) => edit.replace(range, text)));
}

export async function formatEdits(doc: vscode.TextDocument): Promise<vscode.TextEdit[]> {
  const edits = await vscode.commands.executeCommand<vscode.TextEdit[] | undefined>(
    "vscode.executeFormatDocumentProvider",
    doc.uri,
    { tabSize: 4, insertSpaces: true },
  );
  return edits ?? [];
}

export async function fixAllActions(doc: vscode.TextDocument): Promise<vscode.CodeAction[]> {
  const actions = await vscode.commands.executeCommand<vscode.CodeAction[] | undefined>(
    "vscode.executeCodeActionProvider",
    doc.uri,
    new vscode.Range(0, 0, 0, 0),
    "source.fixAll.stuff",
    1,
  );
  return actions ?? [];
}

export async function waitForText(doc: vscode.TextDocument, expected: string): Promise<void> {
  // The executeCommand response can arrive before workspace/applyEdit completes.
  for (let i = 0; i < 100 && doc.getText() !== expected; i++) {
    await sleep(50);
  }
  assert.equal(doc.getText(), expected);
}

export async function waitForFormatter(doc: vscode.TextDocument, expected: boolean): Promise<void> {
  // The server dynamically registers after the initialization handshake.
  for (let i = 0; i < 100; i++) {
    const hasEdits = (await formatEdits(doc)).length > 0;
    if (hasEdits === expected) {
      return;
    }
    await sleep(100);
  }
  assert.fail(`Expected formatting edits for ${doc.fileName}: ${expected}`);
}

export async function formatWhenReady(
  editor: vscode.TextEditor,
  command: "editor.action.formatDocument" | "workbench.action.files.save",
): Promise<void> {
  // In a fresh profile, the extension can be ready before VS Code registers
  // its formatter selector and save participants during workbench restoration.
  const source = editor.document.getText();
  for (let attempt = 0; attempt < 50; attempt++) {
    await vscode.commands.executeCommand(command);
    if (editor.document.getText() !== source) {
      return;
    }
    await sleep(100);
    if (command === "workbench.action.files.save") {
      await replace(editor, source);
    }
  }
  assert.fail(`${command} produced no edits`);
}
