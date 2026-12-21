# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""API 包

显式契约：`__all__` 为空——包级不声明任何未绑定的导出，`from api import *`
不会往调用方命名空间塞任何东西。要用子模块请显式导入：`from api import main`
或 `from api.main import app`。

历史备注（CPython 3.12.10 实测）：这里曾写 `__all__ = ["main"]`。当时包内
并没有绑定 `main`，但 `from api import *` 并不会抛 AttributeError——导入系统
会自动导入 `__all__` 里列出的同目录真实子模块 `main.py`，把它作为子模块带回
命名空间。那不是幽灵导出，只是让包级 star-import 依赖了对子模块的隐式解析。
改回空列表是把「包级不导出未绑定名字」写成明确的契约，并不是说原来的写法会
报错；以上行为只在 3.12.10 上实测，未对其他版本逐一验证。
"""

__all__: list[str] = []
