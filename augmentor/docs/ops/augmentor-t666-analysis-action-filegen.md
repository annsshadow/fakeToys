# augmentor t666：Analysis 11 动作加文件代际守卫

## 1. 问题与依据

t651 巡检候选 1（P1）：`augmentor/web/src/pages/Analysis.tsx` 仅 `loadAnalysis` 有 `analysisSeq`（请求序号），`handleFileChange` 未递增动作代际；clean/benchmark/visualize/profile/evaluate/search/semantic/stats/features/compare/impact 共 11 个动作 handler 直接 `setX(await ...)`，失败 `catch` 直接 `clearByAction` + `failAction` 并写入指向旧文件参数的 `retryRef`。复现路径：在 a.json 点「运行数据清洗」（慢）后立即切到 b.jsonl，迟到的 a 成功回执会把 a 的读数写进 b 页，迟到的失败会弹 a 的错误并留下指向 a 参数的重试闭包。

参考同族既有范式：`Quality.tsx` 与 `Security.tsx` 的 `fileGenRef` 代际守卫、`System.tsx` 的 `lineageSeqRef`。按最小改动原则仅在 Analysis.tsx 加代际序号，不改后端契约、不改错误文案、不改按钮与结果语义。

## 2. 改动内容（范围仅 augmentor/，按提交后 HEAD 行号）

- 提交 `e921bf5c3`（fix，1 文件 +65/−23）：`augmentor/web/src/pages/Analysis.tsx`
  - :333 新增 `fileGenRef = useRef(0)`；:364 `handleFileChange` 在清 `actionErrors`/`retryRef` 同处递增 `fileGenRef.current`，并保留原有 `clearByAction` 全量结果清理（含 `statsFields`/`statFieldUniverse` 与 secondary file 耦合结果）。
  - 11 个动作 handler（:411/:432/:453/:474/:495/:518/:545/:575/:605/:626/:651）在 `beginAction` 后捕获 `generation = fileGenRef.current`；`await` 之后与 `catch` 入口各加 `if (fileGenRef.current !== generation) return`（共 22 处守卫），过期响应与错误一律丢弃；`finally` 仅调用 `endAction(action)` 清自身 busy，不触碰其他动作。
- 提交 `1fa2eb4f0`（test，1 文件 +462）：`augmentor/web/src/pages/Analysis.fileGen.test.tsx`
  - :125 `deferred` 工具；:199 两例 cleanData 挂起请求（切文件后 resolve 旧成功 / reject 旧失败）；:404 表驱动 11 动作失败同型断言 + benchmark/profile/impact 成功代表子集，共 16 用例。

## 3. 参考依据

- 任务书 t651-1 / t666 验收条件与 RED 判据；参考 `Quality.tsx`、`Security.tsx` 代际守卫写法。
- AGENTS.md：手术式最小改动、先调研后改、不吞异常、定向验证与真实结果记录。

## 4. 验证方式与实际结果

- RED（父版反证）：将 `Analysis.tsx` 临时还原为父提交 `54b8179a0` 版本（该文件 `fileGenRef` 命中 0），跑 `cd augmentor/web && npx vitest run src/pages/Analysis.fileGen.test.tsx` → **16 failed (16)**，2 errors；跑完从备份恢复修改版（22 处守卫命中一致）。
- GREEN（修复版）：
  - `cd augmentor/web && npx vitest run src/pages/Analysis.fileGen.test.tsx src/pages/Analysis.loadRace.test.tsx` → **2 files, 17 passed**（fileGen 16 + loadRace 1），EXIT=0。
  - `cd augmentor/web && npx tsc --noEmit` → 无输出，EXIT=0。
  - `cd augmentor/web && npx eslint src/pages/Analysis.tsx src/pages/Analysis.loadRace.test.tsx` → 无输出，EXIT=0。
- 秘密扫描：`cd augmentor && python -m pytest tests/test_secrets_leak.py -q --no-cov` → **1 passed, 1 skipped**（真值子串规则因本地 `.local.keys` 不存在而按设计跳过；凭据形状/IP/URL 守卫已执行通过），命中 0 违规。
- 写域：三次提交仅含 `augmentor/web/src/pages/Analysis.tsx`、`augmentor/web/src/pages/Analysis.fileGen.test.tsx` 与本台账；工作区无关的 `augmentor/tests/unit/test_config.py` 与 in-flight `oa4rust` 文件未暂存、未提交。

## 5. 遗留风险与边界

- **真实浏览器/截图级切文件走查未做**：按用户暂停指令仅做最小收尾（精确路径分批提交与台账），未启动浏览器或截图验证；该体验层确认交由后续独立验收补齐。
- 本次未重跑全量 vitest / 全量 pytest；仅按契约执行定向 Analysis 测试、tsc、eslint 与秘密守卫。
- 11 个动作的成功路径仅抽检 clean/benchmark/profile/impact，其余 8 个动作以失败路径同型断言覆盖；成功路径共享同一 `generation` 守卫模式。
