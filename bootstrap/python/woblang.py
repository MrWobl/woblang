#!/usr/bin/env python
from __future__ import annotations

import sys
from pathlib import Path

# Allow running without installing the package
ROOT = Path(__file__).resolve().parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from woblang.main import run_file, run_repl  # noqa: E402


def main(argv: list[str]) -> int:
    if len(argv) > 2:
        print("Usage: python woblang.py [script.wbl]", file=sys.stderr)
        return 2
    if len(argv) == 2:
        return run_file(argv[1])
    run_repl()
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
