// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  items: [] as any[],
  deleted: [] as string[],
  calls: [] as Array<{ verb: string; path: string; body?: any }>,
  toasts: [] as string[],
  confirms: [] as string[],
}));
const ok = (data: any) => ({ type: 'success', data });
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'GET', path });
      return Promise.resolve({ type: 'success', data: H.items, count: H.items.length });
    },
    post: (path: string, body?: any) => {
      H.calls.push({ verb: 'POST', path, body });
      return Promise.resolve(ok({ deleted: true }));
    },
    delete: (path: string) => {
      H.calls.push({ verb: 'DELETE', path });
      H.deleted.push(decodeURIComponent(path.split('/')[2] ?? ''));
      return Promise.resolve(ok({ deleted: true }));
    },
  },
  ApiError: class ApiError extends Error {},
  extractErrorMessage: () => '',
}));
vi.mock('vue-router', () => ({ useRoute: () => ({ query: {}, params: {} }), useRouter: () => ({ push: () => {} }) }));
vi.mock('../utils/toast', () => ({
  toast: { success: (m: string) => H.toasts.push(String(m)), error: (m: string) => H.toasts.push(String(m)) },
  confirmMsg: async (m: string) => { H.confirms.push(String(m)); return true; },
}));

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) { await nextTick(); await new Promise((r) => setTimeout(r, 0)); }
}
async function mountApp() {
  const { QueryClient, VueQueryPlugin } = await import('@tanstack/vue-query');
  const { default: View } = await import('./RecycleApp.vue');
  const host = document.createElement('div');
  document.body.appendChild(host);
  const app = createApp(View);
  app.use(VueQueryPlugin, { queryClient: new QueryClient({ defaultOptions: { queries: { retry: false } } }) });
  app.mount(host);
  await flush();
  return { host, unmount: () => { app.unmount(); host.remove(); } };
}
function setInput(el: Element | null, value: string): void {
  if (!el) throw new Error('输入控件缺失');
  (el as HTMLInputElement).value = value;
  el.dispatchEvent(new Event('input'));
}
async function click(el: Element | null): Promise<void> {
  if (!el) throw new Error('元素缺失');
  (el as HTMLElement).click();
  await flush();
}

beforeEach(() => {
  H.items = [
    { id: 'A', name: '文件A', deletedAt: '2026-12-01 10:00', referenceType: 'file' },
    { id: 'B', name: '文件B', deletedAt: '2026-12-02 10:00', referenceType: 'document' },
  ];
  H.deleted = [];
  H.calls = [];
  H.toasts = [];
  H.confirms = [];
  document.body.innerHTML = '';
});

describe('RecycleApp 回归：issue-629/630', () => {
  it('issue-629：筛选切换后表头全选按可见 ID，批量提交不含隐藏旧项', async () => {
    const { host, unmount } = await mountApp();
    setInput(host.querySelector('[data-testid="recycle-keyword-filter"]'), '文件A');
    await flush();
    await click(host.querySelector('[data-testid="recycle-select-all"]'));
    expect((host.querySelector('[data-testid="recycle-select-all"]') as HTMLInputElement).checked).toBe(true);
    setInput(host.querySelector('[data-testid="recycle-keyword-filter"]'), '文件B');
    await flush();
    expect((host.querySelector('[data-testid="recycle-select-all"]') as HTMLInputElement).checked).toBe(false);
    const rowCheck = host.querySelector('.table-row .col-check input') as HTMLInputElement;
    expect(rowCheck.checked).toBe(false);
    await click(host.querySelector('[data-testid="recycle-select-all"]'));
    expect(H.confirms.join('|')).toBe('');
    await click(host.querySelector('[data-testid="recycle-batch-delete"]'));
    expect(H.confirms).toEqual(['确定永久删除选中的 1 个项目？此操作不可恢复。']);
    expect(H.deleted).toEqual(['B']);
    expect(H.deleted).not.toContain('A');
    unmount();
  });

  it('issue-630：待恢复筛选能显示可恢复的已删除项目，不再恒为空', async () => {
    const { host, unmount } = await mountApp();
    const sel = host.querySelector('[data-testid="recycle-type-filter"]') as HTMLSelectElement;
    sel.value = 'active';
    sel.dispatchEvent(new Event('change'));
    await flush();
    expect(host.querySelectorAll('.table-row')).toHaveLength(2);
    expect(host.textContent).toContain('文件A');
    expect(host.textContent).toContain('文件B');
    unmount();
  });
});
