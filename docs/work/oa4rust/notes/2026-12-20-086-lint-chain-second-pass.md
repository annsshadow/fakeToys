# lint 清零链第二段：--write 后残余断言定性（t653）

- 日期：2026-12-20
- 前置：t650（note 085，已提交 afef2ac21）把 13 个测试的源码文本断言改成空白归一化。
- 结论：**未完成**。执行 `biome check --write frontend mobile` 后，15 个文件仍是 **23 failed / 103 passed**，与 t650 前同数。按任务步骤 5 已 `git restore` 掉格式化，工作树回到干净且全绿。

## 1. 实测

```
pnpm exec biome check --write frontend mobile     # WRITE=1（仍有残余诊断）
pnpm exec vitest run <15 个受影响文件>
 Test Files  15 failed (15)
      Tests  23 failed | 103 passed (126)
```

## 2. 为什么空白归一化不够（定性）

t650 只折叠了空白。残余红的断言还有两类**非空白**差异：

1. **引号归一化**：biome format 会把单引号字符串改成双引号（`'x'` → `"x"`）。任何 `toContain("... '...' ...")` 的断言都会碎，折空白救不了。
2. **import 重排**：`assist/source/organizeImports` 会重排/合并 import。断言 import 行或顺序的用例必须改成行为断言（组件渲染、mock 调用），宽松正则也救不了顺序。

另外一部分断言用的是变量/模板串/`toMatch` 精确串/`includes`，t650 的变换刻意没动它们。

## 3. 当前状态（干净且全绿）

- `git restore frontend mobile` 之后：`frontend/mobile` dirty = 0（t650 的已提交改动保留）。
- 全量 `pnpm exec vitest run` → **0**（358 files / 2669 tests）。
- `pnpm typecheck` → 0。
- `node scripts/check-docs-integrity.mjs` → 0。

## 4. 下一步（可执行方案）

1. 把归一化扩展为「空白 + 引号 + 尾随逗号」：`s.replace(/\s+/g,' ').replace(/["']/g,'"').replace(/,\s*([)\]}])/g,'$1').trim()`。
2. 对 import 相关断言逐条改行为断言（渲染/mock 调用），并在 note 记「原断言 → 新断言 → 等价理由」。
3. 再跑 `--write` + 15 文件 + 全量；全绿后才保留格式化。
