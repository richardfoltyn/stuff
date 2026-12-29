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
    if path.resolve() != CACHE.resolve() / path.relative_to(CACHE):
        raise ValueError(f'Invalid SSC cache path {path}')

    cached = path.is_file()
    if verify and not cached:
        raise FileNotFoundError(f'Missing SSC asset {path}')

    if cached:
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
    parser.add_argument(
        '--data', nargs='+', help='Prepare only the named package/file.dta inputs'
    )
    args = parser.parse_args()
    manifest = tomllib.loads(MANIFEST.read_text(encoding='utf-8'))
    selected = set(args.data or ())
    assets = {}

    for package in manifest['package']:
        base = package.get('base_url', manifest['base_url'])
        for file in package['file']:
            if file.get('local'):
                name = f'{package["name"]}/{file["install"]}'
                if file['role'] == 'data':
                    if not file.get('provenance') or not file.get('usage'):
                        raise ValueError(f'Missing provenance or usage for {name}')
                elif selected:
                    continue

                if not selected or name in selected:
                    assets[name] = (base + file['path'], file['sha256'])

    if unknown := selected.difference(assets):
        parser.error(f'Unknown SSC data {sorted(unknown)}')

    for name, (url, digest) in assets.items():
        prepare(CACHE / name, url, digest, args.verify)
    print(f'Verified {len(assets)} local SSC assets in {CACHE}')


if __name__ == '__main__':
    main()
