import { execFileSync } from "node:child_process";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import {
  downloadAndUnzipVSCode,
  resolveCliPathFromVSCodeExecutablePath,
} from "@vscode/test-electron";

function testProfile(code: string, root: string, trusted: boolean): void {
  const workspace = path.join(root, "Stata project");
  const userData = path.join(root, "profile");
  const host = path.join(root, "host");
  const profile = [
    `--user-data-dir=${userData}`,
    `--extensions-dir=${path.join(root, "extensions")}`,
  ];
  fs.mkdirSync(workspace);
  fs.mkdirSync(host);
  // Only the test harness is a development extension. Test the installed VSIX.
  for (const script of ["e2e.test.js", "helper.js"]) {
    fs.copyFileSync(path.join(__dirname, script), path.join(host, script));
  }
  fs.writeFileSync(
    path.join(host, "package.json"),
    JSON.stringify({
      name: "stuff-test-host",
      publisher: "test",
      main: "./e2e.test.js",
      version: "0.0.0",
      engines: { vscode: "^1.91.0" },
      capabilities: { untrustedWorkspaces: { supported: true } },
    }),
  );

  const env: NodeJS.ProcessEnv = { ...process.env, STUFF_TEST_TRUSTED: String(trusted) };
  const args = [
    workspace,
    ...profile,
    "--disable-updates",
    "--skip-welcome",
    "--skip-release-notes",
    "--disable-telemetry",
    `--extensionDevelopmentPath=${host}`,
    `--extensionTestsPath=${path.join(host, "e2e.test.js")}`,
  ];
  // Match test-electron's launch flags on the ephemeral Ubuntu runner.
  if (process.env.GITHUB_ACTIONS === "true" && process.platform === "linux") {
    args.push("--no-sandbox", "--disable-gpu-sandbox");
  }
  if (trusted) {
    args.push("--disable-workspace-trust");
    // Exercise the fallback even on a developer machine with Stuff installed.
    env.PATH = process.env.PATH?.split(path.delimiter)
      .filter((dir) => !fs.existsSync(path.join(dir, "stuff")))
      .join(path.delimiter);
  } else {
    // An executable from either source would fail to initialize the server.
    fs.mkdirSync(path.join(userData, "User"), { recursive: true });
    fs.writeFileSync(
      path.join(userData, "User/settings.json"),
      JSON.stringify({
        "security.workspace.trust.startupPrompt": "never",
        "stuff.path": ["/usr/bin/false"],
      }),
    );
    fs.symlinkSync("/usr/bin/false", path.join(root, "stuff"));
    env.PATH = `${root}${path.delimiter}${process.env.PATH}`;
    if (process.env.STATA_EXTENSION_PATH) {
      args.push(`--extensionDevelopmentPath=${process.env.STATA_EXTENSION_PATH}`);
    }
  }

  execFileSync(
    resolveCliPathFromVSCodeExecutablePath(code),
    [...profile, "--install-extension", path.resolve("stuff-formatter-linux-x64.vsix")],
    { stdio: "inherit" },
  );
  // test-electron's runTests always disables Workspace Trust.
  execFileSync(code, args, { env, stdio: "inherit", timeout: 90000 });
  if (!fs.existsSync(path.join(workspace, "passed"))) {
    throw new Error("The VS Code test suite did not complete");
  }
}

async function main(): Promise<void> {
  const staged = JSON.parse(fs.readFileSync("bundled/target.json", "utf8"));
  if (staged.target !== "linux-x64") {
    throw new Error("Stage linux-x64 before running the VS Code integration tests.");
  }
  const code = process.env.VSCODE_EXECUTABLE_PATH ?? (await downloadAndUnzipVSCode());
  for (const trusted of [true, false]) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), "stuff-vscode-"));
    try {
      testProfile(code, root, trusted);
    } finally {
      fs.rmSync(root, { force: true, recursive: true, maxRetries: 3 });
    }
  }
}

void main();
