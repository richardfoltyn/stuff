import * as assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import * as fs from "node:fs";
import * as path from "node:path";
import * as vscode from "vscode";
import {
  fixAllActions,
  formatEdits,
  formatWhenReady,
  openFile,
  replace,
  waitForFormatter,
  waitForText,
} from "./helper";

const EXTENSION_ID = "richardfoltyn.stuff-formatter";

async function manualFixAll(editor: vscode.TextEditor, binary: string): Promise<void> {
  const doc = editor.document;
  const original = fs.readFileSync(doc.fileName, "utf8");
  const source = 'display "🌍"\r\ngen x=1\r\nqui sum x, d\r\nsu x // noqa: ABR001\r\n';
  const fixed = execFileSync(binary, ["check", "--fix", "--stdin-filename", doc.fileName, "-"], {
    input: source,
    encoding: "utf8",
  });
  assert.equal(
    fixed,
    'display "🌍"\r\ngenerate x=1\r\nquietly summarize x, detail\r\nsu x // noqa: ABR001\r\n',
  );
  await replace(editor, source);
  const actions = await fixAllActions(doc);
  assert.equal(actions.length, 1);
  assert.equal(actions[0].kind?.value, "source.fixAll.stuff");
  assert.equal(actions[0].edit?.get(doc.uri).length, 1);
  assert.equal(doc.getText(), source);

  await vscode.commands.executeCommand("stuff.executeAutofix");
  await waitForText(doc, fixed);
  assert.equal(fs.readFileSync(doc.fileName, "utf8"), original);
  assert.ok(doc.isDirty);
  assert.ok((await fixAllActions(doc)).every((action) => !action.edit));
  await vscode.commands.executeCommand("undo");
  await waitForText(doc, source);

  // The program observes the original command, so the expansion is unsafe.
  await replace(editor, "reg y x\r\ndisplay e(cmdline)\r\n");
  assert.ok((await fixAllActions(doc)).every((action) => !action.edit));
}

async function fixAllOnSave(editor: vscode.TextEditor): Promise<void> {
  const doc = editor.document;
  const options = vscode.workspace.getConfiguration("editor", doc);
  const global = vscode.ConfigurationTarget.Global;
  await options.update("codeActionsOnSave", { "source.fixAll.stuff": "explicit" }, global, true);
  await options.update("formatOnSave", false, global, true);
  await replace(editor, "gen x=1\n");
  await vscode.commands.executeCommand("workbench.action.files.save");
  assert.equal(fs.readFileSync(doc.fileName, "utf8"), "generate x=1\n");

  await options.update("formatOnSave", true, global, true);
  await replace(editor, "gen x=2\n");
  await vscode.commands.executeCommand("workbench.action.files.save");
  assert.equal(fs.readFileSync(doc.fileName, "utf8"), "generate x = 2\n");

  const settings = vscode.workspace.getConfiguration("stuff");
  await settings.update("fixAll", false, global);
  await vscode.commands.executeCommand("stuff.restart");
  await replace(editor, "gen x=3\n");
  await waitForFormatter(doc, true);
  assert.deepEqual(await fixAllActions(doc), []);
  await vscode.commands.executeCommand("workbench.action.files.save");
  assert.equal(fs.readFileSync(doc.fileName, "utf8"), "gen x = 3\n");
  await vscode.commands.executeCommand("stuff.executeAutofix");
  await waitForText(doc, "generate x = 3\n");
  await settings.update("fixAll", true, global);
  await vscode.commands.executeCommand("stuff.restart");
}

export async function run(): Promise<void> {
  const trusted = process.env.STUFF_TEST_TRUSTED === "true";
  assert.equal(vscode.workspace.isTrusted, trusted);
  const root = vscode.workspace.workspaceFolders![0].uri.fsPath;
  const nested = path.join(root, "nested");
  fs.mkdirSync(nested);
  fs.writeFileSync(path.join(root, "stuff.toml"), "indent-width = 4\n");
  const config = path.join(nested, "stuff.toml");
  const exclusions = 'force-exclude = true\n[format]\nexclude = ["skip.ado"]\n';
  fs.writeFileSync(config, "indent-width = 2\n" + exclusions);

  const file = path.join(nested, "étude 1.do");
  const original = "display 0\r\n";
  const editor = await openFile(file, original);
  const doc = editor.document;
  assert.equal(doc.languageId, "stata");
  const source = 'if 1 {\r\ndisplay "🌍"\r\n}\r\n';
  await replace(editor, source);
  await waitForFormatter(doc, true);

  const extension = vscode.extensions.getExtension(EXTENSION_ID);
  assert.ok(extension?.isActive);
  const binary = path.join(extension.extensionPath, "bundled/libs/bin/stuff");
  const expected = execFileSync(binary, ["format", "--stdin-filename", file, "-"], {
    input: source,
    encoding: "utf8",
  });
  assert.equal(expected, source.replace("display", "  display"));
  const edits = await formatEdits(doc);
  assert.equal(edits.length, 1);
  assert.equal(edits[0].range.start.line, 1);
  await formatWhenReady(editor, "editor.action.formatDocument");
  assert.equal(doc.getText(), expected);
  assert.equal(fs.readFileSync(file, "utf8"), original);
  assert.deepEqual(await formatEdits(doc), []);

  await manualFixAll(editor, binary);
  const invalid = "if 1 {\r\ngen x=1\r\n";
  await replace(editor, invalid);
  assert.deepEqual(await formatEdits(doc), []);
  assert.ok((await fixAllActions(doc)).every((action) => !action.edit));
  assert.equal(doc.getText(), invalid);
  await replace(editor, source);
  await vscode.commands.executeCommand("stuff.restart");
  await waitForFormatter(doc, true);

  const ado = await openFile(path.join(nested, "program.ado"), "display 0\n");
  assert.equal(ado.document.languageId, "stata");
  await replace(ado, "generate x=1\n");
  await waitForFormatter(ado.document, true);

  if (trusted) {
    const options = vscode.workspace.getConfiguration("editor", ado.document);
    assert.notEqual(options.get("defaultFormatter"), EXTENSION_ID);
    await options.update("formatOnSave", true, vscode.ConfigurationTarget.Global, true);
    // Switch the default while both providers remain registered.
    const other = vscode.languages.registerDocumentFormattingEditProvider("stata", {
      provideDocumentFormattingEdits: () => [
        vscode.TextEdit.insert(new vscode.Position(0, 0), "// other\n"),
      ],
    });
    try {
      assert.equal(vscode.window.activeTextEditor?.document, ado.document);
      await options.update(
        "defaultFormatter",
        "test.stuff-test-host",
        vscode.ConfigurationTarget.Global,
        true,
      );
      await formatWhenReady(ado, "workbench.action.files.save");
      assert.equal(ado.document.getText(), "// other\ngenerate x=1\n");
      await options.update(
        "defaultFormatter",
        EXTENSION_ID,
        vscode.ConfigurationTarget.Global,
        true,
      );
      // Selecting Stuff as the default formatter alone must not enable fixes.
      await replace(ado, "gen x=1\n");
      await vscode.commands.executeCommand("workbench.action.files.save");
      assert.equal(ado.document.isDirty, false);
      assert.equal(fs.readFileSync(ado.document.fileName, "utf8"), "gen x = 1\n");
    } finally {
      other.dispose();
    }

    await fixAllOnSave(ado);
    fs.writeFileSync(config, "indent-width = 0\n");
    assert.deepEqual(await formatEdits(doc), []);
    fs.writeFileSync(config, "indent-width = 3\n" + exclusions);
    const active = await vscode.window.showTextDocument(doc);
    await vscode.commands.executeCommand("editor.action.formatDocument");
    assert.equal(doc.getText(), source.replace("display", "   display"));
    await replace(active, source);

    const settings = vscode.workspace.getConfiguration("stuff");
    await settings.update("enable", false, vscode.ConfigurationTarget.Global);
    await waitForFormatter(doc, false);
    await settings.update("enable", true, vscode.ConfigurationTarget.Global);
    await waitForFormatter(doc, true);
  }

  const skip = await openFile(path.join(nested, "skip.ado"), "gen x=1\n");
  assert.deepEqual(await formatEdits(skip.document), []);
  assert.ok((await fixAllActions(skip.document))[0].edit);
  const mata = await openFile(path.join(root, "skip.mata"), "gen x=1\n");
  if (process.env.STATA_EXTENSION_PATH && !trusted) {
    assert.equal(mata.document.languageId, "stata");
  }
  const stata = await vscode.languages.setTextDocumentLanguage(mata.document, "stata");
  assert.deepEqual(await formatEdits(stata), []);
  assert.deepEqual(await fixAllActions(stata), []);
  await vscode.commands.executeCommand("stuff.executeAutofix");
  assert.equal(stata.getText(), "gen x=1\n");
  console.log(`Stuff Formatter passed (trusted: ${trusted})`);
  fs.writeFileSync(path.join(root, "passed"), "");
}
