// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 一键启动：三个 Vite 子应用开发服务 + 统一 GLASS 主壳同源代理。
 * 不加任何依赖，不修改三项目源码；augmentor 仅通过 VITE_BASE 环境变量对齐 /augmentor/。
 */
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '../../..');
const withH5 = process.argv.includes('--with-h5');
const previewOnly = process.argv.includes('--preview');

const PC_JOBS = [
  { id: 'oa4rust', label: 'OA 工作台 (5173)', cwd: 'oa4rust', command: 'pnpm run dev', env: {} },
  { id: 'laiyipao-admin', label: 'laiyipao-admin (5175)', cwd: 'laiyipao/admin', command: 'pnpm run dev', env: {} },
  { id: 'augmentor', label: 'AI 编辑台 (3000)', cwd: 'augmentor/web', command: 'pnpm exec vite --host 127.0.0.1', env: { VITE_BASE: '/augmentor/' } },
];

const H5_JOBS = [
  { id: 'oa4rust-h5', label: 'OA H5 (5174)', cwd: 'oa4rust/mobile', command: 'pnpm run dev:h5', env: {} },
];
// 说明：@dcloudio/vite-plugin-uni 的 dev 默认固定绑定 5174，且 uni CLI 忽略 --port；
// 两个 uni H5 同时 dev 会抢占同一端口。游戏 H5 由主壳按 /laiyipao-h5/ 代理到
// 已构建的 dist/build/h5 产物，保证五端统一入口视图正确且互不干扰。

const children = [];
let shuttingDown = false;

function launch(label, command, extraEnv = {}, cwd = REPO) {
  console.log(`[start-all] 启动 ${label}: ${command}`);
  const child = spawn(command, {
    cwd,
    env: { ...process.env, ...extraEnv },
    shell: true,
    stdio: 'inherit',
  });
  children.push(child);
  child.on('error', (err) => {
    console.error(`[start-all] ${label} 启动失败: ${err.message}`);
  });
  child.on('exit', (code) => {
    if (!shuttingDown) console.warn(`[start-all] ${label} 退出 (code=${code})`);
  });
  return child;
}

function shutdown(signal) {
  if (shuttingDown) return;
  shuttingDown = true;
  console.log(`\n[start-all] 收到 ${signal}，停止全部子进程…`);
  for (const child of children) {
    try { child.kill(); } catch (_) { /* 已退出 */ }
  }
  process.exit(0);
}

process.on('SIGINT', () => shutdown('SIGINT'));
process.on('SIGTERM', () => shutdown('SIGTERM'));

if (!previewOnly) {
  for (const job of PC_JOBS) launch(job.label, job.command, job.env, path.join(REPO, job.cwd));
  if (withH5) for (const job of H5_JOBS) launch(job.label, job.command, job.env, path.join(REPO, job.cwd));
}

const shellCmd = `node ${path.join(HERE, '..', 'server.mjs')}${previewOnly ? ' --preview' : ''}`;
const shell = launch(previewOnly ? '统一主壳 preview' : '统一主壳 dev', shellCmd);
shell.on('exit', (code) => {
  if (!shuttingDown) shutdown(`主壳退出 code=${code}`);
});
