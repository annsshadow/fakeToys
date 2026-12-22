# C9 设计系统收敛：vite 断言改真实配置数据（t780）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 088 的 P1 行 `apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts`（vite.config.ts，P1，可行为化=部分）。
- 理由：vite 配置是**可导入的真实对象**，可以直接检查 plugins / manualChunks 的真实行为，而不是对配置源码做文本匹配。
- 先确认无同文件冲突：`git status` 里没有 C9 或 vite.config.ts 的其他在途改动。

## 1. 逐条判断

| it（行号） | 判断 | 处置 |
|---|---|---|
| ① it1（:34-66）o2-design.css 的 @theme/:root 令牌值 | jsdom 不算样式，CSS 文本是唯一证据 | **保留**（样式令牌） |
| ① it2（:68-75）三层声明 + styles 目录只有一份 | 文件/文本 | **保留**（目录内容属静态事实） |
| ① it3（:77-80）o2-* 引用 ≥555 | 统计源码 | **保留**（量面守卫） |
| ① it4（:82-86）tailwindcss 插件 + package.json | **可行为化** | **已改**：拍平真实 `viteConfig.plugins` 取插件名（含 tailwindcss/vue）+ 解析 package.json 依赖 |
| ② it1（:90-94）main.ts 无 naive-ui/NConfigProvider | main.ts 有副作用 | **保留** |
| ② it2（:96-102）main.ts 渲染 RouterView、挂载点 | 同上 | **保留** |
| ② it3（:104-110）无 UnoCSS 插件 | **可行为化** | **已改**：真实 plugins 里没有 unocss，且有 vue |
| ② it4（:112-116）无 naive 分包 | **可行为化** | **已改**：直接调用真实 `manualChunks`：naive-ui → undefined，vue → 'vue'（正对照） |
| ② it5（:118-125）内存变异反证 | 元测试 | **已删**，覆盖者 = **外部注入证明**（下） |

## 2. 注入证明

在 `manualChunks` 的分组里加 `naive: ['naive-ui']`：

```
AssertionError: expected 'naive' to be undefined
Tests  1 failed | 7 passed (8)      INJECTED=1
vite.config.ts SHA256 还原一致，复跑 8 passed
```

## 3. 格式无关证明（成对）

只把 `import tailwindcss from '@tailwindcss/vite'` 的引号改成双引号：

```
新断言（真实配置）: Tests 全过      NEW=0
旧断言（HEAD 版 C9）: Tests 1 failed | 8 passed (9)   OLD=1
vite.config.ts SHA256 还原一致
```

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（C9） | 0（8 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（2641 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |
