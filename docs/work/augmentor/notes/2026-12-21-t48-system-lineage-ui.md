# t48 · System 血缘管理 UI：收编 t12 遗留改动

任务：t48（依赖 t40）。范围：`augmentor/web/src/pages/System.tsx`、`augmentor/web/src/pages/System.lineage.test.tsx`、本 note。

## 问题依据（t12 起）

- 原页面用 `window.prompt` 手敲 dataset id 建边、用独立按钮注销数据集：手敲 id 易错、看不到已登记的数据集、注销不知道会连带清掉哪些边。
- t12 已实现但未提交的改动（本次收编，不改变其行为）：三个下拉（源数据集/目标数据集/依赖类型，选项来自 `listDependencyDatasets`），按行 Popconfirm 注销，错误详情统一走 `apiErrorDetail`。

## 本次补充的边界用例（先红后绿）

- 建边成功后清空两个数据集选择（类型保留）；失败时保留选择，改类型即可重试。
- 注册表为空时只提示「先选源数据集和目标数据集」，不发请求。
- 请求在途时按钮 loading，重复点击不会再发一次。
- 注销：取消不落请求；确认后按该行 id 注销并重取血缘。

## 验证（实际结果）

- `npx vitest run src/pages/System.lineage.test.tsx --reporter=dot` → 15 passed。
- `npx vitest run src/pages/System.backup.test.tsx src/pages/System.lineage.test.tsx src/pages/System.ops.test.tsx src/pages/System.test.tsx --reporter=dot` → 4 files / 72 passed。
- `npx tsc --noEmit -p tsconfig.json` → exit 0。
- `npx eslint src/pages/System.tsx src/pages/System.lineage.test.tsx --max-warnings 0` → exit 0。
- `npx prettier --check src/pages/System.tsx src/pages/System.lineage.test.tsx` → clean。
- `python -m pytest tests/unit/test_lineage_wiring_l232.py tests/unit/test_api_key_channel_l233.py tests/unit/test_ts_contract_types_l237.py tests/unit/test_system_ops_wiring_l234.py tests/unit/test_last_two_wiring_l236.py tests/unit/test_frontend_gate_and_toast_l317.py -q --no-cov` → 151 passed。

## 遗留风险

- 已选中的数据集被按行注销后，下拉值不会自动清掉；此时建边会被服务端拒绝（错误原话可见），需用户重选。低危，未在本次扩大范围。
- antd Select/Button/Popconfirm 本身键盘可达；jsdom 用例用 `mouseDown` 打开下拉，未做全键盘路径模拟。真实浏览器交互验收留给 t49。
- 全量 web vitest 未在本次跑完（之前 120s 超时）；受影响页面相关的 4 个 System 测试文件全绿。
