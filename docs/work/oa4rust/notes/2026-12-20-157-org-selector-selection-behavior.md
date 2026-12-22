# 2026-12-20 OrganizationSelector 选择契约断言收口（note 152 行，唯一后缀 org-selector-selection）

- 任务：t847（attempt 2），note 152 清单行
- 指定行文件：`packages/ui/src/components/OrganizationSelector.test.ts`（65 行 / 6 断言，目标 OrganizationSelector.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 152/088/134；未碰 `.local.keys`；未 git 操作。
- 编号说明：note 编号并发冲突严重（150/151/154 各有多份，156 已被 login-screen-performance 占），本 note 用 157 + 唯一后缀 `org-selector-selection` 避免再撞；与 `2026-12-20-154-organization-selector-aria-state-behavior.md`（同组件不同测试）非同一文件。

## 背景与逐条判定

原测试 3 it：① 编译后组件契约（ssrLoadModule 取 props/emits）、② 搜索/选择事件 3 条源码文本断言、③ item key/single/max 3 条源码文本断言。脚本计"6 断言"指 ②③ 的 toContain。

| 原断言 | 判定 | 覆盖 / 理由 |
|---|---|---|
| ① 编译后 props/emits 契约 | **保留** | 运行时可读的真实结构（非源码文本），`arrayContaining` 校验 6 props + 3 emits |
| ② `await props.searcher(activeType.value, keyword.value.trim())` | **删，改真挂载行为** | 注入 searcher，真提交搜索 form，断言调用参数（当前类型 + trim 后关键词）+ 结果进 DOM |
| ② `emit('update:modelValue', value)` / `emit('change', value)` | **删，改真挂载行为** | 真点击结果项，监听两个 emit 同时触发且携带选中项 |
| ③ `return \`${item.type}:${item.id}\`` | **删，改真挂载行为** | 构造同 id 不同 type 两项，断言选中态只匹配同 type+id（源码断言无法覆盖此行为） |
| ③ `if (props.mode === 'single')` | **删，改真挂载行为** | single 模式真挂载，选第二项断言只保留最新一项 |
| ③ `if (props.max && ...)` | **删，改真挂载行为** | max=1 已满真挂载，再选断言不 emit |

改写后 6 独立 it（①编译契约 + ②-⑥ 真挂载行为），删除全部 6 条源码文本断言与 readFileSync（仅 it1 的 ssrLoadModule 保留，只取 props/emits 不挂载）。

## 挂载范式（关键教训）

- **不能用 ssrLoadModule 的产物在 jsdom 下 createApp 挂载**：SSR 编译块不含 CSS modules 运行时，setup 时 `Cannot read properties of undefined (reading 'modules')` 崩（实测 5 it 全红）。
- 正解：真挂载用 `import OrganizationSelector from './OrganizationSelector.vue'`（vitest 的 vite 配置处理 alias/SFC 编译），it1 的编译契约仍用 ssrLoadModule（只取结构不挂载）。
- 依赖处理：vi.mock `@oa4rust/sdk`（提供 api + ORGANIZATION_SELECTOR_TYPES），注入自定义 searcher 绕开默认 searchOrganizationSelector 的 SDK 调用。canvas/rAF 无关（本组件无动画）。
- 这与 t841(passwordA11y 用 SSR 渲染属性)、t844(lifecycle 用真挂载 spy) 构成第三种范式：**有交互的组件行为用 vitest 原生 import + createApp 真挂载**。

## 外部注入反证（改真实源文件 → 真挂载判红 → SHA256 还原）

源文件 `OrganizationSelector.vue` SHA256 基准 `8878E8E0F4A1B214F0E9C0E010AB954FE75D8A62413AAE7461D0D01909F369C7`。

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| no_emit_model | 删 `emit('update:modelValue', value)` | ③ ⑤ | 还原一致 |
| single_off | `if (props.mode === 'single')` → `if (false)` | ⑤ | 还原一致 |
| max_off | max 守卫 → `if (false)` | ⑥ | 还原一致 |
| itemkey_id_only | itemKey `${type}:${id}` → `${id}` | ④ | 还原一致 |

各 `EXIT=1`、精确红对应 it；`finally` 还原后 SHA 均等于基准。`itemkey_id_only` 红④ 证明行为断言能捕获"同 id 不同 type 被误判为同一项"——源码正则无法覆盖。

## 格式无关证明（只改空白/引号）

组件逻辑做等价格式变异（emit 调用加空格、if 条件加空格双引号、模板字符串加空格），运行时语义不变：
- 3 个旧精确 needle 命中数 **0**（旧源码断言会红）
- 新真挂载行为断言：`Tests 6 passed (6)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/components/OrganizationSelector.test.ts`（6 it） | 6 passed，exit 0 |
| 4 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（packages/ui） | exit 0（首跑报 `OrganizationSelector.test.ts(80,62) unknown not assignable to unknown[]`——error handler push 类型标注，改为 `push([e])` 后 exit 0，与断言逻辑无关） |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`OrganizationSelector.vue` 源文件无残留（各注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行的 6 条源码文本断言全部改为真挂载行为断言（搜索调用+参数、双 emit、item key 的 type 区分、single/max 守卫），编译契约 it 保留。4 组注入精确红 + SHA 还原、格式无关证明通过。关键教训：有交互的组件行为必须用 vitest 原生 import 真挂载，不能用 ssrLoadModule 产物挂载（CSS modules 运行时缺失会崩）。
