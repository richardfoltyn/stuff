"""Build and test Linux packages from verified release archives."""

import argparse
import hashlib
import os
import shutil
import subprocess
from pathlib import Path

from binaries import (
    DOWNLOAD,
    EXTRACTED,
    LICENSE,
    VERSION,
    check_executable,
    extract_verified_archive,
)

ARCHITECTURES = {
    'linux-x64': ('amd64', 'x86_64'),
    'linux-arm64': ('arm64', 'aarch64'),
}
OUTPUT = Path('target/packages')


def build_package(
    kind: str, arch: str, filename: str, image: str, license_dir: str
) -> None:
    """Test the installed package before writing its release checksum."""
    package = OUTPUT / filename
    env = os.environ | {
        'STUFF_ARCH': arch,
        'STUFF_VERSION': VERSION,
    }
    subprocess.run(
        [
            'nfpm',
            'package',
            '--config',
            'scripts/nfpm.yaml',
            '--packager',
            kind,
            '--target',
            package,
        ],
        env=env,
        check=True,
    )
    subprocess.run(
        [
            'docker',
            'run',
            '--rm',
            '-v',
            f'{OUTPUT.resolve()}:/packages:ro',
            '-v',
            f'{EXTRACTED.resolve()}:/expected:ro',
            '-v',
            f'{Path("scripts/test-package.sh").resolve()}:/test.sh:ro',
            image,
            'bash',
            '/test.sh',
            kind,
            filename,
            VERSION,
            arch,
            license_dir,
        ],
        check=True,
    )
    with package.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    (OUTPUT / f'{filename}.sha256').write_text(f'{digest}  {filename}\n', 'utf-8')


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('platform', choices=ARCHITECTURES)
    platform = parser.parse_args().platform
    deb_arch, rpm_arch = ARCHITECTURES[platform]
    EXTRACTED.mkdir()
    binary, version = extract_verified_archive(
        DOWNLOAD / 'manifest/manifest.json',
        DOWNLOAD / f'binary-{platform}',
        os.environ['GITHUB_SHA'],
        platform,
        EXTRACTED,
    )
    if version != VERSION or (EXTRACTED / LICENSE).read_bytes() != LICENSE.read_bytes():
        raise ValueError('Unexpected CLI version or license')
    check_executable(binary, platform)

    shutil.copyfile('THIRD-PARTY-LICENSES.txt', EXTRACTED / 'THIRD-PARTY-LICENSES.txt')
    OUTPUT.mkdir()
    build_package(
        'rpm',
        rpm_arch,
        f'stuff-{version}-1.{rpm_arch}.rpm',
        'fedora:43',
        '/usr/share/licenses/stuff',
    )
    build_package(
        'deb',
        deb_arch,
        f'stuff_{version}-1_{deb_arch}.deb',
        'ubuntu:24.04',
        '/usr/share/doc/stuff',
    )


if __name__ == '__main__':
    main()
