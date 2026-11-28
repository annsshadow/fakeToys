# R648a AttendanceApp 考勤状态值域错配甄别（P2，零源码改）

## 一、结论

考勤明细页每行「状态」列恒显 "—"，统计卡「实际出勤/迟到/请假」3/4 恒 0（仅「应出勤」=明细去重行数正确）。根因是前端状态消费值域（数字串 "1"/"2"/"3"）与后端权威值域（英文串 normal/late/init/nonesign）无交集，且后端 filter/list 端点根本不返回 checkInTime/isLate 字段使 deriveAttendanceStats 的回退路径永不触发。生产可达、误导性强，但纯展示/统计偏差，无越权无写链破坏，姓名/日期仍可读，判 P2。零源码改，仅本审计文档。

## 二、源码锚点（逐行核实）

- oa4rust/frontend/apps/desktop/src/views/AttendanceApp.vue:165 模板 "statusTxt(r.status)/statusClass(r.status)" 状态列；:160-164 姓名/日期/打卡/工时列
- AttendanceApp.vue:400-401 "statusTxt(s)" 只认 "s==='1'→正常 / s==='2'→迟到"，其余 "—"；:403-404 "statusClass(s)" 只认 1/2，其余空串
- AttendanceApp.vue:344-354 "deriveAttendanceStats(rows)"：:352 actual 认 "checkInTime??checkOutTime" 或 status 1/2；:353 late 认 "isLate===true" 或 status 2；:354 leave 认 status 3；:356-359 四张卡消费；:363 "stats computed(() => deriveAttendanceStats(records.value))"
- AttendanceApp.vue:312-322 "interface R" 声明 checkInTime/checkOutTime/isLate/status —— 仅类型声明，不代表后端真返回
- AttendanceApp.vue:375-378 "records.value = list" 唯一主赋值，list 来自 filter/list 响应；:370 真端点
- oa4rust/backend/crates/attendance_assemble_control/src/lib.rs:1296 "attendancedetail_filter_list"：:1300 require_session、:1301 detail_person_scope（归属正确，非越权）；:1306 "SELECT id, person_id, date, status, creator FROM x_attendance_detail"；:1316-1337 map 只产 id/personId/date/status 四键，无 checkInTime/checkOutTime/isLate/personName/workHours
- oa4rust/frontend/apps/desktop/src/main.ts:101-104 path "attendance" / name "AttendanceApp" / component import AttendanceApp.vue，admin 生产可达

## 三、后端 status 权威值域铁证（值域交集为空）

- lib.rs:4931-4935 POST 新建 "payload.get("status").unwrap_or("normal")" —— 默认 normal 英文串
- lib.rs:1623 "WHERE status = 'nonesign'" —— 英文串字面量查询
- lib.rs:7998-7999 "INSERT INTO x_attendance_detail (...) VALUES (..., 'init', ...)" —— 硬编码 init 英文串
- R324 真浏览器响应文档 oa4rust/docs/ops/oa4rust-r324-pc-attendance-audit.md:26 实测 "{"status":"normal"}" 英文串
- 前端生产写入 AttendanceApp.vue:803 "status: 'normal'"；:1028 "prompt('状态(如 normal/late):', 'normal')"
- 全后端 crates/attendance_assemble_control/src grep 数字 status 写入 zero（仅命中 appeal_info 表参数化 "SET status = $2"，非 x_attendance_detail 字面 1/2/3）
=> 后端写/查/实测全英文串，前端 statusTxt 只认数字串，值域交集 "∅"。

## 四、独立裁决：推翻 R646 排除结论

R646 前端侦察曾据两点排除本候选。本次独立核实，两点均不成立：
1. "后端确用字符串 status，无值域无交集实证" —— 有实证。本文 "三" 列举 unwrap_or(normal)/WHERE nonesign/INSERT init/R324 实测 normal/前端写 normal 五重证据，后端全仓无 x_attendance_detail 数字串 status 写入，与前端 1/2/3 期望值域交集为空。
2. "有 checkInTime 回退" —— 无回退。filter/list 端点 map（lib.rs:1316-1337）只产 id/personId/date/status 四键，根本不返回 checkInTime/checkOutTime/isLate；checkInTime 仅存在于前端 interface R 的类型声明（AttendanceApp.vue:317-318）与 deriveAttendanceStats 的读取表达式中，无数据喂入即为 undefined。TypeScript 类型声明不是运行时数据。
据此本次候选成立。不采信 R646 自述、也不采信队长初判，全部据源码与真实测独立裁决。

## 五、台账避重

docs/ops/current-state.md 与 related 文档对 AttendanceApp status/statusTxt/值域/checkInTime grep 结论：
- R324（台账 "304-308 / 文档 :20-56）：仅 D1 双形态解包、D2 error 信封误报、R1 建删不刷新三处，未触及 statusTxt 值域
- R300（台账 "197、文档 oa4rust-attendance-stats-fix-r300.md:12-14）：只把硬编码 45/42/3/2 改从 records 派生，且 GREEN 实现沿用了 1/2/3 值域（本缺陷正其延伸），未核权威值域
- R356（台账 "352-353）：H5 mobile attendance.vue statText 聚合修复，不同页面不同文件
- R266（台账 :3227）：MeetingApp statusTxt 值域错配，同性质不同页面，为本次判级先例（P2）
- R592/R617/R621/R631 枯竭判定不含本项；statusTxt/statusClass/值域专项 grep 零命中
=> 从未专项甄别本缺陷，避重成立。

## 六、真测试方法（vitest 真实执行，非静态文本断言）

探针 oa4rust/test-results/r648a-probe.test.ts（gitignored，.gitignore:28）：读 AttendanceApp.vue/后端 lib.rs/main.ts/R324 文档原文；用 ts.transpileModule 转译 <script setup> 后，按大括号配对提取 statusTxt/statusClass/deriveAttendanceStats 三函数源码，new Function 真实执行。后端形状行三行仅 id/personId/date/status，status 分别 normal/normal/late。
8 用例全部 passed（EXIT=0）：
- T1 三函数真实可执行且模板消费 statusTxt(r.status)/statusClass(r.status)
- T2 后端形状 normal 三行 → statusTxt 恒 "—"、statusClass 恒空串
- T3 对照：数字串 1→正常/2→迟到，而 late/init/nonesign/3 → "—"（坐实英文串不落值域）
- T4 deriveAttendanceStats 后端形状：应出勤=3（人员×日期去重），实际出勤/迟到/请假恒 0
- T5 对照：带 checkInTime 的 1 行 + status 2/3 两行 → 实际出勤=2/迟到=1/请假=1（证明回退路径本身正确，只是后端不喂数据）
- T6 后端 filter/list 段无 checkInTime/check_out_time/isLate/personName/workHours 键实证
- T7 后端英文串值域实证（unwrap_or(normal)/WHERE nonesign/INSERT init/R324 实测/前端写 normal）
- T8 路由可达与消费链（main.ts attendance 路由 + 真端点 + stats computed + records 赋值）

## 七、判级三分

P2：生产可达、每条明细状态列恒空且统计卡 3/4 恒 0，误导性强；同性质 R266 MeetingApp statusTxt、R356 H5 statText 均按 P2 修复。不升 P1（纯展示/统计偏差，无越权——后端 detail_person_scope 归属正确，无写链破坏，姓名/日期仍可读）；不降 P3（条件恒真、非偶发，无任何默认回退绕过——checkInTime 回退不存在）。

## 八、Fail Loud

未跑 GUI 端到端（无浏览器凭据），以源码函数真实执行 + R324 真浏览器响应文档交叉替代；本次为验证型零源码改，未实施修复。与 R646 排除结论的差异及逐点证据已在 "四 据实说明，未隐藏。探针日志落 gitignored 目录。

## 九、SHA256 分列（口径另注）

- docSha: 5ac2bb4596a2e627aa9e07660fcc682f3de39286ce2154a13f06ebd7d3e760c4
- runnerSha（探针源字节 SHA256，据 ops_stat revision）: 4056e52484ce3550d5ecfcc24ef439eae928a902c757d50675c0355b1f0ca551
- 口径：docSha 为本文除 docSha 行外正文按 LF 连接、去尾部换行后 UTF-8 字节 SHA256，可复算；runnerSha 为探针文件原始字节 SHA256（ops_stat revision 字段），据 meta 分列，不可由文档复算，据实说明。
- 佐证 SHA：AttendanceApp.vue=938c0839b705345ed41039f9794bfbd833b868320b735176e9bb452e5d017d21；attendance lib.rs=68d147add0972f0e7d08859a83d1e1e42c4e0f28268d2f3457fb1a4fe777fa09；R324 文档=dad9666f14c532c00f65d9f39a714a79596b3c694ddb8baadb051ee4bf78e4b5；探针日志=189edfeb50bc90a1d168bc90d673d5c0b985723ea7b0b76e35f7e9c9714292c7

## 十、修复方向（不在本轮实施）

statusTxt/statusClass 兼容后端英文值域（normal→正常、late→迟到、init/nonesign→相应文案），deriveAttendanceStats 的 actual/late/leave 同步按英文串聚合，或后端 filter/list 补返 checkInTime/isLate；两种方案需队长据数据面裁决，本次不改码。
