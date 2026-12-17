// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：同一个装备部位（服务端 `SeedEquipment.Slot`）在不同页面叫不同名字。
 *
 * 普查结果（同一 key，四处中文名）：
 *  - `armor`：背包 bag.vue「护甲」/ 运营后台「护甲」/ 装备图鉴 equipment.vue「胸甲」
 *  - `charm`：背包「挂件」/ 运营后台「挂件」/ 服务端 content.go 注释「挂件」/ 图鉴「护符」
 *
 * 同一件装备的「部位」在两页显示两个名字，玩家会以为是两个不同的部位；
 * 而 `armor` 叫「护甲」时又与同页的属性名「护甲 +35‰」撞名，所以这里
 * 统一到多数口径「护甲 / 挂件」，并收敛到 labels.ts 单一来源。
 */
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import Equipment from './equipment/equipment.vue'
import { installUniMock } from '../test/uni-mock'
import { mountPage } from '../test/page'
import { makeConfig } from '../test/fixtures'

beforeEach(() => {
  installUniMock()
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

function equip(id: number, slot: string, name: string) {
  return {
    id, code: 'e_' + id, name, slot, tier: 1, element: 'kinetic',
    descr: '测试装备', base_armor: 0, base_bonus_pct: 0, unlock_level: 1,
  }
}

function mountEquipment() {
  const cfg = makeConfig({
    equipment: [equip(1, 'armor', '测试甲'), equip(2, 'charm', '测试挂饰')],
  } as never)
  return mountPage(Equipment, (store) => {
    store.config = cfg
  }).wrapper
}

const src = (rel: string) => readFileSync(resolve(process.cwd(), 'src', rel), 'utf8')

describe('装备部位名跨页一致（单一来源）', () => {
  it('armor 部位显示「护甲」，不得叫「胸甲」', () => {
    const text = mountEquipment().text()
    expect(text, 'armor 部位名').toContain('护甲')
    expect(text, '同一部位不得叫「胸甲」').not.toContain('胸甲')
  })

  it('charm 部位显示「挂件」，不得叫「护符」', () => {
    const text = mountEquipment().text()
    expect(text, 'charm 部位名').toContain('挂件')
    expect(text, '同一部位不得叫「护符」').not.toContain('护符')
  })

  it('部位名只有 labels.ts 一份定义，页面不得各写一份映射', () => {
    expect(src('utils/labels.ts'), 'labels.ts 应导出 slotName').toContain('export function slotName')
    expect(src('pages/bag/bag.vue'), '背包不得再自带部位映射').not.toMatch(/charm:\s*'挂件'/)
    expect(src('pages/equipment/equipment.vue'), '图鉴不得再自带部位映射').not.toMatch(/charm:\s*'护符'/)
  })
})
