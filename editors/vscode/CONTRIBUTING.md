# Build and test Stuff Formatter

Run these commands in `editors/vscode/` on Linux x64. Use Node.js 24, npm 11, Python 3.13 or later, and an authenticated GitHub CLI. The extension runs the native `stuff server` over stdio. The client follows [ruff-vscode](https://github.com/astral-sh/ruff-vscode/tree/b84e0bd8bd41bad513e6235fb3957b8bc34875c7). The [server crate](../../crates/stuff_server/src/lib.rs) documents the supported requests.

## Package the VSIX

The [Build binaries workflow](../../.github/workflows/build-binaries.yml) packages all six [supported targets](../../docs/releases.md#supported-platforms) from the verified archives in the same run. To install an existing build, [download the matching VSIX](../../docs/releases.md#installing-stuff-formatter).

Choose a successful [Build binaries run](https://github.com/richardfoltyn/stuff/actions/workflows/build-binaries.yml) on `main` that includes Fix All (`fdd51f3` or later). Replace the example run ID if its artifacts have expired.

```sh
npm ci --ignore-scripts
npm run stage -- --run-id 52854530792
npm run check
npm run vsce-package
```

The [packaging script](../../scripts/vsix.py) defaults to `linux-x64`. To package a different target, add `--target win32-arm64` or another supported target to the staging command. The script downloads the manifest and matching archive from the same run. It checks the source commit, target, and archive checksum, then runs the version check if the executable matches the host. After a [tagged release](../../docs/releases.md) is available, you can stage its assets with `npm run stage -- --tag v0.1.0`, substituting the desired tag.

`npm run vsce-package` reads the staged target and writes `stuff-formatter-<target>.vsix`. It checks that the package targets the requested platform and contains exactly one matching executable with the expected permissions.

The package includes the executable, the bundled JavaScript client, and license notices. Rebuild the VSIX after changing the client or staging a new binary. Keep the extension version in `package.json` independent of the CLI version.

After changing the SVG logos, run [`scripts/export-logos.sh`](../../scripts/export-logos.sh) with Inkscape installed. The VSIX bundles the 256 × 256 short logo as its icon. The Details tab loads the wide logo from GitHub over HTTPS.

## Test the installed extension

Stage `linux-x64` and run `npm test` with a graphical session. This rebuilds the VSIX and downloads VS Code if needed. Use `npm run test:vsix` to test an existing package without rebuilding it. To use an existing VS Code installation, point `VSCODE_EXECUTABLE_PATH` at the Electron executable.

```sh
VSCODE_EXECUTABLE_PATH=/usr/share/code/code npm test
```

The tests install the VSIX in temporary profiles and exercise trusted and restricted workspaces. Set `STATA_EXTENSION_PATH` to a local Stata syntax extension directory to include it in the restricted workspace test.

For manual testing, open a window with a new profile name to create an empty profile. Once the window opens, install the extension in that profile.

```sh
code --profile "Stuff Test" --new-window
code --profile "Stuff Test" --install-extension ./stuff-formatter-linux-x64.vsix
```

Open a local `.do` file, change its contents without saving, and run **Stuff: Fix all auto-fixable problems**. Undo the edit and run **Format Document With...**. Follow the [setup instructions](README.md) to test both operations on save. Check **Stuff: Show Logs** to confirm which executable ran.

## Releasing Stuff Formatter

The [release guide](../../docs/releases.md#publishing-a-release) covers extension versioning, deployment approval, and retries.
