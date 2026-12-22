# 2026-12-20 LoginScreen.lifecycle 断言收口（note 152 S 行）

- 任务：t844（attempt 2），note 152 清单 S 行，复用 t841/note 153 的 LoginScreen 家族范式
- 指定行文件：`packages/ui/src/components/LoginScreen.lifecycle.contract.test.ts`（54 行 / 3 it / 4 断言 / 0 变异，目标 LoginScreen.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 152/088/134；未碰 `.local.keys`；未 git 操作。

## 背景与判定

R195 UI 包事件监听器生命周期契约：登录页 resize 监听器必须成对注册/解绑。缺陷证据：改前 onMounted 用匿名内联箭头函数注册 window resize，onBeforeUnmount 从不解绑；路由组件反复进入累积永久监听器（捕获 canvasRef）造成内存泄漏。原测试 3 it 全是源码文本断言：`readFileSync(LoginScreen.vue)` + 正则比对 add/removeEventListener 的处理器标识符。

判定：**三条都改 jsdom 真挂载运行时行为断言**。关键：这不是 DOM 属性（不能像 passwordA11y 用 SSR，SSR 不执行 onMounted/unmounted 钩子），而是**挂载/卸载副作用**——spy `window`/`document` 的 add/removeEventListener，真实 `createApp().mount()` → `unmount()`，断言 resize/visibilitychange 监听器在卸载时按**同一函数引用**解绑。这直接验证运行时无泄漏，且能证明"具名稳定引用"（add/remove 是同一函数）而完全不读源码文本。

## 改写后断言（4 独立 it，真挂载行为）

- ① onMounted 注册恰好 1 个 resize 监听器，处理器是函数引用（可解绑）。
- ② onBeforeUnmount 按同一引用解绑 resize（removed.resize[0] === registered）。
- ③ visibilitychange 监听器同样成对注册/解绑（同引用）。
- ④ 反复 mount/unmount 3 轮，每轮注册的都独立解绑（无累积）。

依赖处理：vi.mock `@oa4rust/sdk` / `@oa4rust/sdk/vue`(useSession) / `vue-router`(useRouter/useRoute)；canvas `getContext` stub 成 no-op 对象（jsdom 无 2d 上下文）、`requestAnimationFrame`/`cancelAnimationFrame` stub，使粒子动画副作用安全运行。spy 按事件类型收集 add/remove 的处理器引用。afterEach unmount + restoreAllMocks + unstubAllGlobals 保证隔离。

## 外部注入反证（改真实源文件 → 真挂载判红 → SHA256 还原）

源文件 `LoginScreen.vue` SHA256 基准 `EF06CE3F39B71CC33587CE788EEAB693EB0AC0E8FD87C25B5D21D8EF02369DBC`。

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| no_remove_resize | 删 `window.removeEventListener('resize', handleResize)` | ② ④ | 还原一致 |
| anon_add | 注册改匿名箭头 `() => handleResize()`（模拟原缺陷） | ② ④ | 还原一致 |
| no_remove_visibility | 删 `document.removeEventListener('visibilitychange', …)` | ③ ④ | 还原一致 |

各 `EXIT=1`、精确红对应 it；`finally` 还原后 SHA 均等于基准。`anon_add` 红②④ 是关键证据：真挂载行为断言精准捕获了"add 与 remove 引用不同"的原缺陷——这是源码正则（只看 add 存在）做不到的，证明行为化确实增强了检测力。

## 格式无关证明（只改空白/引号）

监听器调用做等价格式变异（add/removeEventListener 调用加空格、引号双改单），运行时语义不变：
- 3 个旧精确 needle 命中数 **0**（旧源码断言会红）
- 新真挂载行为断言：`Tests 4 passed (4)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

行为断言对格式变化天然不敏感；格式抖动不再误报，语义变化（删解绑/改匿名）仍精确判红。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/components/LoginScreen.lifecycle.contract.test.ts`（原 3 it / 改写后 4 it） | 4 passed，exit 0 |
| 3 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（packages/ui） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`LoginScreen.vue` 源文件无残留（各注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行（note 152 S 行）的 3 条源码断言全部改为 jsdom 真挂载运行时行为断言，并拆为 4 个独立 it。3 组注入精确红 + SHA 还原、格式无关证明通过。`anon_add` 注入证明行为断言能捕获"匿名函数无法解绑"的原缺陷（源码正则做不到）。本行与 t841(passwordA11y) 共同构成 LoginScreen 家族收口范式：DOM 属性用 SSR 渲染、生命周期副作用用真挂载 spy。
