"""Stage, package, and verify a platform-specific VSIX from editors/vscode."""

import argparse
import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

from binaries import TARGETS, archive_name, extract_archive

REPO = 'richardfoltyn/stuff'
BUNDLE = Path('bundled')
BIN = BUNDLE / 'libs/bin'
STAGED = BUNDLE / 'target.json'


def download_run(directory: Path, run_id: int, target: str) -> str:
    """Download both artifacts from one successful build on main."""
    run = json.loads(
        subprocess.check_output(['gh', 'api', f'repos/{REPO}/actions/runs/{run_id}'])
    )
    if (
        run['path'] != '.github/workflows/build-binaries.yml'
        or run['head_repository']['full_name'] != REPO
        or run['head_branch'] != 'main'
        or run['event'] not in {'push', 'workflow_dispatch'}
        or run['conclusion'] != 'success'
    ):
        raise ValueError(
            f'Expected a successful Build binaries run on main, got {run_id}'
        )

    subprocess.run(
        [
            'gh',
            'run',
            'download',
            str(run_id),
            '--repo',
            REPO,
            '--dir',
            directory,
            '--name',
            'manifest',
            '--name',
            f'binary-{target}',
        ],
        check=True,
    )
    return run['head_sha']


def download_release(directory: Path, tag: str, target: str) -> str:
    """Download the release assets and resolve the tag to its source commit."""
    if not re.fullmatch(r'v\d+\.\d+\.\d+', tag):
        raise ValueError(f'Expected a version tag, got {tag}')
    subprocess.run(
        [
            'gh',
            'release',
            'download',
            tag,
            '--repo',
            REPO,
            '--dir',
            directory,
            '--pattern',
            'manifest.json',
            '--pattern',
            archive_name(target, tag[1:]),
        ],
        check=True,
    )
    revision = subprocess.check_output(
        ['gh', 'api', f'repos/{REPO}/commits/{tag}', '--jq', '.sha'], text=True
    )
    return revision.strip()


def stage_binary(
    manifest_path: Path, archives: Path, commit: str, target: str, directory: Path
) -> None:
    """Only stage the archive bound to this run, target, and CLI version."""
    manifest = json.loads(manifest_path.read_text('utf-8'))
    version = manifest['version']
    if manifest['commit'] != commit or not re.fullmatch(r'\d+\.\d+\.\d+', version):
        raise ValueError('Unexpected commit or version in manifest')
    (entry,) = (a for a in manifest['artifacts'] if a['vscode_target'] == target)
    archive = archives / archive_name(target, version)
    if entry['filename'] != archive.name or entry['rust_target'] != TARGETS[target]:
        raise ValueError(f'Unexpected archive for {target}')
    with archive.open('rb') as stream:
        if hashlib.file_digest(stream, 'sha256').hexdigest() != entry['sha256']:
            raise ValueError(f'Checksum mismatch for {archive.name}')

    binary = extract_archive(archive, directory)
    # Windows release archives use CRLF, even when packaging on Linux.
    if (directory / 'LICENSE.txt').read_text('utf-8') != Path('LICENSE').read_text(
        'utf-8'
    ):
        raise ValueError('Check the bundled binary license')
    # Each native job has already tested its own executable.
    arch = {'x86_64': 'x64', 'amd64': 'x64', 'aarch64': 'arm64', 'arm64': 'arm64'}
    if target == f'{sys.platform}-{arch.get(platform.machine().lower())}':
        if (
            subprocess.check_output([binary, '--version'], text=True).strip()
            != f'stuff {version}'
        ):
            raise ValueError('Executable version does not match the manifest')

    BIN.mkdir(parents=True, exist_ok=True)
    for name in ('stuff', 'stuff.exe'):
        if name != binary.name:
            (BIN / name).unlink(missing_ok=True)
    binary.replace(BIN / binary.name)
    digest = hashlib.sha256((BIN / binary.name).read_bytes()).hexdigest()
    STAGED.write_text(json.dumps({'target': target, 'sha256': digest}), 'utf-8')
    print(f'Staged Stuff {version} from {commit} for {target}')


def write_notices() -> None:
    """Include the upstream notices and the licenses of bundled npm dependencies."""
    notices = [
        Path('../../THIRD-PARTY-LICENSES.txt').read_text('utf-8'),
        'ruff-vscode\nhttps://github.com/astral-sh/ruff-vscode',
        Path('LICENSE-ruff-vscode.txt').read_text('utf-8'),
    ]
    packages = json.loads(Path('package-lock.json').read_text('utf-8'))['packages']
    for name, metadata in packages.items():
        if not name or metadata.get('dev'):
            continue
        (license_file,) = (
            p for p in Path(name).iterdir() if p.stem.lower() == 'license'
        )
        notices.append(f'{name.split("node_modules/")[-1]} {metadata["version"]}')
        notices.append(license_file.read_text('utf-8'))
    (BUNDLE / 'THIRD-PARTY-LICENSES.txt').write_text('\n\n'.join(notices), 'utf-8')


def package() -> None:
    """Verify the target, executable bytes, and Unix permissions in the final VSIX."""
    staged = json.loads(STAGED.read_text('utf-8'))
    target = staged['target']
    if target not in TARGETS:
        raise ValueError(f'Unsupported target: {target}')
    filename = f'stuff-formatter-{target}.vsix'
    write_notices()
    subprocess.run(
        ['vsce', 'package', '--no-dependencies', '--target', target, '--out', filename],
        check=True,
    )
    with zipfile.ZipFile(filename) as vsix:
        manifest = ET.fromstring(vsix.read('extension.vsixmanifest'))
        identity = manifest.find('.//{*}Identity')
        if identity is None or identity.get('TargetPlatform') != target:
            raise ValueError(f'Unexpected target in {filename}')

        prefix = 'extension/bundled/libs/bin/'
        executable = 'stuff.exe' if target.startswith('win32-') else 'stuff'
        if [p for p in vsix.namelist() if p.startswith(prefix)] != [
            prefix + executable
        ]:
            raise ValueError(f'Unexpected binaries in {filename}')
        binary = vsix.getinfo(prefix + executable)
        if hashlib.sha256(vsix.read(binary)).hexdigest() != staged['sha256']:
            raise ValueError(f'Wrong executable in {filename}')
        if executable == 'stuff' and not (binary.external_attr >> 16) & 0o111:
            raise ValueError(f'Missing executable bit in {filename}')


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    commands.add_parser('package')
    stage = commands.add_parser('stage')
    stage.add_argument('--target', choices=TARGETS, default='linux-x64')
    source = stage.add_mutually_exclusive_group(required=True)
    source.add_argument('--run-id', type=int)
    source.add_argument('--tag')
    source.add_argument('--artifacts', type=Path)
    args = parser.parse_args()
    if args.command == 'package':
        package()
        return

    BUNDLE.mkdir(exist_ok=True)
    STAGED.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(dir=BUNDLE) as tmp:
        directory = Path(tmp)
        if args.tag:
            commit = download_release(directory, args.tag, args.target)
            manifest = directory / 'manifest.json'
            archives = directory
        else:
            if args.run_id is not None:
                commit = download_run(directory, args.run_id, args.target)
                artifacts = directory
            else:
                commit = os.environ['GITHUB_SHA']
                artifacts = args.artifacts
            manifest = artifacts / 'manifest/manifest.json'
            archives = artifacts / f'binary-{args.target}'
        stage_binary(manifest, archives, commit, args.target, directory)


if __name__ == '__main__':
    main()
