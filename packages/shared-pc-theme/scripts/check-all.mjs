// SPDX-License-Identifier: AGPL-3.0-or-later
/** 一次运行全部共享主题包自检。 */
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { root } from './lib.mjs';

const checks = ['check-whitelist.mjs', 'check-tokens.mjs', 'check-contrast.mjs', 'check-budget.mjs'];
let failed = 0;
for (const script of checks) {
  console.log(`\n=== ${script} ===`);
  const r = spawnSync(process.execPath, [path.join(root, 'scripts', script)], { stdio: 'inherit', cwd: root });
  if (r.status !== 0) failed++;
}
if (failed) {
  console.error(`\n${failed} 项自检失败`);
  process.exit(1);
}
console.log('\n全部自检通过。');
