// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/** t670：R515 收藏页行为断言（替代同族源码文本断言）。 */
import { beforeEach, describe, expect, it, vi } from "vitest"
import { createApp, nextTick, ref } from "vue"


const H = vi.hoisted(() => ({
  rows: [] as Record<string, unknown>[],
  calls: [] as Array<{ verb: string; path: string }>,
  deleteError: null as null | Error,
}))
vi.mock("@oa4rust/sdk", () => {
  class PermissionError extends Error {}
  return {
    PermissionError,
    api: {
      get: (p: string) => {
        H.calls.push({ verb: "get", path: p })
        return Promise.resolve(p === "/program/collect/list" ? { data: H.rows, type: "success" } : { data: {}, type: "success" })
      },
      post: (p: string, _b?: unknown) => {
        H.calls.push({ verb: "post", path: p })
        return Promise.resolve({ data: { created: true }, type: "success" })
      },
      put: () => Promise.resolve({ data: {}, type: "success" }),
      delete: (p: string) => {
        H.calls.push({ verb: "delete", path: p })
        return H.deleteError ? Promise.reject(H.deleteError) : Promise.resolve({ data: {}, type: "success" })
      },
    },
    useSession: () => ({ state: { user: { name: "员工", roles: [] } } }),
    ApiError: class ApiError extends Error {},
    isRequestCancelled: () => false,
  }
})

vi.mock("@tanstack/vue-query", () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => { data.value = v })
      .catch((e: unknown) => { error.value = e; isError.value = true })
    return { data, error, isLoading, isError, refetch: () => Promise.resolve() }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

async function mountView() {
  const { default: View } = await import("./CollectView.vue")
  const host = document.createElement("div")
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

async function settle(n = 40): Promise<void> {
  for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() }
}

function buttonByText(root: ParentNode, label: string): HTMLButtonElement | null {
  return (Array.from(root.querySelectorAll("button")).find((b) => (b.textContent ?? "").trim() === label) as HTMLButtonElement | undefined) ?? null
}

function rowOf(n: number, overrides: Record<string, unknown> = {}) {
  return { id: "c-" + n, title: "收藏 " + n, url: "https://example.test/" + n, createTime: "2026-12-01 09:00:00", ...overrides }
}

beforeEach(() => {
  H.calls.length = 0
  H.rows = []
  H.deleteError = null
})

describe("R515 收藏页行为断言", () => {
  it("列表渲染真实行，分页 total 取 rows.length（不是当前页长度）", async () => {
    H.rows = Array.from({ length: 25 }, (_, i) => rowOf(i + 1))
    const { host, app } = await mountView()
    expect(H.calls.some((c) => c.verb === "get" && c.path === "/program/collect/list")).toBe(true)
    expect(host.textContent ?? "").toContain("收藏 1")
    expect(host.textContent ?? "").toContain("共 25 条")
    expect(host.textContent ?? "").not.toContain("收藏 21")
    app.unmount()
    host.remove()
  })

  it("空数据渲染空态", async () => {
    const { host, app } = await mountView()
    expect(host.textContent ?? "").toContain("还没有收藏任何内容")
    app.unmount()
    host.remove()
  })

  it("删除二次确认：文案如实，确认后 DELETE /program/collect/delete/{id}", async () => {
    H.rows = [rowOf(1, { id: "c-1" })]
    const { host, app } = await mountView()
    buttonByText(host, "删除")!.click()
    await settle()
    const dialog = host.querySelector("[role=dialog]")
    expect(dialog, "应弹出确认框").not.toBeNull()
    expect(dialog!.textContent ?? "").toContain("删除后不可恢复")
    buttonByText(dialog!, "确认删除")!.click()
    await settle()
    expect(H.calls.some((c) => c.verb === "delete" && c.path === "/program/collect/delete/c-1")).toBe(true)
    app.unmount()
    host.remove()
  })

  it("403 权限错误显示专属文案（collectError.ts 单一来源）", async () => {
    const sdk = await import("@oa4rust/sdk")
    H.rows = [rowOf(1, { id: "c-1" })]
    H.deleteError = new (sdk as any).PermissionError("nope")
    const { host, app } = await mountView()
    buttonByText(host, "删除")!.click()
    await settle()
    buttonByText(host.querySelector("[role=dialog]")!, "确认删除")!.click()
    await settle()
    expect(host.textContent ?? "").toContain("没有权限操作这条收藏")
    app.unmount()
    host.remove()
  })
})
