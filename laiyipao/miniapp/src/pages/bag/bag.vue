<template>
  <view class="page-root">
    <view class="pad safe-bottom">
      <view v-if="!loading && !mainLoadError" class="bag-summary" role="button" tabindex="0" :aria-expanded="summaryOpen" @click="summaryOpen = !summaryOpen" @keydown.enter="summaryOpen = !summaryOpen" @keydown.space.prevent="summaryOpen = !summaryOpen">
        <text>已上阵 {{ selected.filter(Boolean).length }}/{{ store.activeSlots }} · 已穿戴 {{ equippedContribution.count }} 件</text>
        <text class="link">{{ summaryOpen ? '收起' : '构筑分析' }} {{ summaryOpen ? '▴' : '▾' }}</text>
      </view>
      <view v-show="summaryOpen && !mainLoadError">
      <!-- R12 跨系统成长优先级：与首页 aiInsight 同源口径，四页统一短板结论 -->
      <view v-if="r12Priority" class="r12-priority r12-priority-enter">
        <view class="r12-priority-head">
          <text class="r12-priority-badge">AI</text>
          <text class="r12-priority-title">当前最该强化 · 跨系统优先级</text>
        </view>
        <text class="r12-priority-text">{{ r12Priority.label }} {{ r12Priority.value }}（{{ r12Priority.pct }}%，权重 {{ r12Priority.weightPct }}%）：补满可涨约 {{ r12Priority.gain }} 分，优先补它</text>
        <text class="r12-priority-basis">{{ r12Priority.basis }}</text>
        <view class="r12-priority-cta" @click="r12Go()" role="button" tabindex="0" @keydown.enter="r12Go()">{{ r12Cta.label }} →</view>
      </view>

      <!-- R4：指标带 → 筛选 → 数据格 → 智能空态（复用 §1B 组件） -->
      <view v-if="!loading && r4AiBag" class="r3-kpi r4-kpi r4-enter polish-surface polish-lift polish-rise">
        <view class="r3-kpi-main">
          <text class="r3-kpi-num">{{ r4AiBag.elementCount }} 种元素</text>
          <text class="r3-kpi-label">出战槽 {{ r4AiBag.slotCount }}/{{ store.activeSlots }} · 构筑侦察</text>
          <text class="r3-kpi-sub">技能表 {{ allSkills.length }} 项 · 当前存档</text>
        </view>
        <view class="r3-kpi-cell"><text class="r3-kpi-num">{{ gemsLoadError ? '—' : ownedGems.length }}</text><text class="r3-kpi-label">已拥有宝石</text></view>
        <view class="r3-kpi-cell"><text class="r3-kpi-num">{{ heatBudget.pct }}%</text><text class="r3-kpi-label">出战热量</text></view>
      </view>
      <view v-if="!loading && r4AiBag" class="r3-ai r4-ai r4-enter polish-surface polish-rise" aria-label="AI 构筑诊断">
        <view class="r3-ai-head">
          <text class="r3-ai-badge">AI</text>
          <text class="r3-ai-title">AI 构筑诊断</text>
          <text class="r3-ai-engine">规则引擎 · 基于当前构筑</text>
        </view>
        <text class="r3-ai-conclusion">{{ r4AiBag.conclusion }}</text>
        <text class="r3-ai-basis">{{ r4AiBag.basis }}</text>
        <view class="r3-ai-cta" @click="r4GoBag()" role="button" tabindex="0" @keydown.enter="r4GoBag()">去技能槽 →</view>
      </view>
      </view>
      <!-- 加载中 / 空态（2026-10-21 P6-1）-->
      <view v-if="loading" class="card" role="status" aria-busy="true" aria-label="数据加载中">
        <text class="muted">加载中…</text>
      </view>
      <!-- M3（t231）：主数据拉取失败是失败态，不是「还没有可用技能」。 -->
      <LoadErrorCard
        v-else-if="mainLoadError"
        title="背包数据加载失败："
        :message="mainLoadError"
        @retry="loadMainData"
      />
      <view v-else-if="bagTab === 'skills' && allSkills.length === 0" class="r3-empty r4-empty" aria-live="polite" role="status">
        <text class="r3-empty-slot">AI</text>
        <text class="r3-empty-title">还没有可用技能</text>
        <text class="r3-empty-reason">技能表尚未下发，先去关卡页打一场，配置到位后再回来配装。</text>
        <view class="r3-empty-action" role="button" @click="r4GoBag()" tabindex="0" @keydown.enter="r4GoBag()">去关卡页 →</view>
      </view>

      <!--
        页签（2026-11-16）：9 个卡片此前全部纵排在一页（1091 行），滚动成本极高。
        拆成 4 个页签，用 `v-show` 而不是 `v-if` —— DOM 全部保留，
        数据加载、测试断言（wrapper.text()）与交互触发都不受影响。
        「合成配方」卡与「熔炼」卡渲染同一份 recipes，前者删除（信息重复）。
      -->
      <view class="chip-row bag-tabs r3-filter r4-filter">
        <text
          v-for="t in bagTabDefs"
          :key="t.key"
          class="chip r3-chip tap"
          :class="{ hit: bagTab === t.key, active: bagTab === t.key }"
          role="button" tabindex="0" :aria-pressed="bagTab === t.key"
          @click="bagTab = t.key" @keydown.enter="bagTab = t.key" @keydown.space.prevent="bagTab = t.key"
        >{{ t.label }}<text class="tab-count">{{ loading || (t.key === 'gear' && equipError) || (t.key === 'gems' && gemsLoadError) ? '—' : tabCount(t.key) }}</text></text>
      </view>
      <!-- 技能槽配置 -->
      <view v-show="bagTab === 'skills'" class="card">
        <text class="card-title">出战技能（{{ store.activeSlots }} 个主动槽）</text>
        <text class="muted" style="display: block; margin-bottom: 16rpx">
          技能携带的元素决定你能打出哪些反应链。凑齐 2 种以上元素才能触发大部分反应。
        </text>
        <view class="slots r3-data-grid r4-grid">
          <view
            v-for="i in store.activeSlots"
            :key="i"
            class="slot"
            :class="{ empty: !selected[i - 1] }"
          >
            <!-- 槽位图标：元素图形（与战斗画布/图鉴同语言），替代纯文字 tag -->
            <!-- 旧存档/已下架 id 查不到技能定义：v-if 必须先查表，不能对 undefined 用 ! 断言。 -->
            <view
              v-if="skillOf(i - 1)"
              class="slot-icon"
              :class="'badge-' + skillOf(i - 1)!.element"
            >
              <DefIcon :name="'elem:' + skillOf(i - 1)!.element" :size="34" />
            </view>
            <text v-if="skillOf(i - 1)" class="slot-name">{{ skillOf(i - 1)!.name }}</text>
            <text v-else-if="selected[i - 1]" class="dim slot-unknown">未知技能</text>
            <text v-else class="dim">空槽</text>
            <text
              v-if="selected[i - 1]"
              class="dim"
              role="button"
              tabindex="0"
              aria-label="移除该出战技能"
              @click="clearSlot(i - 1)"
              @keydown.enter="clearSlot(i - 1)"
              @keydown.space.prevent="clearSlot(i - 1)"
            >移除</text>
          </view>
        </view>
        <!-- G122 出战热量预算 -->
        <view class="heat-budget">
          <view class="hb-head">
            <text class="dim">出战热量 {{ heatBudget.used }} / {{ heatBudget.cap }}</text>
            <text v-if="heatBudget.pct >= 100" class="hb-warn">满轮会过热</text>
            <text class="dim hb-cool">战斗每秒自然散热 10 点</text>
          </view>
          <view class="hb-track"><view class="hb-fill" :style="{ width: heatBudget.pct + '%' }" /></view>
        </view>
      </view>

      <!-- 熔炼：两个已拥有的材料技能 → 高阶技能。
           材料会被消耗；等级门槛由服务端判定（产物 unlock_level 30..62）。
           未集齐材料的配方**不给按钮**（约束 19：不给假按钮）。
           2026-11-17（100 轮打磨 R8）：默认只显示**当前可熔炼**的配方，
           其余收进「查看全部」—— 此前 20+ 行配方一屏到底，可熔炼的
           两三行被淹在里面，是背包「点开太长」的最大单一来源。 -->
      <view v-if="recipes.length" v-show="bagTab === 'skills'" class="card">
        <view class="row" style="justify-content: space-between; margin-bottom: 12rpx">
          <text class="card-title" style="margin-bottom: 0">熔炼</text>
          <text class="chip" :class="{ hit: craftableRecipes.length > 0 }">
            可熔炼 {{ craftableRecipes.length }} / {{ recipes.length }}
          </text>
        </view>
        <text class="muted" style="display: block; margin-bottom: 16rpx">
          两个材料技能熔炼成高阶技能，材料会被消耗。
          产物需要等级达标（由服务端判定，不足时会提示所需等级）。
        </text>
        <view v-for="r in shownRecipes" :key="r.output" :id="`recipe-${r.output}`" class="skill-row recipe-row" :class="{ spotlight: focusTarget === `recipe-${r.output}` }">
          <view class="flex-1">
            <view class="row" style="gap: 8rpx">
              <text class="skill-name">{{ skillNameOf(r.a) }}</text>
              <text class="dim">+</text>
              <text class="skill-name">{{ skillNameOf(r.b) }}</text>
              <text class="dim">→</text>
              <text class="skill-name">{{ skillNameOf(r.output) }}</text>
              <text class="dim">{{ r.out_tier }} 阶</text>
            </view>
          </view>
          <view class="skill-act">
            <text v-if="missingFor(r).length" class="dim">
              缺 {{ missingFor(r).map(skillNameOf).join('、') }}
            </text>
            <text v-else-if="synthesizing === r.output" class="dim">熔炼中…</text>
            <text role="button" v-else class="link" @click="doSynthesize(r)" tabindex="0" @keydown.enter="doSynthesize(r)">熔炼</text>
          </view>
        </view>
        <text v-if="craftableRecipes.length === 0 && !showAllRecipes" class="muted">
          当前没有可熔炼的配方 —— 集齐下面的材料技能后这里会出现入口。
        </text>
        <text role="button" tabindex="0" @keydown.enter="showAllRecipes = !showAllRecipes"
          v-if="recipes.length > craftableRecipes.length"
          class="link"
          style="margin-top: 8rpx"
          @click="showAllRecipes = !showAllRecipes"
        >{{ showAllRecipes ? '收起，只看可熔炼' : `查看全部 ${recipes.length} 条配方` }}</text>
      </view>

      <!-- 技能列表 -->
      <view v-show="bagTab === 'skills'" class="card">
        <view class="row" style="justify-content: space-between">
          <text class="card-title" style="margin-bottom: 0">技能库</text>
          <text class="dim">{{ filteredSkills.length }} / {{ allSkills.length }}</text>
        </view>
        <text class="muted" style="display: block; margin-bottom: 12rpx">
          等级只提升伤害，不影响热量与冷却。
          <text v-if="skillRules">每级 +{{ skillRules.coef_permille }}‰ 伤害，满级 {{ skillRules.max_level }} 级。</text>
          基础技能按等级自动解锁；高阶技能靠熔炼（见上）。
          标「未解锁」的不能装备或升级。
        </text>
        <!--
          筛选行（2026-11-17 100 轮打磨 R7）：40+ 个技能一屏到底没法找，
          元素筛选 + 只看已拥有是最短路径。默认「全部」保持既有测试口径
          （.skill-row 全量渲染）。
        -->
        <view class="filter-row">
          <text
            v-for="f in SKILL_FILTERS"
            :key="f.key"
            class="chip tap"
            :class="{ hit: skillFilterEl === f.key }"
            @click="skillFilterEl = f.key"
            role="button"
            tabindex="0"
            @keydown.enter="skillFilterEl = f.key"
            :aria-pressed="skillFilterEl === f.key"
          >{{ f.label }}</text>
          <text
            class="chip tap"
            :class="{ hit: skillOwnedOnly }"
            @click="skillOwnedOnly = !skillOwnedOnly"
            role="button"
            tabindex="0"
            @keydown.enter="skillOwnedOnly = !skillOwnedOnly"
            :aria-pressed="skillOwnedOnly"
          >只看已拥有</text>
        </view>
        <view v-if="!filteredSkills.length && allSkills.length" class="dim" role="status">没有符合筛选条件的技能。<text class="link" role="button" tabindex="0" @click="clearSkillFilters" @keydown.enter="clearSkillFilters" @keydown.space.prevent="clearSkillFilters">清除筛选</text></view>
        <view v-for="s in filteredSkills" :key="s.id" :id="`skill-${s.id}`" class="skill-row" :class="{ spotlight: focusTarget === `skill-${s.id}` }">
          <view class="flex-1">
            <view class="row" style="gap: 12rpx">
              <view class="icon-badge" :class="'badge-' + s.element" style="width: 60rpx; height: 60rpx">
                <DefIcon :name="'elem:' + s.element" :size="36" />
              </view>
              <text class="skill-name">{{ s.name }}</text>
              <text class="dim">{{ familyName(s.family) }}</text>
              <text v-if="levelOf(s.id) > 1" class="dim">Lv.{{ levelOf(s.id) }}</text>
            </view>
            <text class="muted skill-descr" style="margin-top: 6rpx">{{ s.descr }}</text>
            <text v-if="s.kind === 'active'" class="dim" style="display: block; margin-top: 4rpx">
              伤害 {{ damageAt(s) }}<template v-if="!isMaxLevel(s.id)"> → {{ nextDamageAt(s) }}</template> · 热量 {{ s.heat_cost }} · 冷却 {{ (s.cooldown_ms / 1000).toFixed(1) }}s
              · {{ applyElementText(s.apply_element, s.apply_stacks) }}
              <text v-if="s.pierce"> · 穿透 {{ s.pierce }}</text>
              <text v-if="s.aoe_radius"> · 溅射 {{ s.aoe_radius }}</text>
            </text>
          </view>
          <view class="skill-act">
            <view style="display: flex; flex-direction: column; align-items: flex-end; gap: 8rpx">
              <!-- 未解锁：不给升级/装备入口。
                   服务端对未解锁技能一律拒（SaveLoadout → 400「技能 N 未解锁」，
                   routes_e2e_test 有断言；UpgradeSkill 同理回「未拥有」）。
                   此前这里对全表技能一律渲染「装备」，玩家点未解锁的那些
                   只会看到一句「保存失败，出战配置未变更」—— 看起来像故障。 -->
              <text v-if="!isOwned(s.id)" class="dim">未解锁 · {{ recipes.some(recipe => recipe.output === s.id) ? '熔炼获得' : `需 Lv.${s.unlock_level}` }}</text>
              <text v-else-if="s.kind !== 'active'" class="dim">被动 · 暂不可装备<br />已计入机制深度</text>
              <template v-else>
                <text v-if="isMaxLevel(s.id)" class="dim">已满级</text>
                <text
                  v-if="!canAfford(s.id)"
                  class="dim"
                >金币不足（{{ upgradeCost(s.id) }}）</text>
                <text role="button" tabindex="0" @keydown.enter="doUpgrade(s.id)"
                  v-else
                  class="link"
                  @click="doUpgrade(s.id)"
                >升级 {{ upgradeCost(s.id) }} 金币</text>
                <text v-if="isEquipped(s.id)" class="dim">已装备</text>
                <text role="button" v-else class="link" @click="toggleEquip(s.id)" tabindex="0" @keydown.enter="toggleEquip(s.id)" @keydown.space.prevent="toggleEquip(s.id)">装备</text>
              </template>
            </view>
          </view>
        </view>
      </view>

      <!-- 装备 -->
      <view v-show="bagTab === 'gear'" class="card">
        <text class="card-title">装备</text>
        <text class="muted" style="display: block; margin-bottom: 16rpx">
          装备提供护甲（减漏怪造成的伤害）与通用增益。
          元素标签不直接增加战斗伤害。换装前可对比同部位的护甲和攻击。
        </text>

        <!--
          2026-10-21（P4-1）：这一段此前是**纯目录** ——
          18 件装备摆在那儿，但玩家看不到「我有哪些」「我穿了哪些」，
          也没有任何装配入口。而装备的数值**是有效果的**
          （base_armor / base_bonus_pct 会被读进攻方），
          所以那是一个「有效果、够不着」的系统。

          现在：拥有的装备可以穿/脱（整组替换，服务端在一个事务里校验）。
        -->
        <!-- G65 换装建议：同部位有更强装备时主动提示，把目录变成决策 -->
        <view v-if="gearSuggestions.length" class="gear-suggest-card">
          <text class="card-title">换装建议</text>
          <view v-for="g in gearSuggestions" :key="g.slot" class="gear-suggest-row">
            <text class="dim">{{ g.slotLabel }}</text>
            <text class="dim">{{ g.current?.name ?? '空位' }} →</text>
            <text class="gear-better">{{ g.best.name }}</text>
            <text v-if="g.gainArmor" :class="g.gainArmor > 0 ? 'gear-gain' : 'gear-loss'">护甲 {{ g.gainArmor > 0 ? '+' : '' }}{{ g.gainArmor }}‰</text>
            <text v-if="g.gainBonus" :class="g.gainBonus > 0 ? 'gear-gain' : 'gear-loss'">攻击 {{ g.gainBonus > 0 ? '+' : '' }}{{ g.gainBonus }}‰</text>
            <text class="link" role="button" tabindex="0" :aria-label="'换上' + g.best.name" @click="equip(g.best.id)" @keydown.enter="equip(g.best.id)" @keydown.space.prevent="equip(g.best.id)">换上</text>
          </view>
        </view>

        <!-- G138 已装备属性贡献 -->
        <view v-if="equippedContribution.count > 0" class="equip-contrib">
          <text class="dim">当前穿戴 {{ equippedContribution.count }} 件 · 护甲 +{{ equippedContribution.armor }}‰ · 攻击 +{{ equippedContribution.bonus }}‰</text>
        </view>

        <view v-if="myEquipments.length === 0 && equipError" class="row" style="gap: 8rpx" role="alert">
          <text class="dim" style="color: var(--bad)">{{ equipError }}</text>
          <text role="button" class="link equip-load-error-retry" @click="retryEquipment" tabindex="0" @keydown.enter="retryEquipment">重试 →</text>
        </view>
        <view v-else-if="myEquipments.length === 0" class="dim">
          正在读取装备…
        </view>
        <view v-for="e in myEquipments" :key="e.id" :id="`gear-${e.id}`" class="equip-row" :class="{ spotlight: focusTarget === `gear-${e.id}` }">
          <!-- 部位图标座：装备的类别锚点（武器/头盔/胸甲…，与装备图鉴一致） -->
          <view class="icon-badge" style="width: 60rpx; height: 60rpx">
            <DefIcon :name="'slot:' + e.slot" :size="36" />
          </view>
          <view class="flex-1">
            <text class="skill-name">{{ e.name }}</text>
            <text class="dim" style="display: block">
              {{ e.descr }}
            </text>
            <text class="dim" style="display: block">
              护甲 +{{ e.base_armor }}‰ · 攻击 +{{ e.base_bonus_pct }}‰ · 部位 {{ slotName(e.slot) }}
            </text>
          </view>
          <view class="flex-1" style="text-align: right">
            <text v-if="equipping" class="dim">处理中…</text>
            <text v-if="!e.owned" class="dim">Lv{{ e.unlock_level }} 解锁</text>
            <text v-else-if="e.equipped" class="dim" style="color: #7ee787">已装备</text>
            <view
              v-if="e.owned && !e.equipped"
              class="btn btn-primary"
              :class="{ 'btn-disabled': equipping }"
              style="padding: 8rpx 20rpx; font-size: 24rpx"
              role="button"
              tabindex="0"
              :aria-disabled="equipping"
              :aria-label="'装备 ' + e.name"
              @click="equip(e.id)"
              @keydown.enter="equip(e.id)"
              @keydown.space.prevent="equip(e.id)"
            >
              装备
            </view>
            <view
              v-else-if="e.equipped"
              class="btn"
              :class="{ 'btn-disabled': equipping }"
              style="padding: 8rpx 20rpx; font-size: 24rpx"
              role="button"
              tabindex="0"
              :aria-disabled="equipping"
              :aria-label="'卸下 ' + e.name"
              @click="unequip(e.id)"
              @keydown.enter="unequip(e.id)"
              @keydown.space.prevent="unequip(e.id)"
            >
              卸下
            </view>
          </view>
        </view>
        <text v-if="equipError && myEquipments.length > 0" class="dim" style="display: block; margin-top: 12rpx; color: #ff7b72">
          {{ equipError }}
        </text>
      </view>

      <!-- 宝石 -->
      <view v-show="bagTab === 'gems'" class="card">
        <text class="card-title">宝石</text>
        <text class="link" role="button" tabindex="0" :aria-expanded="showGemGuide" @click="showGemGuide = !showGemGuide" @keydown.enter="showGemGuide = !showGemGuide" @keydown.space.prevent="showGemGuide = !showGemGuide">{{ showGemGuide ? '收起' : '查看' }}宝石种类与品质档位</text>
        <view class="gem-row" v-show="showGemGuide">
          <view v-for="g in gems" :key="g.id" class="gem-chip">
            <view class="row" style="gap: 8rpx">
              <view class="gem-chip-icon" :class="gemAttrBadge(g.attr)">
                <DefIcon name="gem" :size="26" />
              </view>
              <text class="gem-name">{{ g.name }}</text>
            </view>
            <text class="dim">{{ g.descr }}</text>
          </view>
        </view>
        <!-- 品质表（第 150 轮）：改读服务端下发的 gem_qualities。
             此前这里把「灰/蓝/紫/红/金」与倍率**硬编码**在文案里，
             而服务端 content.go 的 GemQualities 用的是 gray/blue/... + 真实倍率。
             两份各自自洽 —— 运营改品质表时这段文案不会跟着变，
             而它恰恰是玩家判断「这颗宝石值不值」的唯一依据。 -->
        <view v-if="gemQualities.length" v-show="showGemGuide" style="margin-top: 16rpx">
          <text class="dim" style="display: block; margin-bottom: 8rpx">品质档位</text>
          <view class="gem-row">
            <view v-for="q in gemQualities" :key="q.name" class="gem-chip">
              <text class="gem-name">{{ q.name }} · ×{{ (q.mult / 1000).toFixed(2) }}</text>
              <text class="dim">{{ q.affix_count }} 条词条</text>
            </view>
          </view>
        </view>
        <text class="muted" style="display: block; margin-top: 12rpx">
          佩戴后词条生效。每次洗练消耗 1 张洗练券，品质不变。剩余 {{ store.wallet.tokens?.gem_wash_token ?? 0 }} 张。
        </text>

        <!-- 我持有的宝石（第 150 轮）。此前这里只有一段「拿不到宝石」的说明 ——
             `user_gems` 只有服务端内部读取，玩家在界面上看不到自己有什么。 -->
        <view class="owned-gems" style="margin-top: 16rpx">
          <text class="dim" style="display: block; margin-bottom: 8rpx">
            我的宝石（已佩戴 {{ equippedGemCount }}/6）
            <text v-if="equippedGemCount >= 6" class="gem-slot-full-hint">已满，先卸下一颗再佩戴</text>
          </text>
          <!-- G100 已佩戴词条总加成：6 颗宝石一共加了多少 -->
          <view v-if="equippedAffixTotal.length" class="gem-affix-total">
            <text v-for="a in equippedAffixTotal" :key="a.key" class="gat-chip">{{ a.name }} +{{ a.value }}</text>
          </view>
          <!-- R51 空态给可点入口：此前只说「去商城买一颗」却不能点 -->
          <!-- 拉不到 ≠ 没有宝石：失败时如实说明并可重试，不渲染下面的购买引导。 -->
          <view v-if="gemsLoadError" class="row" style="gap: 8rpx" role="alert">
            <text class="dim" style="color: var(--bad)">宝石加载失败：{{ gemsLoadError }}</text>
            <text role="button" class="link gems-load-error-retry" @click="loadGems()" tabindex="0" @keydown.enter="loadGems()">重试 →</text>
          </view>
          <view v-if="ownedGems.length === 0 && !gemsLoadError" class="row" style="gap: 8rpx">
            <text class="dim">还没有宝石。</text>
            <text role="button" class="link" @click="goShop" tabindex="0" @keydown.enter="goShop">去商城买一颗 →</text>
          </view>
          <view
            v-for="g in ownedGems"
            :key="g.id"
            class="equip-row owned-gem"
          >
            <!-- 品质决定图标配色：蓝=稀有紫=史诗红=焰金=传说（见 labels.gemQualityBadge） -->
            <view class="icon-badge" :class="gemQualityBadge(g.quality)" style="width: 60rpx; height: 60rpx">
              <DefIcon name="gem" :size="36" />
            </view>
            <view class="flex-1">
              <text class="skill-name">
                {{ g.name }}
                <text class="dim">· {{ qualityName(g.quality) }}</text>
                <text v-if="g.equipped_slot" class="link"> · 已佩戴</text>
              </text>
              <text class="dim current-affixes" style="display: block">{{ affixText(g.affixes) }}</text>
              <text v-if="lastWash?.id === g.id" class="dim" role="status">洗练前：{{ lastWash.before }}</text>
            </view>
            <view class="skill-act">
              <!-- 第六批 R35：洗练时用 washingId 显示行内反馈（此前只看 gemBusyId，
                   洗练在途仍显示可点的「洗练」—— 点了没反应的那类缺陷） -->
              <text v-if="gemBusyId === g.id || washingId === g.id" class="dim">处理中…</text>
              <template v-else>
                <text role="button" tabindex="0" @keydown.enter="doEquipGem(g)"
                  v-if="!g.equipped_slot"
                  class="link gem-equip"
                  @click="doEquipGem(g)"
                >佩戴</text>
                <text role="button" tabindex="0" @keydown.enter="doUnequipGem(g)"
                  v-else
                  class="link gem-unequip"
                  @click="doUnequipGem(g)"
                >卸下</text>
                <text role="button" tabindex="0" @keydown.enter="doWash(g)"
                  class="link gem-wash"
                  style="margin-left: 16rpx"
                  @click="doWash(g)"
                >洗练</text>
              </template>
            </view>
          </view>
        </view>
      </view>

      <!-- 阵型预设（第 49 轮）：L-3 死表接活后的客户端入口。
           保存当前构筑为预设（技能/装备/宝石快照），一键应用——
           应用时依次走既有的服务端写端点（出战槽/装备整组替换/宝石先卸后戴）。 -->
      <view v-show="bagTab === 'skills'" class="card">
        <text class="card-title">阵型预设</text>
        <text class="muted" style="display: block; margin-bottom: 12rpx">
          保存当前出战技能、装备与佩戴宝石为一套配装，之后一键切换。
        </text>
        <view class="preset-save-row">
          <input
            v-model="presetName"
            v-aria-native="'预设名（最多 20 字）'"
            aria-label="预设名（最多 20 字）"
            class="preset-input"
            placeholder="预设名（最多 20 字）"
            placeholder-class="ph"
            @confirm="doSavePreset"
            maxlength="20"
            :focus="presetFocus"
          />
          <text v-if="presetSaving" class="dim" role="status" aria-live="polite">{{ SAVING_PRESET_TEXT }}</text>
          <text role="button" v-else class="link" @click="doSavePreset" tabindex="0" @keydown.enter="doSavePreset">保存当前构筑</text>
        </view>
        <!-- R52 空态可直接聚焦输入框，少一次手动寻找 -->
        <!-- 拉不到 ≠ 没有预设：失败时如实说明并可重试，不渲染下面的「保存一套」引导。 -->
        <view v-if="presetsLoadError" class="row" style="gap: 8rpx; margin-top: 8rpx" role="alert">
          <text class="dim" style="color: var(--bad)">预设加载失败：{{ presetsLoadError }}</text>
          <text role="button" class="link presets-load-error-retry" @click="loadPresets()" tabindex="0" @keydown.enter="loadPresets()">重试 →</text>
        </view>
        <view v-if="presets.length === 0 && !presetsLoadError" class="dim" style="margin-top: 8rpx">
          还没有预设，<text role="button" class="link" @click="focusPreset" tabindex="0" @keydown.enter="focusPreset">点这里填名字保存一套</text>。
          <text v-if="presetFocus" class="link">已定位到上方输入框</text>
        </view>
        <text v-if="presetSavedName" class="preset-saved-hint">✓ 已保存「{{ presetSavedName }}」</text>
        <view v-for="p in presets" :key="p.id" class="equip-row preset-item">
          <view class="flex-1">
            <text class="skill-name">
              {{ p.name }}
              <text v-if="p.is_current" class="dim"> · 当前</text>
            </text>
            <text class="dim" style="display: block">
              {{ p.slots.skills.length }} 技能 / {{ p.slots.equipment.length }} 装备 /
              {{ p.slots.gems.length }} 宝石
            </text>
            <text v-if="presetElements(p).length" class="preset-elements">
              元素：<text v-for="el in presetElements(p)" :key="el" class="pe-tag" :class="'badge-' + el">{{ elementName(el) }}</text>
            </text>
          </view>
          <view class="skill-act">
            <text v-if="presetBusyId === p.id" class="dim">处理中…</text>
            <template v-else>
              <text role="button" class="link preset-apply" @click="doApplyPreset(p)" tabindex="0" @keydown.enter="doApplyPreset(p)">应用</text>
              <text role="button" tabindex="0" @keydown.enter="doSetCurrent(p)"
                v-if="!p.is_current"
                class="link preset-current"
                style="margin-left: 12rpx"
                @click="doSetCurrent(p)"
              >设为当前</text>
              <text role="button" tabindex="0" @keydown.enter="doDeletePreset(p)"
                class="link preset-delete"
                style="margin-left: 12rpx"
                @click="doDeletePreset(p)"
              >删除</text>
            </template>
          </view>
        </view>
      </view>

      <!-- 「合成配方」卡已删（2026-11-16）：与「熔炼」卡渲染同一份 recipes，信息重复。
           配方说明保留在「熔炼」卡的引导文案里。 -->

      <!-- 皮肤（第 150 轮） -->
      <view v-if="skins.length" v-show="bagTab === 'more'" class="card">
        <view class="row" style="justify-content: space-between; align-items: baseline">
          <text class="card-title">皮肤</text>
          <text role="button" class="link" @click="goSkins" tabindex="0" @keydown.enter="goSkins">完整皮肤图鉴 →</text>
        </view>
        <text class="muted" style="display: block; margin-bottom: 12rpx">
          选择徽章后，首页和「我的」会显示新头像。仅在本机生效，不影响战斗。
        </text>
        <view v-for="s in skins" :key="s.id" class="equip-row">
          <!-- 皮肤图标座：稀有度配色（与皮肤图鉴一致） -->
          <view class="icon-badge" :class="skinBadgeClass(s.rarity)" style="width: 60rpx; height: 60rpx">
            <DefIcon name="skin" :size="36" />
          </view>
          <view class="flex-1">
            <text class="skill-name">{{ s.name }}{{ store.profileBadge?.code === s.code ? ' · 当前徽章' : '' }}</text>
            <text class="dim" style="display: block">{{ s.descr }}</text>
            <text class="link" role="button" tabindex="0" :aria-pressed="store.profileBadge?.code === s.code" @click="store.toggleProfileBadge(s.code)" @keydown.enter="store.toggleProfileBadge(s.code)" @keydown.space.prevent="store.toggleProfileBadge(s.code)">{{ store.profileBadge?.code === s.code ? '恢复默认头像' : '设为头像徽章' }}</text>
          </view>
          <text class="rarity-chip" :class="'rarity-' + (SKIN_RARITY[s.rarity] ? s.rarity : 'common')">
            {{ skinRarityLabel(s.rarity) }}
          </text>
        </view>
      </view>

      <!-- 道具（第 150 轮）：/wallet 的 tokens 首次有了消费方。 -->
      <view v-show="bagTab === 'more'" class="card">
        <text class="card-title">道具</text>
        <view v-for="t in tokenRows" :key="t.kind" class="equip-row">
          <view class="flex-1">
            <text class="skill-name">{{ t.label }}</text>
            <text class="dim" style="display: block">{{ t.status }}</text>
            <text
              v-if="t.action"
              role="button"
              tabindex="0"
              class="link token-use"
              @click="t.count ? goTokenUse(t.action) : goShop()"
              @keydown.enter="t.count ? goTokenUse(t.action) : goShop()"
              @keydown.space.prevent="t.count ? goTokenUse(t.action) : goShop()"
            >{{ t.count ? t.actionLabel : '去商城补充' }} →</text>
          </view>
          <text class="dim">×{{ t.count }}</text>
        </view>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
import { computeGrowthPriority, resolveR12Cta } from '@/pages/_shared/r12GrowthPriority'
import { qualityName, affixName, gemAttrBadge, gemQualityBadge, slotName, applyElementText } from '@/utils/labels'
import { ref, computed, nextTick, onMounted } from 'vue'
import { onLoad, onShow } from '@dcloudio/uni-app'
import { useGameStore } from '@/store/game'
import * as api from '@/api/client'
import { skillBaseDamageAtLevel } from '@/game/skill'
import { HEAT_MAX } from '@/game/heatmap'
import { ELEMENT_NAME, type Element } from '@/game/elements'
import type { OwnedGem } from '@/api/client'
import { captureGemGain, r10GemGainCacheKey, r10GemGainLastKey } from '@/pages/_shared/r10GemGain'
import type { SkillDef } from '@/game/types'
import DefIcon from '@/components/DefIcon.vue'
import LoadErrorCard from '@/components/LoadErrorCard.vue'

/** 加载中（2026-10-21 P6-1）。 */
const loading = ref(false)
/** M3（t231）：主加载失败要上屏并可重试，不能装成空态。 */
const mainLoadError = ref('')
const store = useGameStore()
const summaryOpen = ref(false)
// R12 跨系统成长优先级：口径与首页 aiInsight 一致，四页指向同一短板
const selfRoute = '/pages/bag/bag'
const r12Priority = computed(() => computeGrowthPriority(store.buildRating, store.config?.rating_weights))
const r12Cta = computed(() => resolveR12Cta(r12Priority.value, selfRoute))
function r12Go() {
  const p = r12Priority.value
  if (!p) return
  if (r12Cta.value.self) {
    bagTab.value = 'skills'
    summaryOpen.value = false
    clearSkillFilters()
    void nextTick(() => uni.pageScrollTo({ selector: '.bag-tabs', duration: 200 }))
    return
  }
  if (p.hint) uni.navigateTo({ url: p.hint })
}

/**
 * 背包页签（2026-11-16）。默认页签 = 原首屏内容（出战技能），
 * 避免改变玩家进入背包后的第一动作。
 */
type BagTab = 'skills' | 'gear' | 'gems' | 'more'
const bagTab = ref<BagTab>('skills')
const focusTarget = ref('')
let pendingItem = 0
onLoad((query) => {
  const tab = query?.tab
  if (tab === 'gems' || tab === 'gear' || tab === 'more' || tab === 'skills') bagTab.value = tab
  const item = Number(tab === 'gear' ? query?.gear : query?.skill)
  if (Number.isSafeInteger(item) && item > 0) pendingItem = item
})

async function focusBagItem() {
  const id = pendingItem
  if (!id || mainLoadError.value) return
  pendingItem = 0
  if (bagTab.value === 'gear' && myEquipments.value.some(item => item.id === id)) {
    focusTarget.value = `gear-${id}`
  } else if (bagTab.value === 'skills' && skillById.value.has(id)) {
    clearSkillFilters()
    const recipe = !isOwned(id) && recipes.value.some(item => item.output === id)
    if (recipe) showAllRecipes.value = true
    focusTarget.value = recipe ? `recipe-${id}` : `skill-${id}`
  } else {
    uni.showToast({ title: '未找到该条目，请刷新后重试', icon: 'none' })
    return
  }
  await nextTick()
  uni.pageScrollTo({ selector: `#${focusTarget.value}`, duration: 200 })
}
const bagTabDefs: Array<{ key: BagTab; label: string }> = [
  { key: 'skills', label: '技能' },
  { key: 'gear', label: '装备' },
  { key: 'gems', label: '宝石' },
  { key: 'more', label: '皮肤与道具' },
]

/** Z 批 R76：页签数量徽章，切之前就知道每类有多少。 */
function tabCount(key: BagTab): number {
  if (key === 'skills') return allSkills.value.filter((s) => isOwned(s.id)).length
  if (key === 'gear') return myEquipments.value.filter((e) => e.owned).length
  if (key === 'gems') return ownedGems.value.length
  return tokenRows.value.reduce((sum, token) => sum + token.count, 0)
}

const selected = ref<number[]>([0, 0, 0, 0])

/** G138 已装备属性贡献：当前穿戴装备提供的护甲/攻击总和 —— 看清加成从哪来。 */
const equippedContribution = computed(() => {
  const eq = myEquipments.value.filter((e) => e.equipped)
  return {
    count: eq.length,
    armor: eq.reduce((s, e) => s + (e.base_armor ?? 0), 0),
    bonus: eq.reduce((s, e) => s + (e.base_bonus_pct ?? 0), 0),
  }
})

/** G122 出战热量预算：4 个已选技能的热量总和 vs 上限，配装当屏就知道会不会过热。 */
const heatBudget = computed(() => {
  const skills = selected.value
    .map((id) => allSkills.value.find((s) => s.id === id))
    .filter((s): s is NonNullable<typeof s> => !!s)
  const used = skills.reduce((sum, s) => sum + (s.heat_cost ?? 0), 0)
  // 与 HeatSystem.cap 同一单位：heat_cap_permille 是千分比加成，
  // 不是绝对热量；无加成时上限就是 HEAT_MAX（100）。
  const bonus = BigInt((store.attacker as any).heatCapPermille ?? 0)
  const cap = Number(bonus <= 0n ? HEAT_MAX : (HEAT_MAX * (1000n + bonus)) / 1000n)
  return {
    used,
    cap,
    pct: cap > 0 ? Math.min(100, Math.round(used / cap * 100)) : 0,
    skills: skills.map((s) => ({ id: s.id, name: s.name, heat: s.heat_cost ?? 0, element: s.element })),
  }
})
/** 保存中：保存期间禁用操作，避免连点产生竞态 */
const saving = ref(false)

const allSkills = computed<SkillDef[]>(() => {
  const base = store.config?.skills ?? []
  const composite = store.config?.composite_skills ?? []
  return [...base, ...composite]
})

/**
 * id → 技能 的索引（2026-10-21 P6-6）。
 *
 * 此前 `skillOf` / `skillNameOf` 都是**线性扫描** `allSkills`，
 * 而它们在 `v-for` 里被逐行调用 —— 60 个技能 × 每次扫描 60 项
 * = 每帧 3600 次比较。
 *
 * 改成 Map 之后是 O(1)。
 */
const skillById = computed(() => {
  const m = new Map<number, SkillDef>()
  for (const s of allSkills.value) m.set(s.id, s)
  return m
})

/**
 * 技能库筛选视图（2026-11-17 100 轮打磨 R7）。
 * 元素筛选 + 只看已拥有；两个条件都关时返回原数组（引用不变，避免无谓重渲染）。
 */
const filteredSkills = computed<SkillDef[]>(() => {
  const el = skillFilterEl.value
  const ownedOnly = skillOwnedOnly.value
  if (!el && !ownedOnly) return allSkills.value
  return allSkills.value.filter((s) => {
    if (el && s.element !== el) return false
    if (ownedOnly && !isOwned(s.id)) return false
    return true
  })
})

/**
 * 玩家的装备（目录 + 拥有/装配状态）。
 *
 * 2026-10-21（P4-1）：这一段此前**不存在** ——
 * 背包页的装备区是纯目录，玩家看不到自己有什么、也装不了。
 */
const myEquipments = ref<api.MyEquipment[]>([])
const equipError = ref('')

/* -------------------------------------------------------------------------- */
/* G65 同部位换装建议（第七批）                                                 */
/* 按 slot 分组：当前已装备 vs 该部位已拥有的最强一件（护甲+攻击），
/* 有更优可换时给出明确提示 —— 把「装备列表」变成「换装决策」。数据全来自 myEquipments。 */
/* -------------------------------------------------------------------------- */
interface GearSuggestion {
  slot: string
  slotLabel: string
  current: api.MyEquipment | null
  best: api.MyEquipment
  gainArmor: number
  gainBonus: number
}
const gearSuggestions = computed<GearSuggestion[]>(() => {
  const groups = new Map<string, api.MyEquipment[]>()
  for (const e of myEquipments.value) {
    if (!e.owned) continue
    const arr = groups.get(e.slot) ?? []
    arr.push(e)
    groups.set(e.slot, arr)
  }
  const out: GearSuggestion[] = []
  for (const [slot, arr] of groups) {
    const current = arr.find((e) => e.equipped) ?? null
    const best = [...arr].sort((a, b) =>
      (b.base_armor + b.base_bonus_pct) - (a.base_armor + a.base_bonus_pct))[0]!
    // 只有当最强那件不是当前已装备、且确实更强时才建议
    if (best.id !== current?.id) {
      const gainArmor = best.base_armor - (current?.base_armor ?? 0)
      const gainBonus = best.base_bonus_pct - (current?.base_bonus_pct ?? 0)
      if (gainArmor + gainBonus > 0) {
        out.push({ slot, slotLabel: slotName(slot), current, best, gainArmor, gainBonus })
      }
    }
  }
  return out
})

/** 装配请求在途标志：防止连点发出多个 PUT。 */
const equipping = ref(false)

/** t673：与 loadGems 同理，避免返回时并发重拉的旧装备覆盖新值。 */
let equipmentSeq = 0

async function loadEquipment() {
  const seq = ++equipmentSeq
  try {
    const res = await api.fetchMyEquipment()
    if (seq !== equipmentSeq) return
    myEquipments.value = res.items ?? []
    equipError.value = ''
  } catch (e) {
    if (seq !== equipmentSeq) return
    equipError.value = `装备读取失败：${(e as Error).message}`
  }
}

/** 装备读取失败后的显式重试（成功后清除错误）。 */
function retryEquipment() {
  equipError.value = ''
  void loadEquipment()
}

/**
 * 穿上某件装备。
 *
 * 服务端接受的是**完整集合**（不是增量），所以这里要先把同部位的旧件摘掉
 * —— 否则服务端会以「同部位只能装一件」拒绝，而那个错误对玩家毫无意义。
 */
async function equip(id: number) {
  if (equipping.value || presetWriteBusy.value) return
  const target = myEquipments.value.find((e) => e.id === id)
  if (!target) return
  equipping.value = true
  presetWriteBusy.value = true
  equipError.value = ''
  try {
    const next = myEquipments.value
      .filter((e) => e.equipped && e.slot !== target.slot)
      .map((e) => e.id)
    next.push(id)
    const res = await api.saveEquippedEquipment(next)
    myEquipments.value = res.items ?? myEquipments.value
    // 第 102 轮：装备加成经服务端 attackerFromParts 计入 build.attacker，
    // 穿戴后必须同步 store 的战力/构筑与已装备 id（同页其它写均已刷新）。
    await Promise.all([store.refreshProfile(), store.loadEquipment()])
  } catch (e) {
    equipError.value = `装备失败：${(e as Error).message}`
  } finally {
    equipping.value = false
    presetWriteBusy.value = false
  }
}

/** 卸下某件装备。 */
async function unequip(id: number) {
  if (equipping.value || presetWriteBusy.value) return
  const target = myEquipments.value.find((e) => e.id === id)
  if (!target) return
  equipping.value = true
  presetWriteBusy.value = true
  equipError.value = ''
  try {
    // 服务端同部位只允许 1 件：整组替换里必须只保留同部位的另一件已穿戴装备。
    const keep = myEquipments.value.find((e) => e.equipped && e.slot === target.slot && e.id !== id)
    const next = myEquipments.value
      .filter((e) => e.equipped && e.id !== id)
      .map((e) => e.id)
    if (keep) next.push(keep.id)
    const res = await api.saveEquippedEquipment(next)
    myEquipments.value = res.items ?? myEquipments.value
    // 第 102 轮：卸下后同步 store 的战力/构筑与已装备 id（同 equip）。
    await Promise.all([store.refreshProfile(), store.loadEquipment()])
  } catch (e) {
    equipError.value = `卸下失败：${(e as Error).message}`
  } finally {
    equipping.value = false
    presetWriteBusy.value = false
  }
}
const gems = computed<any[]>(() => store.config?.gems ?? [])

/**
 * 宝石品质档位（服务端 /config 的 `gem_qualities`）。
 *
 * ⚠️ 此前这段是**硬编码文案**（"灰/蓝/紫/红/金"），而服务端 content.go 的
 * `GemQualities` 用的是 gray/blue/purple/red/gold + 真实倍率。
 * 两份各自自洽：运营改品质表，玩家看到的档位说明不会变 ——
 * 而这恰恰是玩家判断「这颗宝石值不值」的唯一依据。
 */
const gemQualities = computed<{ name: string; affix_count: number; mult: number }[]>(
  () => (store.config?.gem_qualities ?? []).map((q) => ({ ...q, name: qualityName(q.name) })),
)

/** 合成配方（`recipes`）：A + B → output(out_tier)。 */
const recipes = computed<{ output: number; a: number; b: number; out_tier: number }[]>(
  () => store.config?.recipes ?? [],
)

// ── 背包可用性重构（2026-11-17 100 轮打磨 R7/R8）────────────────────

/** 技能库元素筛选（'' = 全部）。默认全量渲染，保持既有测试口径。 */
const SKILL_FILTERS: Array<{ key: string; label: string }> = [
  { key: '', label: '全部' },
  { key: 'fire', label: '焰' },
  { key: 'ice', label: '冰' },
  { key: 'lightning', label: '电' },
  { key: 'corrosion', label: '毒' },
  { key: 'kinetic', label: '动能' },
]
const skillFilterEl = ref('')
const skillOwnedOnly = ref(false)
function clearSkillFilters() {
  skillFilterEl.value = ''
  skillOwnedOnly.value = false
}

/** 熔炼折叠：默认只显示当前可熔炼的配方，其余收进「查看全部」。 */
const showAllRecipes = ref(false)

/** 当前可熔炼的配方（两个材料都拥有）。 */
const craftableRecipes = computed(() => recipes.value.filter((r) => missingFor(r).length === 0))

/** 熔炼区实际渲染的配方：未展开时只给可熔炼的，展开时全量（可熔炼的排前面）。 */
const shownRecipes = computed(() => {
  if (showAllRecipes.value) {
    return [...craftableRecipes.value, ...recipes.value.filter((r) => missingFor(r).length > 0)]
  }
  return craftableRecipes.value
})

/** 技能名查表：配方两端都是技能 id，界面要显示名字。 */
function skillNameOf(id: number): string {
  return skillById.value.get(id)?.name ?? `#${id}`
}

const skins = computed<any[]>(() => store.config?.skins ?? [])

/** 皮肤稀有度 → 图标底座配色（与皮肤图鉴共用同一套 badge 类）。 */
function skinBadgeClass(r: string): string {
  const map: Record<string, string> = {
    rare: 'badge-rare',
    epic: 'badge-epic',
    legendary: 'badge-legendary',
  }
  return map[r] ?? ''
}

/** 模板里 rarity-chip 类名的白名单校验（未知稀有度走 common 中性样式）。 */
const SKIN_RARITY: Record<string, true> = { rare: true, epic: true, legendary: true, common: true }

function skinRarityLabel(r: string): string {
  const map: Record<string, string> = { rare: '稀有', epic: '史诗', legendary: '传说' }
  return map[r] ?? r
}

/** 品质中文名；未知品质原样返回（不要吞掉后端新增的档位）。 */


/** 词条渲染成「暴击 +42 · 护甲 +18」。未知词条名原样显示。 */
function affixText(affixes: { affix: string; value: number }[]): string {
  if (!affixes || affixes.length === 0) return '（无词条）'
  return affixes.map((a) => `${affixName(a.affix)} +${a.value}`).join(' · ')
}

/** 我持有的宝石实例（第 150 轮新增读取面）。 */
const ownedGems = ref<OwnedGem[]>([])
const showGemGuide = ref(false)
const lastWash = ref<{ id: number; before: string } | null>(null)
/**
 * 宝石列表加载失败原因；空串 = 最近一次加载成功。
 *
 * 此前失败时直接把 ownedGems 置空，模板便显示「还没有宝石。去商城买一颗 →」——
 * 玩家明明有宝石（甚至已佩戴），却被告知没有并被引导再买一颗。
 * 与 battles.vue / me.vue 的 loadError 同一判据。
 */
const gemsLoadError = ref('')
/** 正在洗练的宝石 id；非 0 时该行禁用，防连点连扣券。 */
const washingId = ref(0)

/** t673：返回背包可能连续触发 onShow，只让最新一轮写回宝石。 */
let gemsSeq = 0

async function loadGems() {
  const seq = ++gemsSeq
  gemsLoadError.value = ''
  try {
    const r = await api.fetchGems()
    if (seq !== gemsSeq) return
    ownedGems.value = r.gems ?? []
  } catch (e) {
    if (seq !== gemsSeq) return
    // 拉不到 ≠ 没有：保留已有列表（失败不该抹掉上次成功的结果），
    // 把真实原因上屏并可重试；不清空成「没有宝石」。
    gemsLoadError.value = (e as Error)?.message || '请稍后重试'
  }
}

/**
 * 洗练一颗宝石。
 *
 * 失败不静默：券是玩家花钱买的，扣了却没生效是最容易被当成 bug 报上来的状态，
 * 所以要么 toast 原因、要么明确成功。
 */
/** 不可逆消耗的二次确认（t446）：取消/失败一律按 false 处理。 */
function confirmConsume(title: string, content: string, confirmText: string): Promise<boolean> {
  return new Promise((resolve) => {
    uni.showModal({
      title,
      content,
      confirmText,
      cancelText: '取消',
      success: (res) => resolve(!!res.confirm),
      fail: () => resolve(false),
    })
  })
}

async function doWash(g: OwnedGem) {
  // R287：洗练写 user_gems.affixes 并用局部旧快照回填，接入共享写守卫，
  // 与应用预设/穿戴/穿戴宝石等写同批宝石的入口双向互锁。
  if (washingId.value !== 0 || presetWriteBusy.value) return
  if ((store.wallet.tokens?.gem_wash_token ?? 0) < 1) {
    uni.showToast({ title: '没有洗练券', icon: 'none' })
    return
  }
  // t446：洗练券不可逆，先确认。守卫必须在弹窗前置位（同 shop.vue doBuy）：
  // 弹窗 await 期间若不置位，连点会弹出多个确认框、吞掉多张券。
  washingId.value = g.id
  presetWriteBusy.value = true
  try {
    const ok = await confirmConsume(
      '确认洗练',
      `洗练「${g.name}」？当前：${affixText(g.affixes)}。消耗 1 张洗练券，品质不变，原词条将被随机替换。`,
      '洗练',
    )
    if (!ok) return
    const r = await api.washGem(g.id)
    const i = ownedGems.value.findIndex((x) => x.id === g.id)
    if (i >= 0 && r.gem) {
      lastWash.value = { id: g.id, before: affixText(g.affixes) }
      ownedGems.value.splice(i, 1, r.gem)
    } else {
      await loadGems()
    }
    // 余额以服务端为准：本地那份在这笔扣减前是旧的。
    await store.refreshProfile()
    uni.showToast({ title: '洗练完成', icon: 'none' })
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    washingId.value = 0
    presetWriteBusy.value = false
  }
}

/** 佩戴/卸下共用忙标志（同一时刻只有一颗宝石在处理）。 */
const gemBusyId = ref(0)

/** 已佩戴计数（标题里的 x/6，与服务端 EquipSlotLimit 一致）。 */
const equippedGemCount = computed(() => ownedGems.value.filter((g) => g.equipped_slot).length)

/** G100 已佩戴宝石词条总加成：跨 6 颗求和，玩家不必自己心算「一共加了多少」。 */
const equippedAffixTotal = computed(() => {
  const m = new Map<string, number>()
  for (const g of ownedGems.value) {
    if (!g.equipped_slot) continue
    for (const a of g.affixes ?? []) {
      m.set(a.affix, (m.get(a.affix) ?? 0) + a.value)
    }
  }
  return [...m.entries()]
    .map(([key, value]) => ({ key, name: affixName(key), value }))
    .sort((a, b) => b.value - a.value)
})

/**
 * 佩戴一颗宝石（第 20 轮）。这是宝石词条生效的唯一开关 ——
 * 服务端把 equipped_slot 写上之后，构筑侧立刻吃到词条。
 */
async function doEquipGem(g: OwnedGem) {
  if (gemBusyId.value !== 0 || presetWriteBusy.value) return
  if (equippedGemCount.value >= 6) {
    // 服务端会拒绝第 7 颗；本地先给出可执行的下一步，而不是一句报错
    uni.showToast({ title: '已佩戴 6 颗，先卸下一颗再佩戴', icon: 'none' })
    uni.pageScrollTo({ selector: '.owned-gems', duration: 200 })
    return
  }
  gemBusyId.value = g.id
  presetWriteBusy.value = true
  try {
    // 佩戴前后属性差分只是本机可选的「收益上报」增强：拉不到 /me 不该阻塞佩戴本身。
    let beforeMe: unknown = null
    try { beforeMe = await api.fetchMe() } catch { beforeMe = null }
    const r = await api.equipGem(g.id)
    const i = ownedGems.value.findIndex((x) => x.id === g.id)
    if (i >= 0 && r.gem) ownedGems.value.splice(i, 1, r.gem)
    // 佩戴改变构筑 → 刷新档案（power/rating 以服务端为准）。
    await store.refreshProfile()
    // 差分结果按服务端 /me 的 user_id（store.userId）与宝石 id 建缓存键；不写真值到代码或日志。
    captureGemGain(beforeMe).then((data) => {
      if (!data) return
      try {
        localStorage.setItem(r10GemGainCacheKey(store.userId, g.id), JSON.stringify(data))
        localStorage.setItem(r10GemGainLastKey(store.userId), String(g.id))
      } catch { /* 隐私模式下写入失败不影响佩戴 */ }
    })
    uni.showToast({ title: '已佩戴，词条已生效', icon: 'none' })
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    gemBusyId.value = 0
    presetWriteBusy.value = false
  }
}

/** 卸下一颗宝石（幂等；同样刷新档案）。 */
async function doUnequipGem(g: OwnedGem) {
  if (gemBusyId.value !== 0 || presetWriteBusy.value) return
  gemBusyId.value = g.id
  presetWriteBusy.value = true
  try {
    // 同佩戴：差分只是可选增强，拉取失败不阻塞卸下。
    let beforeMe: unknown = null
    try { beforeMe = await api.fetchMe() } catch { beforeMe = null }
    const r = await api.unequipGem(g.id)
    const i = ownedGems.value.findIndex((x) => x.id === g.id)
    if (i >= 0 && r.gem) ownedGems.value.splice(i, 1, r.gem)
    await store.refreshProfile()
    captureGemGain(beforeMe).then((data) => {
      if (!data) return
      try {
        localStorage.setItem(r10GemGainCacheKey(store.userId, g.id), JSON.stringify(data))
        localStorage.setItem(r10GemGainLastKey(store.userId), String(g.id))
      } catch { /* 隐私模式下写入失败不影响卸下 */ }
    })
    uni.showToast({ title: '已卸下', icon: 'none' })
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    gemBusyId.value = 0
    presetWriteBusy.value = false
  }
}

/**
 * 道具清单（`/wallet` 的 `tokens`，第 150 轮才有消费方）。
 *
 * 每条都写明**现在到底能不能用**。这不是文案洁癖：
 * `revive_token` 与 `gem_wash_token` 一度买得到却没有消费端点，
 * 玩家在商城买了之后在任何地方都找不到自己的道具，
 * 那是最容易被当成 bug 报上来的一种状态。
 *
 * 复活币接上了消费端点（开战扣 1 枚 + 本关当前血量 +30% = 多扛 3 次漏怪），
 * 从下架恢复；洗练石仍无消费端点（且玩家拿不到宝石实例），保持下架并在
 * 这里写明。界面文案跟着服务端状态走 —— 「已下架」与「可用」不能各说各话。
 */
const tokenRows = computed(() => {
  const tokens = store.wallet.tokens ?? {}
  const catalog: { kind: string; label: string; status: string; action?: 'mastery' | 'gems' | 'stage'; actionLabel?: string }[] = [
    {
      kind: 'mastery_reset',
      label: '专精重铸券',
      status: '清空全部已点亮的专精节点，返还已用专精点。',
      action: 'mastery',
      actionLabel: '去专精页使用',
    },
    {
      kind: 'revive_token',
      label: '复活币',
      status: '开战时自动消耗 1 枚，本关当前血量 +30%（约多扛 3 次漏怪；扣币时机与体力一致）。',
      action: 'stage',
      actionLabel: '去关卡开战',
    },
    {
      kind: 'gem_wash_token',
      label: '宝石洗练券',
      // 2026-10-21（P2-6）：这段文案此前说「尚未接入、已从商城下架」，
      // 而服务端的事实**正好相反** ——
      //   - `POST /me/gems/:id/wash` 已接通（server/internal/service/gems.go）
      //   - 商城商品 `shop_gem_wash` 是**在售**的（seed.go 的 delisted=false
      //     → enabled=true）
      //   - 宝石本体 `shop_gem` 也在售
      // 一句与事实相反的文案比没有文案更糟：玩家看着「用不了」就不买了。
      status: '在「我的宝石」里选中一颗宝石，点「洗练」消耗 1 枚，重掷词条（品质不变）。',
      action: 'gems',
      actionLabel: '去洗练宝石',
    },
  ]
  return catalog.map((c) => ({ ...c, count: tokens[c.kind] ?? 0 }))
})

/** 道具行的直达入口：去对应页面使用，而不是只留一段说明文字。 */
function goTokenUse(action: 'mastery' | 'gems' | 'stage') {
  if (action === 'mastery') {
    uni.navigateTo({
      url: '/subPackages/extra/pages/mastery/mastery',
      fail: () => uni.showToast({ title: '页面加载失败', icon: 'none' }),
    })
    return
  }
  if (action === 'gems') {
    bagTab.value = 'gems'
    uni.pageScrollTo({ selector: '.bag-tabs', duration: 200 })
    return
  }
  uni.navigateTo({
    url: '/pages/stage/stage',
    fail: () => uni.showToast({ title: '页面加载失败', icon: 'none' }),
  })
}

function goSkins() {
  uni.navigateTo({
    url: '/subPackages/extra/pages/skins/skins',
    fail: () => uni.showToast({ title: '页面加载失败', icon: 'none' }),
  })
}

// ── 技能升级 ────────────────────────────────────────────────
//
// 端点 `POST /me/skills/:id/upgrade` 从 Round 25 就在了，
// 但**客户端一直没有入口** —— 那是个只有后端的装饰功能，玩家点不到。
// 本项目反复吃过「只写不读」的亏，这次是自己刚犯的。

const upgrading = ref<number | null>(null)

/** 升级规则来自 /config，与结算逻辑同源（不硬编码）。 */
const skillRules = computed(() => (store.config as any)?.skill_rules ?? null)

/** 玩家拥有该技能时的等级；未拥有返回 0。 */
function levelOf(skillId: number): number {
  const bag = store.build?.skills
  if (!bag) return 0
  const row = bag[String(skillId)]
  return typeof row?.level === 'number' ? row.level : 0
}

/**
 * 玩家是否已解锁该技能 —— 判据是服务端 `build.skills` 里有没有这一行。
 *
 * 为什么不写成 `levelOf() > 0`：那是同一个事实的另一种说法，而这里要表达的是
 * **能不能操作**（装备与升级都要过服务端的解锁校验），读键存在性更贴题意。
 *
 * build 未就绪（/me 还没回来，或拉取失败）时**不假装拥有**：
 * 那种状态下点任何按钮都只会被服务端拒（400），先按未解锁渲染更诚实。
 */
function isOwned(skillId: number): boolean {
  const bag = store.build?.skills
  return !!bag && Object.prototype.hasOwnProperty.call(bag, String(skillId))
}

/** 升到下一级的金币花费（线性：基数 × 当前等级）。 */
function upgradeCost(skillId: number): number {
  const r = skillRules.value
  if (!r) return 0
  return r.base_cost * Math.max(levelOf(skillId), 1)
}

function isMaxLevel(skillId: number): boolean {
  const r = skillRules.value
  if (!r) return true
  return levelOf(skillId) >= r.max_level
}

function canAfford(skillId: number): boolean {
  return store.wallet.coin >= upgradeCost(skillId)
}

/**
 * 展示用的伤害（含等级加成）。
 *
 * ⚠️ 用与服务端 `SkillLevelCoef` 相同的公式现算，而不是读后端给的数 ——
 * 后端不下发「升级后的伤害」，而这里要显示的是**当前等级下**的伤害。
 * 公式在 `game/skill.ts` 的 `skillBaseDamageAtLevel` 里，两处一致。
 */
/**
 * 展示用的伤害（含等级加成）。
 *
 * 返回 `number` 而不是 string：`skillBaseDamageAtLevel` 返回 bigint，
 * 而模板 `{{ damageAt(s) }}` 把它当数值显示。这里显式转成 number，
 * **不能**用 `.toString()` —— 那会把返回类型悄悄变成 string
 * （声明写的是 number，于是 vue-tsc 报 TS2322）。
 *
 * bigint → number 在伤害这个量级（1e4~1e6）不会有精度问题；
 * 真要严格的话应该保留 bigint 并在模板里显式格式化，
 * 但那会改动模板与测试，超出本轮范围。
 */
function damageAt(s: SkillDef): number {
  const r = skillRules.value
  if (!r) return s.base_damage
  return Number(
    skillBaseDamageAtLevel(
      { maxLevel: r.max_level, coefPermille: r.coef_permille, baseCost: r.base_cost },
      BigInt(s.base_damage),
      levelOf(s.id),
    ),
  )
}

/**
 * 升级后的伤害预览（2026-11-01 新一轮第 61 轮）。
 * 与 damageAt 同一公式、等级 +1 —— 玩家升级前能看到收益，
 * 「花金币值不值」不必先点了升级再看。
 */
function nextDamageAt(s: SkillDef): number {
  const r = skillRules.value
  if (!r) return s.base_damage
  return Number(
    skillBaseDamageAtLevel(
      { maxLevel: r.max_level, coefPermille: r.coef_permille, baseCost: r.base_cost },
      BigInt(s.base_damage),
      levelOf(s.id) + 1,
    ),
  )
}

async function doUpgrade(skillId: number): Promise<void> {
  if (upgrading.value !== null || presetWriteBusy.value) return // 防连点 + 同批资源共享写守卫（t630）
  if (!isOwned(skillId)) {
    // 未解锁的技能服务端必拒（UpgradeSkill → 「技能 N 未拥有」），
    // 本地先拦下：白跑一趟网络还只换来一句「升级失败」。
    uni.showToast({ title: '技能未解锁', icon: 'none' })
    return
  }
  if (skillById.value.get(skillId)?.kind !== 'active') return
  upgrading.value = skillId
  presetWriteBusy.value = true
  try {
    const r = await api.upgradeSkill(skillId)
    // 响应里带 wallet，直接更新，不必再拉一次
    store.wallet = { ...store.wallet, ...r.wallet }
    // 等级来自 build 快照，必须重新拉 —— 本地缓存的还是旧等级
    await store.refreshProfile()
    uni.showToast({ title: `升级成功 Lv.${r.level}`, icon: 'none' })
  } catch (e: any) {
    uni.showToast({ title: e?.message ?? '升级失败', icon: 'none' })
  } finally {
    upgrading.value = null
    presetWriteBusy.value = false
  }
}

/** 熔炼中的产物 id（防连点；null = 空闲）。 */
const synthesizing = ref<number | null>(null)

/** 配方缺哪些材料（空数组 = 两个材料都拥有，可以熔炼）。 */
function missingFor(r: { a: number; b: number }): number[] {
  const out: number[] = []
  if (!isOwned(r.a)) out.push(r.a)
  if (!isOwned(r.b)) out.push(r.b)
  return out
}

/**
 * 熔炼两个材料技能。
 *
 * 本地只拦「材料不齐」这一层（约束 19：不给假按钮）——
 * 配方存在性、等级门槛、产物是否已拥有，全部由服务端判定
 * （`SynthesizeSkills`，材料会被消耗）。
 */
async function doSynthesize(r: { a: number; b: number; output: number }): Promise<void> {
  if (synthesizing.value !== null || presetWriteBusy.value) return // 防连点 + 同批资源共享写守卫（t630）
  if (missingFor(r).length) {
    uni.showToast({ title: '材料未集齐', icon: 'none' })
    return
  }
  // t446：熔炼会吞掉两个已拥有的材料技能，先确认。守卫在弹窗前（同 shop.vue doBuy）：
  // 弹窗待决期间 synthesizing 与 presetWriteBusy 已置位，连点/交叉写都不会发生。
  synthesizing.value = r.output
  presetWriteBusy.value = true
  try {
    const ok = await confirmConsume(
      '确认熔炼',
      `熔炼「${skillNameOf(r.a)}」+「${skillNameOf(r.b)}」→「${skillNameOf(r.output)}」？两个材料技能会被消耗。`,
      '熔炼',
    )
    if (!ok) return
    const res = await api.synthesizeSkills(r.a, r.b)
    // 材料已删、产物已发放、槽位可能被清空 —— build 快照必须重拉。
    // 熔炼服务端会清掉指向材料的出战槽位（synthesis.go 第 6 步），
    // 必须重拉 /me/loadout 并同步页内 selected，否则槽位继续显示已被消耗的技能（幽灵槽）。
    await Promise.all([store.refreshProfile(), store.loadLoadout()])
    selected.value = [...store.loadout]
    uni.showToast({ title: `熔炼成功：${skillNameOf(res.output)}`, icon: 'none' })
  } catch (e: any) {
    uni.showToast({ title: e?.message ?? '熔炼失败', icon: 'none' })
  } finally {
    synthesizing.value = null
    presetWriteBusy.value = false
  }
}

function familyName(f: string): string {
  const m: Record<string, string> = {
    flame: '焰',
    frost: '冰',
    volt: '电',
    kinetic: '物理',
    light: '光',
    blight: '毒',
    drone: '无人机',
    engineering: '工程',
  }
  return m[f] ?? f
}

function skillOf(slotIdx: number): SkillDef | undefined {
  const id = selected.value[slotIdx]
  if (!id) return undefined
  return skillById.value.get(id)
}

function isEquipped(id: number): boolean {
  return selected.value.includes(id)
}

/**
 * 装备/移除一个技能。
 *
 * ⚠️ 必须落服务端。槽位参与回放哈希计算，只存本地的话
 * 验真方拿不到同一份槽位，I-6 失效。因此这里先调接口，
 * 成功才更新 UI；失败必须提示，不能让 UI 显示"已装备"但实际没生效。
 */
async function toggleEquip(id: number) {
  if (presetWriteBusy.value || loading.value || mainLoadError.value) return
  const s = allSkills.value.find((x) => x.id === id)
  if (!s) return
  if (!isOwned(id)) {
    // 服务端对未解锁技能回 400「技能 N 未解锁」。这里先拦：
    // 否则 UI 提示的是「保存失败，出战配置未变更」—— 玩家会当成故障，
    // 而真实原因是他本来就没资格装备它（routes_e2e_test 有 400 断言）。
    uni.showToast({ title: '技能未解锁', icon: 'none' })
    return
  }
  if (s.kind !== 'active') {
    uni.showToast({ title: '被动技能不占主动槽', icon: 'none' })
    return
  }
  const next = [...selected.value]
  const existing = next.indexOf(id)
  if (existing >= 0) {
    next[existing] = 0
  } else {
    let empty = next.indexOf(0)
    if (empty < 0) {
      presetWriteBusy.value = true
      try {
        empty = await new Promise<number>((resolve) => {
          uni.showActionSheet({
            title: `用「${s.name}」替换哪个技能？`,
            itemList: next.map((skillId, index) => `${index + 1} · ${skillNameOf(skillId)}`),
            success: (result) => resolve(result.tapIndex),
            fail: () => resolve(-1),
          })
        })
      } finally {
        presetWriteBusy.value = false
      }
      if (empty < 0 || empty >= next.length) return
      if (next.some((skillId, index) => skillId !== store.loadout[index])) {
        uni.showToast({ title: '槽位已变化，请重新选择', icon: 'none' })
        return
      }
    }
    next[empty] = id
  }
  await saveSlots(next)
}

async function saveSlots(next: number[]) {
  if (presetWriteBusy.value || loading.value || mainLoadError.value) return
  saving.value = true
  presetWriteBusy.value = true
  const ok = await store.persistLoadout(next)
  saving.value = false
  presetWriteBusy.value = false
  if (!ok) {
    uni.showToast({ title: '保存失败，出战配置未变更', icon: 'none' })
    return
  }
  selected.value = [...store.loadout]
  await store.refreshProfile()
}

async function clearSlot(idx: number) {
  const next = [...selected.value]
  if (!next[idx]) return
  next[idx] = 0
  await saveSlots(next)
}

// ---- 阵型预设（第 49 轮） ----
const presets = ref<api.PresetView[]>([])
/**
 * 预设列表加载失败原因；空串 = 最近一次加载成功。
 *
 * 此前失败时直接清空 presets，模板便显示「还没有预设，点这里填名字保存一套」。
 * 而保存/应用/删除成功后都会 `await loadPresets()` 整表刷新 —— 那一次失败
 * 会把刚保存成功的列表抹掉（页面还挂着「✓ 已保存」），玩家只会再存一遍。
 * 与 battles.vue / me.vue / 宝石列表的 loadError 同一判据。
 */
const presetsLoadError = ref('')

/** G136 预设元素指纹：每套预设的元素覆盖 chip，帮玩家区分各套构筑方向。 */
function presetElements(p: api.PresetView): string[] {
  const els = new Set<string>()
  for (const s of p.slots.skills as any[]) {
    const def = allSkills.value.find((d) => d.id === (typeof s === 'number' ? s : s?.id))
    if (def?.element) els.add(def.element)
  }
  return [...els]
}

/**
 * 元素 key → 中文名。
 *
 * 元素映射的单一来源是 game/elements.ts 的 ELEMENT_NAME（图鉴/装备/战报
 * 各页都读它，labels.ts 刻意不复制一份）。未知元素原样返回。
 */
function elementName(e: string): string {
  return ELEMENT_NAME[e as Element] ?? e
}
const presetName = ref('')
/** Y 批 R51/R52：空态可执行化。 */
const presetFocus = ref(false)
/** R85 最近一次保存成功的预设名。 */
const presetSavedName = ref('')
function focusPreset() {
  presetFocus.value = true
}
function goShop() {
  uni.navigateTo({
    url: '/subPackages/extra/pages/shop/shop',
    fail: () => uni.showToast({ title: '页面加载失败', icon: 'none' }),
  })
}
const presetBusyId = ref(0)
/** 保存预设在途标志：与 apply/delete/setCurrent 一样防连点（同名连发会造出多套预设）。 */
const presetSaving = ref(false)
// R276：save/apply/delete/setCurrent 四个入口都写同一份 /me/presets，且各自成功后
// loadPresets() 整表覆盖；交叉点击会让先完成的列表被后到的陈旧快照覆盖。
// 共享在途守卫：任一入口在途时其余入口直接返回。
// R277：doApplyPreset 整组写 loadout/equipment/gems 是多步顺序 await，
// 同页的 toggleEquip/clearSlot/equip/unequip/doEquipGem/doUnequipGem 这些单入口
// 也写同一批资源但各自有独立 busy flag —— 它们同样接入本守卫，
// 避免应用预设在途时被局部旧快照交叉覆盖（双向互锁）。
// R287：doWash 洗练同样写 user_gems.affixes 并用局部旧快照回填，补接入本守卫。
const presetWriteBusy = ref(false)
const SAVING_PRESET_TEXT = '保存中…'

/** t673：预设列表同样按请求序号丢弃陈旧响应。 */
let presetsSeq = 0

async function loadPresets() {
  const seq = ++presetsSeq
  presetsLoadError.value = ''
  try {
    const r = await api.fetchPresets()
    if (seq !== presetsSeq) return
    presets.value = r.presets ?? []
  } catch (e) {
    if (seq !== presetsSeq) return
    // 拉不到 ≠ 没有：保留上次成功的列表，把原因上屏并可重试。
    presetsLoadError.value = (e as Error)?.message || '请稍后重试'
  }
}

async function doSavePreset() {
  if (presetSaving.value || presetWriteBusy.value) return // 防连点：弱网下重复点会建出多套同名预设
  const name = presetName.value.trim()
  if (!name) {
    uni.showToast({ title: '请输入预设名', icon: 'none' })
    return
  }
  presetSaving.value = true
  presetWriteBusy.value = true
  try {
    // 服务端「保存当前构筑」读的是数据库权威槽位；页内 selected 可能是刚点完、
    // 尚未落库的乐观值。先确保权威槽位与界面一致，避免保存出「上一套」预设。
    if (selected.value.some((id, idx) => id !== (store.loadout[idx] ?? 0))) {
      const ok = await store.persistLoadout(selected.value)
      if (!ok) throw new Error('当前出战配置尚未保存成功，请先重试')
    }
    await api.saveCurrentPreset(name)
    presetName.value = ''
    // R85 保存成功后在页内留痕（toast 会消失，玩家可能没看清）
    presetSavedName.value = name
    await loadPresets()
    uni.showToast({ title: '预设已保存', icon: 'none' })
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    presetSaving.value = false
    presetWriteBusy.value = false
  }
}

async function doDeletePreset(p: api.PresetView) {
  if (presetWriteBusy.value) return
  // t469：删除预设不可恢复，先确认；守卫必须在弹窗前置位（同 doWash / doSynthesize）。
  presetWriteBusy.value = true
  try {
    const ok = await confirmConsume('确认删除预设', `删除预设「${p.name}」？删除后无法恢复。`, '删除')
    if (!ok) return
    await api.deletePreset(p.id)
    await loadPresets()
    uni.showToast({ title: '已删除', icon: 'none' })
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    presetWriteBusy.value = false
  }
}

async function doSetCurrent(p: api.PresetView) {
  if (presetWriteBusy.value) return
  presetWriteBusy.value = true
  try {
    await api.setCurrentPreset(p.id)
    await loadPresets()
    uni.showToast({ title: '已设为当前', icon: 'none' })
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    presetWriteBusy.value = false
  }
}

/** 应用预设：依次写技能槽 → 装备 → 宝石（先卸全部再按预设佩戴）。 */
async function doApplyPreset(p: api.PresetView) {
  if (presetBusyId.value !== 0 || presetWriteBusy.value) return
  presetWriteBusy.value = true
  presetBusyId.value = p.id
  // t445：这是多步非原子写入（技能→装备→卸宝石→逐颗佩戴），中途失败会留下
  // 半截状态。记录应用前快照与已完成的步骤，失败时按它尽力回滚。
  const prevSkills = [...store.loadout]
  // t457：只快照「已装备」件。myEquipments 含同部位多件已拥有装备，
  // 整组 PUT 会给同部位传多个 id，服务端 400 拒绝，回滚被 catch{} 吞掉。
  const prevEquipment = myEquipments.value.filter((e) => e.equipped).map((e) => e.id)
  const removedGems: number[] = []
  const appliedGems: number[] = []
  let skillsWritten = false
  let equipmentWritten = false
  let allWritesDone = false
  try {
    // 1. 出战技能（槽位参与回放哈希，必须走服务端）
    const ok = await store.persistLoadout(p.slots.skills)
    if (!ok) throw new Error('出战技能保存失败')
    skillsWritten = true
    // 第 94 轮：槽位 UI 用的是页内 selected，不是 store.loadout ——
    // 不同步的话应用成功后槽位/热量预算还显示挂载时的旧快照
    // （toggleEquip/clearSlot 成功后同样有这一步）。
    selected.value = [...store.loadout]
    // 2. 装备整组替换。响应带整组新 items，写回 myEquipments，
    // 否则装备行的已装备标记/穿戴贡献/换装建议全停在旧状态（equip/unequip 同款写法）。
    const eqres = await api.saveEquippedEquipment(p.slots.equipment)
    equipmentWritten = true
    myEquipments.value = eqres.items ?? myEquipments.value
    // 3. 宝石：先卸当前全部已佩戴，再按预设逐个佩戴（上限 6 颗由服务端判）
    const gresp = await api.fetchGems()
    for (const g of gresp.gems ?? []) {
      if (g.equipped_slot) {
        await api.unequipGem(g.id)
        removedGems.push(g.id)
      }
    }
    for (const id of p.slots.gems) {
      await api.equipGem(id)
      appliedGems.push(id)
    }
    allWritesDone = true
    // 刷新全部状态
    await Promise.all([loadPresets(), loadGems()])
    await store.refreshProfile()
    uni.showToast({ title: '已应用预设', icon: 'none' })
  } catch (e) {
    uni.showToast({ title: (e as Error).message, icon: 'none' })
    // t445：best-effort 回滚到应用前。先卸掉本次已戴上的，再按原顺序戴回原来的，
    // 最后写回技能与装备；单步失败不中断，界面以 finally 的重拉为准。
    // 只在写入未全部完成时回滚：全部写完后仅刷新失败，预设其实已生效，不应撤销。
    if (!allWritesDone) {
      for (const id of [...appliedGems].reverse()) {
        try { await api.unequipGem(id) } catch { /* 尽力而为 */ }
      }
      for (const id of removedGems) {
        try { await api.equipGem(id) } catch { /* 尽力而为 */ }
      }
      if (skillsWritten) {
        try { await store.persistLoadout(prevSkills) } catch { /* 尽力而为 */ }
        selected.value = [...store.loadout]
      }
      if (equipmentWritten) {
        try { await api.saveEquippedEquipment(prevEquipment) } catch { /* 尽力而为 */ }
      }
      // t457：回滚本身也可能失败，按服务端真值重拉装备，
      // 不能让装备行停在半截预设状态。
      await loadEquipment()
    }
  } finally {
    presetBusyId.value = 0
    presetWriteBusy.value = false
    // t445：无论成败都重拉宝石列表（loadGems 内部把错误上屏，不抛出）：
    // 回滚也是 best-effort，界面不能停在半截佩戴态。
    await loadGems()
  }
}

/** R4：把当前主动槽翻译成一条规则结论，不新增接口、不写死元素搭配。 */
const r4AiBag = computed(() => {
  if (!allSkills.value.length) return null
  const maxSlots = store.activeSlots
  const used = selected.value.map((id, idx) => ({ id, idx })).filter((s) => s.id > 0)
  const elements = new Set(used.map((s) => skillOf(s.idx)?.element).filter(Boolean))
  const count = elements.size
  return {
    slotCount: used.length,
    elementCount: count,
    conclusion: count < 2
      ? `当前只带 ${count} 种元素，多数反应链需要 2 种以上`
      : used.length >= maxSlots ? `已带齐 ${maxSlots} 个技能，覆盖 ${count} 种元素。可直接选择新技能替换。` : `当前覆盖 ${count} 种元素，还可装备 ${maxSlots - used.length} 个技能`,
    basis: `依据：${maxSlots} 个出战槽 / 技能元素（图鉴 ${allSkills.value.length} 项）· 更新于本次进入`,
  }
})

function r4GoBag() {
  bagTab.value = 'skills'
  if (!allSkills.value.length) {
    uni.navigateTo({ url: '/pages/stage/stage' })
    return
  }
  uni.pageScrollTo({ selector: '.bag-tabs', duration: 200 })
}

/**
 * M3（t231）：主数据加载（出战槽位 / 档案 / 宝石 / 装备）。
 *
 * 失败必须落在 mainLoadError 上：此前 Promise.all 抛错只会留下未处理
 * rejection，页面随后显示「还没有可用技能」的假空态，且没有重试入口。
 */
/**
 * t673：返回背包时 onShow 会再次调用；只允许最新一轮写 loading /
 * mainLoadError / selected。否则旧请求后到会把刚刷新的槽位盖回旧值。
 */
let mainDataSeq = 0

async function loadMainData(): Promise<void> {
  const seq = ++mainDataSeq
  loading.value = true
  mainLoadError.value = ''
  try {
    const [loadoutOk] = await Promise.all([
      store.loadLoadout(),
      store.refreshProfile(),
      // t673：refreshProfile 内部已并行拉 /wallet，所以返回背包时洗练券
      // 等余额也会刷新；这里不再单独调 refreshWallet，避免重复请求。
      loadGems(),
      loadEquipment(),
    ])
    if (seq !== mainDataSeq) return
    // loadLoadout 内部吞掉异常并回退本地值，只能靠返回值判断失败。
    if (!loadoutOk) mainLoadError.value = '出战配置加载失败'
  } catch (e) {
    if (seq !== mainDataSeq) return
    mainLoadError.value = (e as Error)?.message || '数据加载失败'
  } finally {
    // ⚠️ 用 finally：没有它，一次抛错就把 loading 永久留在 true，
    // 页面从此一直显示「加载中」。
    if (seq === mainDataSeq) loading.value = false
  }
  if (seq !== mainDataSeq) return
  selected.value = [...store.loadout]
  while (selected.value.length < store.activeSlots) selected.value.push(0)
  await focusBagItem()
}

/** t673：首屏由 onMounted 负责，onShow 只在返回复用时刷新（仿 shop/rank）。 */
let initialLoadDone = false

onMounted(async () => {
  if (!store.loggedIn) await store.login()
  // 第 145 轮：修前只 loadLoadout 不 refreshProfile —— 已登录态直接进背包时
  // （未先经过 index/battle/me）store.build 为 null 或陈旧，levelOf 恒 0、
  // 升级花费恒按 1 级算，与玩家真实养成不符。两者并发拉取，互不阻塞。
  // 宝石（第 150 轮）与它们并发：它只影响下面那块「我的宝石」，不参与槽位逻辑。
  // 2026-10-21（P4-1）：装备也要一起拉 ——
  // 此前背包页的装备区是纯目录，玩家看不到自己有哪些、也装不了。
  await loadMainData()
  await loadPresets()
  initialLoadDone = true
})

onShow(() => {
  if (!initialLoadDone || !store.loggedIn) return
  void loadMainData()
  void loadPresets()
})
</script>

<style scoped>
.bag-summary { display: flex; justify-content: space-between; align-items: center; min-height: 80rpx; color: var(--text-2); font-size: 24rpx; }
.spotlight { background: var(--fire-soft); box-shadow: inset 5rpx 0 var(--fire); padding-left: 16rpx; }
/* G138 已装备贡献 */
.equip-contrib { margin-bottom: 12rpx; padding: 8rpx 12rpx; background: var(--ok-soft, rgba(126,231,135,0.1)); border-radius: 8rpx; }

/* G136 预设元素指纹 */
.preset-elements { display: block; font-size: 20rpx; color: var(--muted); margin-top: 4rpx; }
.pe-tag { display: inline-block; font-size: 18rpx; padding: 0 6rpx; border-radius: 4rpx; margin-left: 4rpx; }

/* G122 出战热量预算 */
.heat-budget { margin-top: 12rpx; padding-top: 12rpx; border-top: 1rpx solid var(--border); }
.hb-head { display: flex; flex-direction: row; justify-content: space-between; margin-bottom: 8rpx; }
.hb-warn { color: var(--bad); font-weight: 600; }
.hb-track { height: 12rpx; background: var(--panel-3); border-radius: 999rpx; overflow: hidden; }
.hb-fill { height: 100%; background: var(--fire); border-radius: 999rpx; }

/* G100 已佩戴宝石词条总加成 */
.gem-affix-total { display: flex; flex-wrap: wrap; gap: 8rpx; margin-bottom: 12rpx; }
.gat-chip {
  background: var(--kinetic-soft);
  color: var(--kinetic);
  border-radius: 8rpx;
  padding: 4rpx 12rpx;
  font-size: 22rpx;
}

/* G65 换装建议 */
.gear-suggest-card {
  background: rgba(126, 231, 135, 0.06);
  border: 1rpx solid rgba(126, 231, 135, 0.3);
  border-radius: 12rpx;
  padding: 16rpx;
  margin-bottom: 20rpx;
}
.gear-suggest-row {
  display: flex;
  flex-direction: row;
  flex-wrap: wrap;
  gap: 8rpx;
  align-items: baseline;
  padding: 6rpx 0;
}
.gear-better { color: var(--ok); font-weight: 600; }
.gear-gain {
  color: var(--warn);
  font-size: 20rpx;
  background: var(--panel-3);
  padding: 2rpx 8rpx;
  border-radius: 6rpx;
}
/*
 * 页签吸顶（2026-11-17 100 轮打磨 R10）。
 *
 * 背包即使重构后仍是全页最长的页面 —— 滚到技能库第 40 行想切「宝石」时，
 * 页签早已滚出屏幕。sticky 吸顶让页签在任何滚动深度都可达；
 * 背景填 var(--bg) 并用负边距盖住两侧，避免滚动内容从字缝里透出。
 */
/* R85 预设保存成功留痕 */
.preset-saved-hint {
  display: block;
  font-size: 22rpx;
  color: var(--ok);
  margin: 8rpx 0;
}

/* R76 页签数量徽章 */
.tab-count {
  margin-left: 6rpx;
  font-size: 20rpx;
  color: var(--dim);
}

.bag-tabs {
  position: sticky;
  top: 0;
  z-index: 20;
  margin: 0 -8rpx 4rpx;
  padding: 14rpx 8rpx;
  background: var(--bg);
}
.gear-loss { color: var(--bad); }

.preset-save-row {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 16rpx;
  margin-bottom: 8rpx;
}

.preset-input {
  flex: 1;
  min-width: 0;
  border: 1rpx solid var(--border);
  border-radius: 8rpx;
  background: var(--panel-2);
  color: var(--text);
  padding: 10rpx 14rpx;
  font-size: 24rpx;
}

.preset-item {
  border-bottom: 1rpx solid var(--border);
}

.preset-item:last-child {
  border-bottom: none;
}

.slots {
  display: flex;
  flex-direction: row;
  gap: 12rpx;
}

.slot {
  flex: 1;
  min-height: 120rpx;
  border-radius: 12rpx;
  border: 1rpx solid var(--border);
  background: var(--panel-2);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 12rpx 6rpx;
  gap: 6rpx;
}

.slot.empty {
  opacity: 0.4;
}

/* 槽位元素图标座（2026-11-17）：替代原元素文字 tag */
.slot-icon {
  width: 52rpx;
  height: 52rpx;
  border-radius: 12rpx;
  display: flex;
  align-items: center;
  justify-content: center;
}

.slot-name {
  font-size: 22rpx;
}

.skill-row {
  display: flex;
  flex-direction: row;
  align-items: flex-start;
  padding: 20rpx 0;
  border-bottom: 1rpx solid var(--border-soft);
}

.skill-row:last-child {
  border-bottom: none;
}

.skill-name {
  font-size: 26rpx;
  font-weight: 600;
  /* 技能名不竖折：挤了就省略号，行高一致 */
  white-space: nowrap;
}

/* 技能描述单行省略（2026-11-17 100 轮打磨 R9）：行高可控，长描述不再把行撑成三行 */
.skill-descr {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.skill-act {
  flex-shrink: 0;
  max-width: 42%;
  margin-left: 16rpx;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 6rpx;
}

/*
 * 这里以前有一份 `.link` 定义（橙底胶囊），而「我的」页里有另一份
 * （蓝色下划线）—— 同一个类名两种外观，玩家无法判断哪个能点。
 * 现在 `.link` 统一在 styles/common.css 里（主色文字 + 足够大的点击盒）。
 * 需要「看起来像按钮」的操作改用 `.chip-btn`。
 */

.equip-row {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 16rpx;
  padding: 16rpx 0;
  border-bottom: 1rpx solid var(--border);
}

.equip-row:last-child {
  border-bottom: none;
}

.gem-row {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12rpx;
}

.gem-chip {
  background: var(--panel-2);
  border-radius: 10rpx;
  padding: 14rpx 16rpx;
}

/* 宝石条目切面图标座（2026-11-17）：属性配色走共享 badge 类 */
/* 筛选行（2026-11-17 100 轮打磨 R7）：元素 chips + 只看已拥有 */
.filter-row {
  display: flex;
  flex-direction: row;
  flex-wrap: wrap;
  gap: 10rpx;
  margin-bottom: 16rpx;
}
.filter-row .chip {
  padding: 8rpx 20rpx;
  font-size: var(--fs-xs);
}

.gem-chip-icon {
  width: 44rpx;
  height: 44rpx;
  border-radius: 10rpx;
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.gem-name {
  font-size: 24rpx;
  font-weight: 600;
  display: block;
}

.recipe-row {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 10rpx;
  padding: 8rpx 0;
}

/* 宝石槽满的常驻提示：点佩戴前就知道要先卸下一颗 */
.gem-slot-full-hint {
  margin-left: 12rpx;
  font-size: 20rpx;
  color: var(--warn);
}

/* 道具行直达入口（去专精页/去洗练/去关卡） */
.token-use {
  display: inline-block;
  margin-top: 6rpx;
  font-size: 22rpx;
}
</style>
