# Binary and VSIX releases

Each push to `main` builds and tests the CLI and packages [Stuff Formatter](../editors/vscode/README.md) for all six targets. Download the CLI archives, manifest, and VSIX files from the [GitHub Actions run](#github-actions-artifacts). To publish a [GitHub Release](https://github.com/richardfoltyn/stuff/releases), [push a version tag](#publishing-a-release). This starts a new build for the tagged commit.

## Supported platforms

Choose the target that matches your operating system and CPU. Both Linux builds require glibc 2.28 or later.

| Operating system | x64 | ARM64 | Archive |
| --- | --- | --- | --- |
| Windows | `win32-x64` | `win32-arm64` | `.zip` |
| macOS | `darwin-x64` | `darwin-arm64` | `.tar.gz` |
| Linux | `linux-x64` | `linux-arm64` | `.tar.gz` |

## Installing Stuff Formatter

Choose the target for the machine that runs the extension. For example, to install the Linux x64 build from a successful [Build binaries run](https://github.com/richardfoltyn/stuff/actions/workflows/build-binaries.yml), replace `RUN_ID` with its numeric ID.

```bash
platform=linux-x64
gh run download RUN_ID --repo richardfoltyn/stuff --dir download --name "vsix-${platform}"
code --install-extension "download/stuff-formatter-${platform}.vsix"
```

For a tagged release, download `stuff-formatter-<target>.vsix` directly from [GitHub Releases](https://github.com/richardfoltyn/stuff/releases). The extension includes the matching CLI. You can also install the file from the Command Palette with **Extensions: Install from VSIX...**.

## Downloading CLI binaries

Use the Bash commands for either a published release or a specific workflow run. Both examples use the GitHub CLI and a fresh `download` directory. Replace `linux-x64` with your target.

### GitHub Releases

Choose a tag from [GitHub Releases](https://github.com/richardfoltyn/stuff/releases). The example uses `v0.1.0`.

```bash
platform=linux-x64
gh release download v0.1.0 --repo richardfoltyn/stuff --dir download \
  --pattern manifest.json --pattern "stuff-[0-9]*-${platform}.*"
```

### GitHub Actions artifacts

For an unreleased build, replace `RUN_ID` in both commands with the numeric ID of the same successful [Build binaries run](https://github.com/richardfoltyn/stuff/actions/workflows/build-binaries.yml). Actions artifacts expire.

```bash
platform=linux-x64
gh run download RUN_ID --repo richardfoltyn/stuff --dir download --name manifest
gh run download RUN_ID --repo richardfoltyn/stuff --dir download --name "binary-${platform}"
```

## Verifying checksums

In the same shell, check the source commit and CLI version. Use `jq` to select the archive's SHA-256 checksum from the manifest. On macOS, replace `sha256sum -c -` with `shasum -a 256 -c -`.

```bash
cd download
jq '{commit, version}' manifest.json
jq -er --arg platform "${platform}" \
  '.artifacts[] | select(.vscode_target == $platform) | "\(.sha256)  \(.filename)"' \
  manifest.json | sha256sum -c -
```

Extract the archive only after the checksum command reports `OK`. Run `./stuff --version` or `./stuff.exe --version` from the extraction directory and compare the result with the manifest.

## Archive contents and manifest

Each archive contains the executable (`stuff` or `stuff.exe`) and `LICENSE.txt` at its root. The tar archives preserve the executable bit.

`manifest.json` records the source `commit` and CLI `version` shared by all six archives. Its `artifacts` array has one entry per platform with the VS Code target (`vscode_target`), Rust target (`rust_target`), `filename` and `sha256` checksum.

## Marketplace configuration

The [`vscode-marketplace` environment](https://github.com/richardfoltyn/stuff/settings/environments) accepts only `v*` tags. It requires approval from `richardfoltyn` and allows self-review.

The [Marketplace](https://marketplace.visualstudio.com/manage) policy **Stuff Formatter releases** authorizes [`build-binaries.yml`](../.github/workflows/build-binaries.yml) in `richardfoltyn/stuff` to publish through [GitHub OIDC](https://code.visualstudio.com/api/working-with-extensions/publishing-extension#publish-with-github-actions-and-trusted-publishing) using that environment.

## Publishing a release

For custom GitHub release notes, commit a Markdown file named after the tag, such as [`docs/releases/v0.1.0.md`](releases/v0.1.0.md). If the file is absent, GitHub generates the notes.

1. Choose an unpublished version for `richardfoltyn.stuff-formatter`. For the first release, `package.json` and `package-lock.json` already specify `0.1.0`. For each subsequent release, including changes to the bundled CLI, run `npm version patch --no-git-tag-version --ignore-scripts` in `editors/vscode/` to update both files. Use `minor` or `major` as appropriate and commit both files together. The tag `v<version>` must match the [CLI version](../crates/stuff/Cargo.toml).
2. Record user-visible changes for the extension version in [CHANGELOG.md](../editors/vscode/CHANGELOG.md). Before the first release, check the [listing](../editors/vscode/README.md) on `main` and open both public screenshots ([before](https://raw.githubusercontent.com/richardfoltyn/stuff/main/assets/vscode/before.png) and [after](https://raw.githubusercontent.com/richardfoltyn/stuff/main/assets/vscode/after.png)).
3. Check the [Build binaries run](https://github.com/richardfoltyn/stuff/actions/workflows/build-binaries.yml) for the intended commit on `main`. Confirm that all six VSIX artifacts and the [installed extension tests](testing.md#continuous-integration) passed and that `publish-marketplace` was skipped.
4. Push the release tag for that commit. The tag starts a fresh build. After the checks pass, `release` publishes the CLI archives, Linux packages, manifest, and six VSIX files to [GitHub Releases](https://github.com/richardfoltyn/stuff/releases).
5. Review the tagged run and GitHub Release. In Actions, select **Review deployments**, check `vscode-marketplace`, and choose **Approve and deploy**. The job verifies all six packages from that run and publishes them as one extension version. Marketplace deployments run one at a time.
6. After Marketplace validation, check the [listing](https://marketplace.visualstudio.com/items?itemName=richardfoltyn.stuff-formatter) and all six targets. Install the extension in a clean VS Code profile and [test formatting and fixes](../editors/vscode/CONTRIBUTING.md#test-the-installed-extension) with the bundled executable. Link the listing from the project README after the first publication.

## Retrying a Marketplace deployment

If publication fails after the GitHub Release succeeds, check the job log and correct the cause. In the same tagged run, select **Re-run failed jobs** and approve the deployment again. The retry verifies the same six artifacts and passes `--skip-duplicate` to `vsce` so it skips targets already published for that version. If the packages need changes, prepare a new release with a new extension version.
