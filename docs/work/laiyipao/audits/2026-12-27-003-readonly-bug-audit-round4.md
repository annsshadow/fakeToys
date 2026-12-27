# laiyipao 第四轮只读 bug 审计（Round 4）

只读审计，未修改任何源码。编号 LAI4-*。

## LAI4-01（低）admin 前端 MECHANISM_EMPTY 存在 5 份重复字面量，违反同源复用约定

- **严重级别**：低（一致性/潜在缺陷，当前 5 处值均为 '—'，无功能差异）
- **文件**：laiyipao/admin/src/enemyMechanicsText.ts:12（规范源）；重复独立字面量在 laiyipao/admin/src/gemMechanicsText.ts:12、laiyipao/admin/src/levelMechanicsText.ts:5、laiyipao/admin/src/reactionMechanicsText.ts:9、laiyipao/admin/src/skillMechanicsText.ts:9
- **现象**：同一常量 MECHANISM_EMPTY 在 admin/src 下有 5 份独立字面量定义，且引号风格不一致（enemy/gem/level 用单引号 '—'，reaction/skill 用双引号 "—"）。仓库自述约定应从 '@/enemyMechanicsText' 同源复用、禁止第二份字面量。
- **期望行为**：MECHANISM_EMPTY 在 enemyMechanicsText.ts 唯一定义，其余模块从规范源再导出。
- **根因**：5 个模块各自硬编码字面量，未复用规范源；实际存在 3 条来源链（masteryMechanicsText.ts:9-10、recipeMechanicsText.ts:7-8、skinDropMechanicsText.ts:8-9、ratingMechanicsText.ts:13-16 从 '@/enemyMechanicsText' 复用；compositeMechanicsText.ts:10 从 './skillMechanicsText' 复用；chapterMechanicsText.ts:4、levelChapterText.ts:4 从 './levelMechanicsText' 复用）。
- **触发**：任何一次统一空态文案的改动（如把 '—' 改成 '·'）只改一处时，转发模块与独立字面量模块展示的空态静默分叉，WikiView 空态文案不一致，且无测试/类型约束会报错。
- **解决方案参考**：enemyMechanicsText.ts 保留唯一定义；gemMechanicsText.ts / levelMechanicsText.ts / reactionMechanicsText.ts / skillMechanicsText.ts 改为从 '@/enemyMechanicsText' 再导出并删除本地字面量；compositeMechanicsText.ts、chapterMechanicsText.ts、levelChapterText.ts 导入源统一为 '@/enemyMechanicsText'。
- **回归建议**：新增单测断言 5 个模块导出的 MECHANISM_EMPTY 严格相等，覆盖「改动规范源后全量跟随」。