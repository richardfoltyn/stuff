# Binary releases

Each push to `main` builds and tests all six targets. Download the archives and manifest from the [GitHub Actions run](#github-actions-artifacts). To publish a [GitHub Release](https://github.com/richardfoltyn/stuff/releases), [push a version tag](#publishing-a-release). This starts a new build for the tagged commit.

## Supported platforms

Choose the target that matches your operating system and CPU. Both Linux builds require glibc 2.28 or later.

| Operating system | x64 | ARM64 | Archive |
| --- | --- | --- | --- |
| Windows | `win32-x64` | `win32-arm64` | `.zip` |
| macOS | `darwin-x64` | `darwin-arm64` | `.tar.gz` |
| Linux | `linux-x64` | `linux-arm64` | `.tar.gz` |

## Downloading binaries

Use the Bash commands for either a published release or a specific workflow run. Both examples use the GitHub CLI and a fresh `download` directory. Replace `linux-x64` with your target.

### GitHub Releases

Choose a tag from [GitHub Releases](https://github.com/richardfoltyn/stuff/releases). The example uses `v0.1.0`.

```bash
platform=linux-x64
gh release download v0.1.0 --repo richardfoltyn/stuff --dir download \
  --pattern manifest.json --pattern "*-${platform}.*"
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

## Publishing a release

Push a tag of the form `v<version>` matching the version in [the CLI package](../crates/stuff/Cargo.toml). Once all six [native jobs](testing.md#continuous-integration) and the manifest checks pass, the release job publishes the verified archives and `manifest.json` to GitHub Releases. Only that job has write access. Manual runs never publish a release.
