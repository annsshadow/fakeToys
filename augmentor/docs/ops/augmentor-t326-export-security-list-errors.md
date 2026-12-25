# t326 台账：Export / Security 清单取数的错误面与重试

## 1. 改动

- `augmentor/web/src/pages/Export.tsx`：导出格式清单从
  `getExportFormats().then(...).catch(toast)` 改为三态状态机
  （`formatsLoading` 初值 true / `formatsError`）：
  失败时错误面带 detail 并可重试；已取到的清单**不被失败清掉**，并注明
  「下方选项仍为上次成功读数」；后端返回空清单时给明确说明与重试。
  「格式预览」卡片另加常驻「刷新格式」按钮（失败后仍能保留旧清单再刷新）。
  原来的 toast 移除（错误不再只活几秒）。
- `augmentor/web/src/pages/Security.tsx`：「可用的 PII 模式」卡片同口径：
  错误面 + 重试、旧标签保留（注明上次成功读数）、
  「后端未返回 PII 模式清单」与「当前没有可用的 PII 模式」两种空态说明；
  卡片 extra 在计数 Tag 旁加「刷新」按钮。原来的 toast 移除。
- 用例：`augmentor/web/src/pages/Export.test.tsx` 新增
  describe「Export 导出格式清单三态（t326）」三支；
  `augmentor/web/src/pages/Security.test.tsx` 新增
  describe「Security PII 模式清单三态（t326）」三支。
  每支的 beforeEach / afterEach 都用 `mockReset()` 复原实现，
  防上一支没消费掉的 once 队列漏给下一支。

## 2. 依据

- 任务 t326 描述（源自 t323 批2）：失败要错误可见 + 重试按钮，
  失败保留已有清单，空态给明确说明，行为与 t235 的三态口径一致。
- 既有形状参考：`augmentor/web/src/components/FileOptionsStatus.tsx`
  （antd v6 的 Alert 用 title / description；错误面的 description 里
  放 detail 与重试按钮）与台账
  `augmentor/docs/ops/augmentor-t235-file-options-three-states.md`。

## 3. 验证

- RED：把 `augmentor/web/src/pages/Export.tsx` 与
  `augmentor/web/src/pages/Security.tsx` 临时换回 HEAD 版本（用例不动）
  ⇒ t326 六支全部失败（6 failed / 17 skipped）；恢复后同一命令 23 passed。
- 定向：Export + Security 两个测试文件 23 passed。
- 全量 web：74 文件 709 支全过。
- `npx tsc --noEmit`：EXIT 0；`npx eslint`（4 个改动文件）：EXIT 0。
- 反证方式：失败面断言 detail 原文（formats down / pii down）；
  「保留旧清单」用下拉 option 与旧 Tag 断言，不是只看按钮消失。

## 4. 结果

- 提交 A：代码 + 用例；提交 B：本台账。

## 5. 遗留风险

- 本轮环境没有可用的浏览器后端（bcdp backend=none），未做真实浏览器验收；
  UI 形状与 t235 同源，由 6 支组件用例覆盖三态与保留旧数据。
- 常驻刷新按钮与 t235 的「刷新列表」一致，不区分数据来源；
  空态只是信息级提示，不阻断页面其它动作（下拉无选项而已）。
- antd v6 的两字按钮会自动插空格（如「重试」渲染成「重 试」），
  用例用 `/重\s*试/` 匹配，日后改按钮文案要同步。
