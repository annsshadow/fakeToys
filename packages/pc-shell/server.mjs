// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 统一主壳零依赖静态服务 + 同源开发/预览代理。
 * 仅监听 127.0.0.1；所有子应用路径与 API 均在同一 origin 下转发，iframe 主题同步无需跨域授权。
 */
import http from 'node:http';
import net from 'node:net';
import fs from 'node:fs/promises';
import fsSync from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { APP_ROUTES, PROTOCOL, VERSION } from './core.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '../..');
const SHARED = path.resolve(REPO, 'packages/shared-pc-theme');
const MODE = process.argv.includes('--preview') ? 'preview' : 'dev';
const HOST = '127.0.0.1';
const PORT = Number(process.env.PCT_SHELL_PORT || (MODE === 'preview' ? 4173 : 5170));
const THEME_INIT = '/shared-pc-theme/theme-init.js';

const SHELL_CSP = [
  "default-src 'self'",
  "script-src 'self'",
  "style-src 'self' 'unsafe-inline'",
  "img-src 'self' data: blob:",
  "font-src 'self' data:",
  "connect-src 'self' ws: wss:",
  "frame-src 'self'",
  "frame-ancestors 'self'",
  "base-uri 'self'",
  "object-src 'none'",
].join('; ');

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.gif': 'image/gif',
  '.ico': 'image/x-icon',
  '.json': 'application/json; charset=utf-8',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
  '.ttf': 'font/ttf',
  '.wasm': 'application/wasm',
  '.txt': 'text/plain; charset=utf-8',
  '.map': 'application/json; charset=utf-8',
};

const BACKENDS = [
  {
    id: 'oa4rust',
    prefix: '/oa4rust/',
    apiPrefixes: ['/oa4rust-api', '/oa4rust-ws'],
    target: process.env.OA4RUST_DEV_URL || 'http://127.0.0.1:5173',
    dist: path.resolve(REPO, 'oa4rust/frontend/dist/web'),
  },
  {
    id: 'laiyipao-admin',
    prefix: '/laiyipao-admin/',
    apiPrefixes: ['/api/laiyipao'],
    target: process.env.LAIYIPAO_ADMIN_DEV_URL || 'http://127.0.0.1:5175',
    dist: path.resolve(REPO, 'laiyipao/admin/dist'),
  },
  {
    id: 'augmentor',
    prefix: '/augmentor/',
    apiPrefixes: [],
    target: process.env.AUGMENTOR_DEV_URL || 'http://127.0.0.1:3000',
    dist: path.resolve(REPO, 'augmentor/web/dist'),
  },
  {
    id: 'oa4rust-h5',
    prefix: '/oa4rust-h5/',
    apiPrefixes: [],
    target: process.env.OA4RUST_H5_DEV_URL || 'http://127.0.0.1:5174',
    dist: path.resolve(REPO, 'oa4rust/mobile/dist/build/h5'),
    distRootFallback: true,
  },
  {
    id: 'laiyipao-h5',
    prefix: '/laiyipao-h5/',
    apiPrefixes: [],
    target: process.env.LAIYIPAO_H5_DEV_URL || 'http://127.0.0.1:5176',
    dist: path.resolve(REPO, 'laiyipao/miniapp/dist/build/h5'),
    rewritePath: (p) => p.replace(/^\/laiyipao-h5/, '') || '/',
    distRootFallback: true,
  },
];

const HOP_HEADERS = new Set([
  'connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization',
  'te', 'trailer', 'transfer-encoding', 'upgrade', 'content-length', 'host',
]);

function send(res, status, body, headers = {}) {
  const out = {
    'X-Content-Type-Options': 'nosniff',
    'Referrer-Policy': 'same-origin',
    ...headers,
  };
  if (!Object.keys(out).some((key) => key.toLowerCase() === 'content-type')) {
    out['Content-Type'] = 'text/plain; charset=utf-8';
  }
  res.writeHead(status, out);
  res.end(body);
}

function safeResolve(rootDir, relPath) {
  const clean = decodeURIComponent(String(relPath || '/')).split('?')[0];
  const resolved = path.resolve(rootDir, '.' + (clean.startsWith('/') ? clean : '/' + clean));
  if (resolved !== rootDir && !resolved.startsWith(rootDir + path.sep)) return null;
  return resolved;
}

function injectThemeInit(html) {
  if (typeof html !== 'string' || html.indexOf('theme-init.js') >= 0) return html;
  const tag = `<script src="${THEME_INIT}"></script>`;
  if (html.indexOf('</head>') >= 0) return html.replace('</head>', `  ${tag}\n</head>`);
  return tag + '\n' + html;
}

async function serveFile(res, rootDir, relPath, extraHeaders = {}) {
  let filePath = safeResolve(rootDir, relPath);
  if (!filePath) return send(res, 403, 'Forbidden', extraHeaders);
  let stat;
  try {
    stat = await fs.stat(filePath);
  } catch (_) {
    stat = null;
  }
  if (stat && stat.isDirectory()) filePath = path.join(filePath, 'index.html');
  if (!stat || stat.isDirectory()) filePath = path.join(rootDir, 'index.html');
  let content;
  try {
    content = await fs.readFile(filePath);
  } catch (_) {
    return send(res, 404, `Not found: ${relPath}`, extraHeaders);
  }
  const ext = path.extname(filePath).toLowerCase();
  const headers = {
    'Content-Type': MIME[ext] || 'application/octet-stream',
    'Cache-Control': 'no-store',
    ...extraHeaders,
  };
  if (ext === '.html') {
    content = injectThemeInit(content.toString('utf8'));
  }
  res.writeHead(200, headers);
  res.end(content);
}

function proxyHeaders(headers, targetUrl) {
  const out = {};
  for (const [key, value] of Object.entries(headers)) {
    const lower = key.toLowerCase();
    if (HOP_HEADERS.has(lower) || lower.startsWith('sec-websocket-')) continue;
    out[key] = value;
  }
  out.host = targetUrl.host;
  return out;
}

async function proxyToTarget(req, res, targetUrl, backend) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 10000);
  try {
    const upstream = await fetch(targetUrl, {
      method: req.method,
      headers: proxyHeaders(req.headers, new URL(backend.target)),
      body: req.method === 'GET' || req.method === 'HEAD' ? undefined : req,
      duplex: 'half',
      redirect: 'manual',
      signal: controller.signal,
    });
    clearTimeout(timer);
    const headers = {};
    upstream.headers.forEach((value, key) => {
      const lower = key.toLowerCase();
      if (HOP_HEADERS.has(lower) || lower === 'content-encoding'
        || lower === 'x-frame-options' || lower === 'content-security-policy') return;
      headers[key] = value;
    });
    headers['cache-control'] = 'no-store';
    headers['content-security-policy'] = "frame-ancestors 'self'";
    const contentType = upstream.headers.get('content-type') || '';
    let body = Buffer.from(await upstream.arrayBuffer());
    if (contentType.indexOf('text/html') >= 0) {
      body = Buffer.from(injectThemeInit(body.toString('utf8')));
      headers['content-length'] = String(body.length);
    }
    res.writeHead(upstream.status, headers);
    res.end(req.method === 'HEAD' ? undefined : body);
    return true;
  } catch (err) {
    clearTimeout(timer);
    return false;
  }
}

function findBackend(pathname, backends = BACKENDS) {
  return backends.find((b) => pathname === b.prefix.slice(0, -1) || pathname.startsWith(b.prefix)
    || b.apiPrefixes.some((p) => pathname === p || pathname.startsWith(p + '/'))) || null;
}

async function handleChild(req, res, url, backend) {
  const headers = {
    'content-security-policy': "frame-ancestors 'self'",
    'x-content-type-options': 'nosniff',
    'cache-control': 'no-store',
  };
  const inPrefix = url.pathname === backend.prefix.slice(0, -1) || url.pathname.startsWith(backend.prefix);
  if (MODE === 'dev') {
    const target = new URL(backend.target);
    const upstreamPath = backend.rewritePath ? backend.rewritePath(url.pathname) : url.pathname;
    const upstreamUrl = new URL(upstreamPath + url.search, target);
    if (await proxyToTarget(req, res, upstreamUrl, backend)) return;
  }
  if (inPrefix && fsSync.existsSync(path.join(backend.dist, 'index.html'))) {
    const rel = url.pathname.slice(backend.prefix.length) || '/';
    const direct = safeResolve(backend.dist, rel);
    if (backend.distRootFallback && direct && !fsSync.existsSync(direct)
      && !fsSync.existsSync(path.join(direct, 'index.html'))) {
      await serveFile(res, backend.dist, backend.prefix + rel, headers);
      return;
    }
    await serveFile(res, backend.dist, rel, headers);
    return;
  }
  const detail = MODE === 'dev'
    ? `开发后端 ${backend.target} 未启动，且未找到 ${path.relative(REPO, backend.dist)} 构建产物。`
    : `未找到 ${path.relative(REPO, backend.dist)} 构建产物，请先构建子应用。`;
  const html = `<!doctype html><html lang="zh-CN"><meta charset="utf-8"><title>子应用暂不可用</title>`
    + `<body style="font:14px/1.6 system-ui;background:#090D16;color:#E8ECF5;padding:48px">`
    + `<h2>${backend.id} 暂不可用</h2><p>${detail}</p>`
    + `<p><a href="/" style="color:#7DD3FC">返回统一主壳工作台</a></p></body></html>`;
  send(res, 502, html, { ...headers, 'content-type': 'text/html; charset=utf-8' });
}

async function handleRequest(req, res, options = {}) {
  const backends = options.backends || BACKENDS;
  const url = new URL(req.url, `http://${HOST}:${PORT}`);
  const pathname = url.pathname;
  if (pathname === '/health') {
    const services = BACKENDS.map((b) => ({
      id: b.id,
      prefix: b.prefix,
      distReady: fsSync.existsSync(path.join(b.dist, 'index.html')),
      target: MODE === 'dev' ? b.target : null,
    }));
    send(res, 200, JSON.stringify({
      ok: true, protocol: PROTOCOL, version: VERSION, mode: MODE, services,
    }, null, 2), { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' });
    return;
  }
  const backend = findBackend(pathname, backends);
  if (backend) {
    await handleChild(req, res, url, backend);
    return;
  }
  // uni-app (oa4rust/mobile) dev 模式在 base=/oa4rust-h5/ 下仍注入根路径
  // /@vite/client 与 /src/main.ts；统一同源入口需把这些根路径代理到 H5 开发服务，
  // 否则 H5 视图在 dev 模式下会因主壳 404 而白屏。
  if (MODE === 'dev' && (
    pathname === '/@vite/client' || pathname === '/@vite/env'
    || pathname.startsWith('/src/') || pathname.startsWith('/node_modules/')
    || pathname.startsWith('/@fs/') || pathname.startsWith('/@id/')
  )) {
    const h5 = BACKENDS.find((b) => b.id === 'oa4rust-h5');
    if (h5 && await proxyToTarget(req, res, new URL(url.pathname + url.search, h5.target), h5)) return;
  }
  if (pathname.startsWith(THEME_INIT) || pathname.startsWith('/shared-pc-theme/')) {
    const rel = pathname.slice('/shared-pc-theme/'.length);
    await serveFile(res, SHARED, rel, {
      'content-security-policy': SHELL_CSP,
      'cache-control': 'no-store',
    });
    return;
  }
  const shellHeaders = { 'content-security-policy': SHELL_CSP, 'cache-control': 'no-store' };
  const allowedShell = ['/', '/index.html', '/shell.js', '/shell.css', '/core.mjs', '/favicon.svg'];
  const shellRoutes = APP_ROUTES.map((a) => a.route);
  if (allowedShell.indexOf(pathname) < 0 && shellRoutes.indexOf(pathname) < 0) {
    send(res, 404, 'Not found', shellHeaders);
    return;
  }
  await serveFile(res, HERE, pathname === '/' ? '/index.html' : pathname, shellHeaders);
}

function handleUpgrade(req, socket) {
  const url = new URL(req.url, `http://${HOST}:${PORT}`);
  const backend = findBackend(url.pathname);
  if (MODE !== 'dev' || !backend) {
    socket.destroy();
    return;
  }
  const target = new URL(backend.target);
  const port = Number(target.port || (target.protocol === 'https:' ? 443 : 80));
  const upstream = net.connect(port, target.hostname, () => {
    const first = `${req.method} ${url.pathname}${url.search} HTTP/${req.httpVersion}\r\n`;
    const headers = Object.entries(req.headers)
      .filter(([key]) => !HOP_HEADERS.has(key.toLowerCase()))
      .map(([key, value]) => `${key}: ${value}`)
      .join('\r\n');
    // HOP_HEADERS 过滤了 connection/upgrade，转发 WebSocket 升级时必须显式补回，
    // 否则上游 Vite 会按普通 GET 返回 200 HTML（控制台报 Unexpected response code 200）。
    upstream.write(`${first}Connection: Upgrade\r\nUpgrade: websocket\r\n${headers}\r\nHost: ${target.host}\r\n\r\n`);
    upstream.pipe(socket);
    socket.pipe(upstream);
  });
  upstream.on('error', () => socket.destroy());
  socket.on('error', () => upstream.destroy());
}

const server = http.createServer((req, res) => {
  handleRequest(req, res).catch((err) => {
    if (!res.headersSent) send(res, 500, `Shell error: ${err && err.message ? err.message : 'unknown'}`);
    else res.end();
  });
});
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  server.on('upgrade', handleUpgrade);
  server.listen(PORT, HOST, () => {
    const routes = APP_ROUTES.map((a) => `${a.route}->${a.base}`).join(' ');
    console.log(`[pct-shell] ${MODE} http://${HOST}:${PORT} | ${routes}`);
  });
}

export { BACKENDS, SHELL_CSP, injectThemeInit, safeResolve, findBackend, server, handleRequest, handleUpgrade };
