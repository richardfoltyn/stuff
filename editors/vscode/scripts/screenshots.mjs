// Capture the root README examples with the installed VS Code and Stata Enhanced.
// Run from editors/vscode when the example changes:
//   npm install --no-save --ignore-scripts playwright-core@1.66.1
//   node scripts/screenshots.mjs
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import path from "node:path";
import { _electron as electron } from "playwright-core";

const root = path.resolve(import.meta.dirname, "../../..");
const output = path.join(root, "assets/vscode");
const theme = "Dark 2026";
const scale = 2;
const width = 768;
const readme = await readFile(path.join(root, "README.md"), "utf8");
const [before, after] = [...readme.matchAll(/^```stata\r?\n([\s\S]*?)\r?\n```/gm)].map((match) =>
  match[1].replaceAll("\r\n", "\n"),
);
if (!before || !after) throw new Error("Expected two Stata examples in README.md");

async function stataEnhanced() {
  if (process.env.STATA_EXTENSION_PATH) return path.resolve(process.env.STATA_EXTENSION_PATH);
  const dir = path.join(homedir(), ".vscode/extensions");
  const installed = JSON.parse(await readFile(path.join(dir, "extensions.json"), "utf8"));
  const stata = installed.find((ext) => ext.identifier.id === "kylebarron.stata-enhanced");
  if (!stata) throw new Error("Install Stata Enhanced or set STATA_EXTENSION_PATH.");
  return path.join(dir, stata.relativeLocation);
}

async function capture(page, source) {
  // Capture at high resolution and set the display width separately in the README.
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setDeviceMetricsOverride", {
    width: 1400,
    height: 800,
    deviceScaleFactor: scale,
    mobile: false,
  });
  const rows = ".monaco-workbench.vs-dark .editor-instance .monaco-editor .view-lines .view-line";
  const lines = source.split("\n");
  const first = 2;
  const second = first + before.split("\n").length + 1;
  // The text can be visible for a few frames before the grammar has loaded.
  await page.waitForFunction(
    ({ rows, lines, second }) => {
      const rendered = [...document.querySelectorAll(rows)];
      if (!lines.every((line, i) => rendered[i]?.textContent.replaceAll("\u00a0", " ") === line)) {
        return false;
      }
      return [rendered.slice(0, second), rendered.slice(second)].every((block) => {
        const tokens = block.flatMap((line) => [...line.querySelectorAll("span > span")]);
        return new Set(tokens.map((token) => getComputedStyle(token).color)).size >= 3;
      });
    },
    { rows, lines, second },
    { timeout: 15000 },
  );

  await page.mouse.move(1100, 650);
  const boxes = await page
    .locator(rows)
    .evaluateAll((rows) =>
      rows.map((row) => row.firstElementChild.getBoundingClientRect().toJSON()),
    );
  const padding = 16;
  if (Math.max(...boxes.map((box) => box.width)) + padding > width) {
    throw new Error("The longest line does not fit the screenshot width.");
  }
  await mkdir(output, { recursive: true });
  for (const [name, start, count] of [
    ["before", first, before.split("\n").length],
    ["after", second, after.split("\n").length],
  ]) {
    const line = boxes[start];
    const clip = {
      x: Math.round(line.left) - padding,
      y: Math.round(line.top) - padding,
      width,
      height: Math.round(boxes[start + count - 1].bottom - line.top) + 2 * padding,
    };
    const file = path.join(output, name + ".png");
    await page.screenshot({
      path: file,
      clip,
      scale: "device",
      style: '.monaco-hover, [role="tooltip"] { visibility: hidden !important; }',
    });
    console.log(file);
  }
}

const temp = await mkdtemp(path.join(tmpdir(), "stuff-screenshots-"));
let app;
try {
  const profile = path.join(temp, "profile");
  const settings = {
    "workbench.colorTheme": theme,
    "window.autoDetectColorScheme": false,
    "workbench.startupEditor": "none",
    "workbench.activityBar.location": "hidden",
    "workbench.secondarySideBar.defaultVisibility": "hidden",
    "files.associations": { "examples.txt": "stata" },
    "editor.fontSize": 13,
    "editor.lineHeight": 20,
    "editor.lineNumbers": "off",
    "editor.wordWrap": "off",
    "editor.folding": false,
    "editor.minimap.enabled": false,
    "editor.guides.indentation": false,
    "editor.renderLineHighlight": "none",
    "editor.hover.enabled": false,
    "editor.renderWhitespace": "none",
    "extensions.autoUpdate": false,
    "update.mode": "none",
    "telemetry.telemetryLevel": "off",
  };
  await mkdir(path.join(profile, "User"), { recursive: true });
  await writeFile(path.join(profile, "User/settings.json"), JSON.stringify(settings));
  // Leave the caret on a blank line outside both captures.
  const source = ["", before, after, ""].join("\n\n");
  const file = path.join(temp, "examples.txt");
  await writeFile(file, source);
  app = await electron.launch({
    executablePath: process.env.VSCODE_EXECUTABLE_PATH ?? "/usr/share/code/code",
    chromiumSandbox: true,
    args: [
      "--user-data-dir=" + profile,
      "--extensions-dir=" + path.join(temp, "extensions"),
      "--extensionDevelopmentPath=" + (await stataEnhanced()),
      "--force-device-scale-factor=" + scale,
      "--skip-welcome",
      "--skip-release-notes",
      "--new-window",
      file,
    ],
  });
  await capture(await app.firstWindow(), source);
} finally {
  await app?.close();
  await rm(temp, { recursive: true, force: true, maxRetries: 3 });
}
