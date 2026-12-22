// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 测试环境全局垫片。
 * jsdom 没有 ResizeObserver，Element Plus 的表格/抽屉等组件会用到它。
 */
class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}
;(globalThis as unknown as Record<string, unknown>).ResizeObserver = ResizeObserverStub

// jsdom 31.3.0 把 Blob 的内部实现改为 WeakMap 存放，而 vitest 5.1.2 的 jsdom 兼容层仍按旧结构读取；
// 一旦 URL.createObjectURL 收到 jsdom Blob，就会抛「Vitest cannot read the bytes of a jsdom Blob」。
// 测试只验证下载链路与提示文案，不消费 object URL 的字节，故提供轻量桩；
// 单个用例仍可用 Object.defineProperty(URL, 'createObjectURL', { value: vi.fn() }) 覆盖。
let objectUrlSeed = 0
if (typeof URL !== 'undefined') {
  URL.createObjectURL = () => `blob:admin-test/${++objectUrlSeed}`
  URL.revokeObjectURL = () => {}
}
// jsdom 的 Blob 没有标准 text()，且 FileReader/Response 是宏任务，flushPromises 等不到。
// 用带同步 text() 的子类替换全局 Blob，text() 返回微任务 Promise，测试可稳定断言。
if (typeof Blob !== 'undefined') {
  class BlobWithText extends Blob {
    private readonly parts: BlobPart[]
    constructor(parts: BlobPart[] = [], opts?: BlobPropertyBag) {
      super(parts, opts)
      this.parts = parts
    }
    text(): Promise<string> {
      return Promise.resolve(this.parts.map((p) => String(p)).join(''))
    }
  }
  ;(globalThis as unknown as Record<string, unknown>).Blob = BlobWithText
}
