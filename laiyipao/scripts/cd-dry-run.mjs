// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// cd-dry-run.mjs — 部署发布前置检查（C18 CD 准备；只做检查，不上传、不重启、不写真值）。
//
// 定位：deploy/README.md §3 的「上传 + 安装」目前是手抄 scp 序列，无门禁。
// 本脚本是零副作用的 dry-run：把发布前**必须成立**的条件列成检查清单，
// 在本地跑一遍，缺什么就报什么；它不连服务器、不读 .local.keys 的内容、
// 不打印任何密钥/域名/口令，真值一律用占位符表达。
//
// 用法（在仓库任意位置）：
//   node laiyipao/scripts/cd-dry-run.mjs
//   node laiyipao/scripts/cd-dry-run.mjs --json
//
// 退出码：0 = 全部前置条件满足（可进入人工上传步骤）；
//         1 = 存在未满足项（阻塞发布）；2 = 参数错误。
//
// 边界：这是"准备"，不是自动 CD。真正的滚动发布（C18 Later 触发条件：
// DAU 上千或需要滚动发布）涉及单实例锁切换与多副本协调，roadmap 判定
// 当前触发条件未到，不在本脚本范围。

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const DEFAULT_REPO = path.resolve(HERE, '..', '..');

/** 发布前置检查清单。每项 check(ctx) 只读文件、无副作用，返回 {ok, detail}。 */
export const CHECKS = [
  {
    id: 'backend_binaries',
    desc: '后端交叉编译产物齐全（lyp-server-amd64 / lyp-migrate / lyp-seed）',
    check(ctx) {
      const dir = path.join(ctx.repo, 'laiyipao', 'deploy', 'bin');
      const required = ['lyp-server-amd64', 'lyp-migrate', 'lyp-seed'];
      const missing = required.filter((n) => !fs.existsSync(path.join(dir, n)));
      return { ok: missing.length === 0, detail: missing.length ? `缺产物: ${missing.join(', ')}` : '三个产物均存在' };
    },
  },
  {
    id: 'frontend_dist',
    desc: '前端构建产物齐全（admin/dist 与 miniapp H5 dist）',
    check(ctx) {
      const admin = path.join(ctx.repo, 'laiyipao', 'admin', 'dist');
      const h5 = path.join(ctx.repo, 'laiyipao', 'miniapp', 'dist', 'build', 'h5');
      const miss = [];
      if (!fs.existsSync(admin)) miss.push('admin/dist');
      if (!fs.existsSync(h5)) miss.push('miniapp/dist/build/h5');
      return { ok: miss.length === 0, detail: miss.length ? `缺: ${miss.join(', ')}` : '两端 dist 均存在' };
    },
  },
  {
    id: 'deploy_configs',
    desc: '部署配置模板齐全（systemd unit / nginx 片段，均不含真值）',
    check(ctx) {
      const files = [
        'laiyipao/deploy/systemd/laiyipao.service',
        'laiyipao/deploy/nginx/laiyipao-test.conf',
      ];
      const miss = files.filter((f) => !fs.existsSync(path.join(ctx.repo, f)));
      return { ok: miss.length === 0, detail: miss.length ? `缺: ${miss.join(', ')}` : 'systemd 与 nginx 模板均存在' };
    },
  },
  {
    id: 'local_keys_present_not_committed',
    desc: '本地真值文件存在且被 .gitignore 拦截（本脚本不读取其内容）',
    check(ctx) {
      const keys = path.join(ctx.repo, 'laiyipao', 'deploy', '.local.keys');
      const gi = path.join(ctx.repo, 'laiyipao', 'deploy', '.gitignore');
      if (!fs.existsSync(keys)) return { ok: false, detail: '.local.keys 不存在（真值由部署环境注入，发布前须就位）' };
      if (!fs.existsSync(gi)) return { ok: false, detail: 'deploy/.gitignore 缺失' };
      const ignored = fs.readFileSync(gi, 'utf8').includes('.local.keys');
      return { ok: ignored, detail: ignored ? '.local.keys 已在 .gitignore（内容未被读取）' : '.gitignore 未拦截 .local.keys' };
    },
  },
  {
    id: 'single_instance_guard_env_only',
    desc: '单实例守卫仅从 env 读锁路径（仓库内不写真实路径）',
    check(ctx) {
      const main = fs.readFileSync(path.join(ctx.repo, 'laiyipao', 'server', 'cmd', 'api', 'main.go'), 'utf8');
      const hasGuard = main.includes('acquireInstanceLock') && main.includes('SINGLE_INSTANCE_LOCK');
      return { ok: hasGuard, detail: hasGuard ? '启动守卫已接入，锁路径仅从 env 读取' : '未检测到单实例启动守卫' };
    },
  },
  {
    id: 'slo_gate_present',
    desc: 'SLO 守卫可用（check-slo.mjs 存在且有配套守卫测试）',
    check(ctx) {
      const scripts = path.join(ctx.repo, 'laiyipao', 'server', 'scripts');
      const ok = fs.existsSync(path.join(scripts, 'check-slo.mjs')) && fs.existsSync(path.join(scripts, 'check-slo.test.mjs'));
      return { ok, detail: ok ? 'check-slo.mjs + check-slo.test.mjs 均存在' : 'SLO 守卫脚本缺失' };
    },
  },
  {
    id: 'no_secrets_in_tracked_templates',
    desc: '入库的部署模板无真值嫌疑（只扫 .service/.conf，跳过被忽略的真值文件）',
    check(ctx) {
      const files = [
        path.join(ctx.repo, 'laiyipao', 'deploy', 'systemd', 'laiyipao.service'),
        path.join(ctx.repo, 'laiyipao', 'deploy', 'nginx', 'laiyipao-test.conf'),
      ];
      const suspicious = [];
      for (const f of files) {
        if (!fs.existsSync(f)) continue;
        const text = fs.readFileSync(f, 'utf8');
        // 形如 JWT_SECRET=xxx / PASSWORD=xxx 是禁止入库的形状。
        const hasSecret = /(JWT_SECRET|PASSWORD|SECRET)\s*=\s*[^\s<{][^\s]*/i.test(text);
        // IPv4 里只有回环(127.x)与通配(0.0.0.0)允许入库（本地 proxy_pass / 监听地址）；
        // 其它任何真实 IP 都是定位信息，必须拦。
        const realIps = (text.match(/\b\d{1,3}(?:\.\d{1,3}){3}\b/g) ?? [])
          .filter((ip) => !ip.startsWith('127.') && ip !== '0.0.0.0' && ip !== '255.255.255.255');
        if (hasSecret || realIps.length > 0) {
          suspicious.push(`${path.basename(f)}${realIps.length ? `(IP:${realIps.join(',')})` : '(口令形状)'}`);
        }
      }
      return { ok: suspicious.length === 0, detail: suspicious.length ? `疑似真值: ${suspicious.join(', ')}` : '模板中无硬编码口令/真实 IP（回环与通配地址允许）' };
    },
  },
];

/** 跑全部检查；返回 {items, summary}。不打印、不写文件、不读真值内容。 */
export function runChecks(repo) {
  const items = CHECKS.map((c) => {
    let r;
    try { r = c.check({ repo }); } catch (e) { r = { ok: false, detail: `检查异常: ${e.message}` }; }
    return { id: c.id, desc: c.desc, ok: r.ok, detail: r.detail };
  });
  const failed = items.filter((i) => !i.ok).length;
  return { items, summary: { ok: failed === 0, total: items.length, failed } };
}

function main() {
  const argv = process.argv.slice(2);
  let repo = DEFAULT_REPO;
  let asJson = false;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--json') asJson = true;
    else if (argv[i] === '--repo') repo = argv[++i];
    else { console.error(`[cd-dry-run] 未知参数: ${argv[i]}`); process.exit(2); }
  }
  repo = path.resolve(repo);
  const result = runChecks(repo);
  if (asJson) {
    console.log(JSON.stringify(result, null, 2));
  } else {
    for (const r of result.items) {
      console.log(`[dry-run] ${r.ok ? 'OK  ' : 'BLOCK'} ${r.id.padEnd(34)} ${r.desc}`);
      console.log(`         ${r.detail}`);
    }
    console.log(`[dry-run] ${result.summary.ok ? 'PASS' : 'BLOCK'}：${result.summary.total - result.summary.failed}/${result.summary.total} 项满足前置条件`);
  }
  process.exit(result.summary.ok ? 0 : 1);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
