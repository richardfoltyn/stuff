"""List SMCL syntax candidates for manual review in stuff_stata_stdlib.

Run with help topics, e.g. python3 scripts/extract_stata.py summarize regress.
Only table keys and syntax diagrams are relevant. Nested argument values,
example commands and prose are not option names. Review variants separately.
"""

import re
import sys
from pathlib import Path

TAG = re.compile(
    r'\{(?:cmdab:|cmd:|opth?\s+)([a-z][a-z0-9_]*)(?::([a-z0-9_]*))?:?(?=[(}])'
)


def candidates(path: Path) -> list[str]:
    """Extract names, minimum lengths and argument forms in diagram order."""
    rows = []
    active = diagram = False
    for line in path.read_text().splitlines():
        if line.startswith('{title:'):
            active = line.startswith(
                ('{title:Syntax', '{title:description_of_weights}')
            )
            diagram = False
        if not active:
            continue

        if header := re.match(r'\{synopthdr\s*:(\w+)', line):
            rows.append(f'[{header[1]}]')
            continue

        # Stop at the first key in a synopt row, before its description.
        table = re.match(r'\{synopt\s*:\s*', line)
        if table:
            line = line[table.end() :].split('}', 1)[0] + '}'
        else:
            if not line.strip() or line.startswith(
                ('{pstd}', '{p 4 ', '{synopt', '{phang}')
            ):
                diagram = False
            if re.match(r'\{(?:p [89] |col 9\}|phang2\})', line):
                diagram = True
            # Some syntax sections also contain ordinary paragraphs
            # (for example numbered instructions about braces).
            if not line.lstrip().startswith(('{', '[', 'type any of')):
                continue
            if not diagram and not re.match(r'\s+(?:type any of|\{cmdab:)', line):
                continue

        names = []
        for tag in TAG.finditer(line):
            name = tag[1] + (tag[2] or '')
            argument = '()' if line[tag.end()] == '(' else ''
            names.append(f'{name}/{len(tag[1])}{argument}')
        if names:
            rows.append(('  ' if table else '') + ' '.join(names))

    return rows


def main() -> None:
    for topic in sys.argv[1:]:
        if not topic.isidentifier():
            raise SystemExit(f'Invalid topic {topic!r}')
        print(topic)
        editions = {}
        for version in (18, 19):
            path = Path(f'/opt/stata/{version}/ado/base/{topic[0]}/{topic}.sthlp')
            editions[version] = candidates(path)

        if editions[18] == editions[19]:
            print('18/19', *editions[18], sep='\n')
        else:
            for version, rows in editions.items():
                print(version, *rows, sep='\n')


if __name__ == '__main__':
    main()
