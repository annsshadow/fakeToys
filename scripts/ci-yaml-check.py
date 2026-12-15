# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
import sys
from pathlib import Path

import yaml

for raw in sys.argv[1:]:
    path = Path(raw)
    with path.open(encoding="utf-8") as handle:
        yaml.safe_load(handle)
    print(f"parsed {path}")
