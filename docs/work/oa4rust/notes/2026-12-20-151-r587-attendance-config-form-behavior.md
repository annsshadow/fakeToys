# 2026-12-20 R587 考勤写入口内联表单断言收口

- 任务：t832（attempt 2），note 088 分诊表 #40（P1，标"0 条断言"，251 行）
- 指定行文件：`apps/desktop/src/views/R587.attendanceConfigForm.contract.test.ts`（目标 AttendanceApp.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 088 / 134；未碰 `.local.keys`；未 git 操作。

## 背景与判定口径

分诊表 #40 标"0 条断言"是脚本漏判（同前序多单）：守卫用 `expect(await guard('Gx').run(source)).toBe('')` 包裹形式，脚本只识别 `expect(source).toContain(...)` 故判 0。原测试 13 it：基线 + G1-G8 守卫（9 it）+ 反证 ①②③④（4 个内存变异元测试），`@vitest-environment node`。AttendanceApp.vue 2408 行大组件，整页真挂载 mock 成本高（t812/t814 先例已确立本族无真挂载）。

## 逐条判定

| 守卫 | 原断言形态 | 判定 | 理由 / 覆盖 |
|---|---|---|---|
| G1 | extractFn 提取 7 函数体 `!body.includes('prompt(')` | **保留，token 正则化** | 函数体源码检查，7 函数无运行时全面覆盖（仅 G7 执行 addGroup 必填路径），jsdom 难挂载；`prompt\s*\(` 容忍空白 |
| G2 | 模板 `id="xxx"` / `<label for="xxx">中文</label>` / `data-testid="attendance-config-form"` 精确 needle | **保留，精确 needle → 容忍空白/引号正则** | 模板接线，jsdom 难断言模板写法形态；`idRe` / `labelRe` / `RE_CONFIG_FORM` |
| G3 | `src.includes("'文案'")` / `{{ configSubmitText }}` / `>取消</button>` | **保留，精确 needle → 正则** | 文案字面量 + 模板接线；引号正则 + `RE_SUBMIT_BIND` / `RE_CANCEL` |
| G4 | `data-testid="attendance-config-error" role="alert"` 精确 needle | **保留，精确 needle → 正则** | 模板接线；`RE_CONFIG_ERROR`（容忍属性间空白/引号） |
| G5 | extractFn 函数体 `guardedWrite(` / `toast.success(` | **保留，token 正则化** | 同 G1 理由；`RE_GUARDED` / `RE_TOAST_OK` |
| G6 | extractFn 函数体 `RELOAD[name]`（`switchMore('v2group')` 等） | **保留，token 正则化** | 同 G1 理由；`reloadRe` 容忍空白/引号 |
| G7 | `blankGroupRequest` new Function 真执行 addGroup 必填校验 | **保留（调用级行为断言）** | 运行时真执行，最有价值 |
| G8 | 模板 `@click="openConfigForm('kind')"` 精确 needle | **保留，精确 needle → 正则** | 模板接线；`entryRe` |
| 反证 ①②③④ | replaceOnce 内存变异 → failuresOf 判红 | **删** | 覆盖者 = 外部注入反证（改真实源文件 → 实跑 vitest → 判红 → SHA 还原），比内存变异更贴近真实、不依赖测试内 replaceOnce 锚点 |

改写后 9 独立 it（基线 + ①-⑧），删除 4 个内存变异元测试 + `replaceOnce`。所有模板/函数体接线 token 改容忍空白/引号正则，G7 调用级行为保留。

## 外部注入反证（改真实源文件 → 实跑判红 → SHA256 还原）

源文件 `AttendanceApp.vue` SHA256 基准 `383934EEDD3F865BEF40D24DBE86FA2B8C70E566FBB3A8BCFF737530DDD199AE`。

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| prompt | addGroup 的 groupName 改回 `await prompt('groupName:','')` | 基线 + ① | 还原一致 |
| required | 删 addGroup 必填校验 | 基线 + ⑦ | 还原一致 |
| guarded | addWorkplace 去 `guardedWrite` | 基线 + ⑤ | 还原一致 |
| reload | 删 addGroup 的 `switchMore('v2group')` | 基线 + ⑥ | 还原一致 |

各 `EXIT=1`、精确红对应守卫 it、其余绿；`finally` 还原后 SHA 均等于基准。

**格式不误报验证**：`label_fmt`（label 文本加空格）注入 `EXIT=0` 不红——这是正则化后的**预期正确行为**：格式变化不应判红（旧精确 needle 会红，正是收口目的）。

## 格式无关证明（只改空白/引号）

模板接线做等价格式变异（label 文本加空格、`data-testid`/`role` 属性改单引号+多空格、mustache 加空格、`switchMore` 引号改双+加空格），行为不变：
- 4 个旧精确 needle 命中数 **0**（旧精确断言会红）
- 新正则断言：`Tests 9 passed (9)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/views/R587.attendanceConfigForm.contract.test.ts`（原 13 it / 改写后 9 it） | 9 passed，exit 0 |
| 4 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（= `tsc --noEmit`） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`AttendanceApp.vue` 源文件无残留（各注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行 #40 的契约断言已收口：G7 调用级行为保留；G1-G6/G8 的源码/模板接线 token 全部改容忍空白/引号正则（jsdom 难挂载、无运行时全面覆盖，写理由保留）；4 个内存变异元测试删除改外部注入反证。4 组注入精确红 + SHA 还原、格式无关证明通过、格式不误报已验证。
