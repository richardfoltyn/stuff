"""Package and verify native Stuff executables for GitHub Actions."""

import argparse
import hashlib
import json
import os
import re
import subprocess
import tarfile
import tomllib
import zipfile
from pathlib import Path

TARGETS = {
    'darwin-arm64': 'aarch64-apple-darwin',
    'darwin-x64': 'x86_64-apple-darwin',
    'linux-arm64': 'aarch64-unknown-linux-gnu',
    'linux-x64': 'x86_64-unknown-linux-gnu',
    'win32-arm64': 'aarch64-pc-windows-msvc',
    'win32-x64': 'x86_64-pc-windows-msvc',
}
CARGO_TOML = Path(__file__).resolve().parents[1] / 'crates/stuff/Cargo.toml'
VERSION = tomllib.loads(CARGO_TOML.read_text('utf-8'))['package']['version']
LICENSE = Path('LICENSE.txt')
PACKAGE = Path('target/package')
DOWNLOAD = Path('target/download')
EXTRACTED = Path('target/extracted')


def archive_name(platform: str, version: str = VERSION) -> str:
    extension = 'zip' if platform.startswith('win32-') else 'tar.gz'
    return f'stuff-{version}-{platform}.{extension}'


def metadata(archive: Path, platform: str) -> dict[str, str]:
    """Bind the archive bytes to the revision and the two target names."""
    with archive.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()

    return {
        'commit': os.environ['GITHUB_SHA'],
        'version': VERSION,
        'vscode_target': platform,
        'rust_target': TARGETS[platform],
        'filename': archive.name,
        'sha256': digest,
    }


def pack(platform: str) -> None:
    """Archive the release build and record its digest before uploading."""
    PACKAGE.mkdir(parents=True, exist_ok=True)
    archive = PACKAGE / archive_name(platform)
    executable = 'stuff.exe' if archive.suffix == '.zip' else 'stuff'
    binary = Path('target') / TARGETS[platform] / 'release' / executable

    if archive.suffix == '.zip':
        with zipfile.ZipFile(archive, 'w', zipfile.ZIP_DEFLATED) as zipped:
            zipped.write(binary, executable)
            zipped.write(LICENSE)
    else:
        with tarfile.open(archive, 'w:gz') as tar:
            tar.add(binary, executable)
            tar.add(LICENSE)

    data = metadata(archive, platform)
    (PACKAGE / 'metadata.json').write_text(json.dumps(data, indent=2) + '\n', 'utf-8')


def verify_download(directory: Path, platform: str) -> dict[str, str]:
    """Check the exact contents and recompute the checksum after download."""
    archive = directory / archive_name(platform)
    record = directory / 'metadata.json'
    if set(directory.iterdir()) != {archive, record}:
        raise ValueError(f'Unexpected files in {directory}')

    expected = json.loads(record.read_text('utf-8'))
    actual = metadata(archive, platform)
    if actual != expected:
        raise ValueError(f'Archive or metadata mismatch for {platform}')

    return actual


def check_executable(binary: Path, platform: str) -> None:
    """Check file format and CPU independently of the host's emulation support."""
    arm = platform.endswith('-arm64')
    if platform.startswith('win32-'):
        headers = subprocess.check_output(
            ['llvm-readobj', '--file-headers', '--coff-imports', binary], text=True
        )
        machine = 'ARM64' if arm else 'AMD64'
        if f'Machine: IMAGE_FILE_MACHINE_{machine} (' not in headers:
            raise ValueError(f'Unexpected PE machine for {platform}')
        if re.search(r'vcruntime[0-9_]*\.dll|api-ms-win-crt-', headers, re.IGNORECASE):
            raise ValueError('Found a dynamic Visual C++ runtime dependency')
        return

    if not os.access(binary, os.X_OK):
        raise ValueError(f'Missing executable bit on {binary}')

    description = subprocess.check_output(['file', '-b', binary], text=True)
    if platform.startswith('darwin-'):
        cpu = 'arm64' if arm else 'x86_64'
        if not description.startswith(f'Mach-O 64-bit executable {cpu}'):
            raise ValueError(description)
        return

    cpu = 'ARM aarch64' if arm else 'x86-64'
    if (
        not description.startswith('ELF 64-bit')
        or f'executable, {cpu},' not in description
    ):
        raise ValueError(description)

    info = subprocess.check_output(
        ['readelf', '-W', '--version-info', binary], text=True
    )
    versions = set(re.findall(r'Name: GLIBC_(\S+)', info))
    if not versions or any(tuple(map(int, v.split('.'))) > (2, 28) for v in versions):
        raise ValueError(f'Expected GLIBC requirements up to 2.28, found {versions}')


def extract_archive(archive: Path, directory: Path) -> Path:
    """Extract the executable and license from a checksum-verified archive."""
    if archive.suffix == '.zip':
        binary = directory / 'stuff.exe'
        with zipfile.ZipFile(archive) as zipped:
            if sorted(zipped.namelist()) != [LICENSE.name, binary.name]:
                raise ValueError(f'Unexpected members in {archive}')
            zipped.extractall(directory)
    else:
        binary = directory / 'stuff'
        with tarfile.open(archive) as tar:
            if sorted(tar.getnames()) != [LICENSE.name, binary.name] or not all(
                member.isfile() for member in tar
            ):
                raise ValueError(f'Unexpected members in {archive}')
            tar.extractall(directory, filter='data')
    return binary


def extract_verified_archive(
    manifest_path: Path, archives: Path, commit: str, target: str, directory: Path
) -> tuple[Path, str]:
    """Verify a manifest entry and extract its archive.

    Returns
    -------
    binary
        Path to the extracted executable.
    version
        CLI version from the manifest.
    """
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

    return extract_archive(archive, directory), version


def verify(platform: str) -> None:
    """Verify the downloaded release executable on the native runner."""
    data = verify_download(DOWNLOAD, platform)
    if data != json.loads((PACKAGE / 'metadata.json').read_text('utf-8')):
        raise ValueError('Downloaded metadata differs from the original')

    EXTRACTED.mkdir()
    binary = extract_archive(DOWNLOAD / data['filename'], EXTRACTED)
    if (EXTRACTED / LICENSE).read_bytes() != LICENSE.read_bytes():
        raise ValueError('Unexpected license contents')
    check_executable(binary, platform)


def manifest() -> None:
    """Require one verified archive per target from the same commit."""
    if set(DOWNLOAD.iterdir()) != {DOWNLOAD / f'binary-{p}' for p in TARGETS}:
        raise ValueError('Expected one download per supported platform')

    if (
        os.environ.get('GITHUB_REF_TYPE') == 'tag'
        and os.environ['GITHUB_REF_NAME'] != f'v{VERSION}'
    ):
        raise ValueError(f'Tag must match CLI version v{VERSION}')

    artifacts = []
    for platform in TARGETS:
        entry = verify_download(DOWNLOAD / f'binary-{platform}', platform)
        del entry['version'], entry['commit']
        artifacts.append(entry)

    data = {
        'commit': os.environ['GITHUB_SHA'],
        'version': VERSION,
        'artifacts': artifacts,
    }
    Path('target/manifest.json').write_text(json.dumps(data, indent=2) + '\n', 'utf-8')


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    for name in ('target', 'pack', 'verify'):
        commands.add_parser(name).add_argument('platform', choices=TARGETS)
    commands.add_parser('manifest')
    args = parser.parse_args()

    match args.command:
        case 'target':
            if os.environ['RUNNER_ARCH'].lower() != args.platform.split('-')[1]:
                raise ValueError(f'Wrong runner architecture for {args.platform}')
            print(TARGETS[args.platform])
        case 'pack':
            pack(args.platform)
        case 'verify':
            verify(args.platform)
        case 'manifest':
            manifest()


if __name__ == '__main__':
    main()
