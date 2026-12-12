# R113 RED 证据：场均时长单位跨端口径一致

## 验证命令
`cd laiyipao/miniapp && npx vitest run src/styles/r113AvgDurationUnit.contract.test.ts --reporter=verbose`

## 基线
HEAD=f4aef2dc2c2355bb956b432370bc1927dbcd72cf（未提交）。
契约真实 fs.readFileSync 读 battles.vue / battles_r20_efficiency.test.ts / tokens.css / admin DashboardView.vue / SPEC.md；按 computed 名与文案锚点定位，不依赖行号。

## 第 1 次运行（22:02:19）
- 退出码：VITEST_RC=1（预期 RED）
- 结果：3 failed | 6 passed (9)、Test Files 1 failed (1)、v4.1.12、Duration 328ms
- 3 个失败全为真实缺口（G1/G2/G3），6 个不变量全通过，无 PARSE_ERROR。

## 第 2 次运行（22:02:22）
- 退出码：VITEST_RC=1（预期 RED）
- 结果：3 failed | 6 passed (9)、Test Files 1 failed (1)、v4.1.12、Duration 338ms
- 与第 1 次一致，RED 稳定可复现。

## 失败缺口逐条（RED 的原因）
- G1 r20Duration computed 必须先把 avg_duration_ms 除 1000 再 toFixed(1)：实测定义行 `const r20Duration = computed(() => r20Num(r20Efficiency.value?.avg_duration_ms).toFixed(1))` 不含 `/ 1000`，裸毫秒。
- G2 模板场均时长文案单位由 ms 改 s：实测 `场均时长 {{ r20Duration }}ms` 仍为 ms。
- G3 行为测试断言同步为 61.2s：实测 battles_r20_efficiency.test.ts:97 仍为 `场均时长 61234.5ms`，静态检查判定真实缺口（行为测试由实施轮改）。

## 通过的不变量（6/6）
- I1 其余三数值 computed（r20Accuracy/r20Heat/r20Leak）toFixed(1) 精度不动且无 /1000。
- I2 G132 本地命中率整数卡（注释 + Math.round(hits / shots * 100)）不动。
- I3 AI 诊断文案（近 30 天命中率 $… / replay_hash 红线）不动。
- I4 admin 口径 effNum(efficiency.avg_duration_ms / 1000) }}s 参照不动。
- I5 令牌三锚点 tokens.css:14-16 不动、业务零 --r113-。
- I6 SPEC.md 已锁定唯一修复目标与诚实边界。

## 逐字日志
见同目录 RED-raw.log（两次运行完整 stdout）。

## hygiene
- 基线 HEAD 未变；业务 vue / 令牌 / 既有契约 / 行为测试 / .gitignore 零改动。
- 产出全 UNTRACKED；零真值；零 --r113- 令牌扩散。

## 诚实边界
- 规范轮 RED 时业务 vue 与行为测试均未改，故缺口 it 真实失败，符合 test-first。
- G3 采用静态源码检查而非运行行为测试：行为测试由实施轮修改，规范轮无法预期其通过。
- GREEN 需实施轮改 battles.vue（computed /1000 + 模板 ms→s）与行为测试断言 61.2s 后同命令复跑，预期 9/9 通过。
