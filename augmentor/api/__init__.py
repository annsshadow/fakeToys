# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""API 包

子模块按需导入（`from api import main` 仍由导入系统解析），包级不再导出：
`__all__` 里写一个没有导入的名字，会让 `from api import *` 直接 AttributeError。
"""

__all__: list[str] = []
