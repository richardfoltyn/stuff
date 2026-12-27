"""Fetch the optional SSC runtime files into target/ssc and verify their pins.

Run explicitly before licensed integration tests. Use ``--verify`` to check
an existing cache without network access. The ordinary Rust suite needs neither.
"""

import argparse
import hashlib
import tomllib
from pathlib import Path
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
CACHE = ROOT / 'target' / 'ssc'
MANIFEST = ROOT / 'tests' / 'fixtures' / 'ssc' / 'manifest.toml'


def prepare(path: Path, url: str, expected: str, verify: bool) -> None:
    """Check a cached file or fetch its original bytes without executing it."""
    if not path.resolve().is_relative_to(CACHE.resolve()):
        raise ValueError(f'Invalid SSC cache path {path}')

    cached = path.is_file()
    if cached or verify:
        data = path.read_bytes()
    else:
        with urlopen(url, timeout=30) as response:
            data = response.read()

    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f'SHA-256 mismatch for {path} from {url}')

    if not cached:
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(data)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        '--verify', action='store_true', help='Verify cached files only'
    )
    args = parser.parse_args()
    manifest = tomllib.loads(MANIFEST.read_text(encoding='utf-8'))
    count = 0

    for package in manifest['package']:
        base = package.get('base_url', manifest['base_url'])
        for file in package['file']:
            if file.get('local'):
                path = CACHE / package['name'] / file['install']
                prepare(path, base + file['path'], file['sha256'], args.verify)
                count += 1
    print(f'Verified {count} local SSC assets in {CACHE}')


if __name__ == '__main__':
    main()
