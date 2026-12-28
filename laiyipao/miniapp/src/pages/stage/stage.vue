<template>
  <view class="page-root">
    <view class="pad safe-bottom">
      <!-- t13 / F-10-1：首屏作战简报 hero —— 让"在哪、打哪关、还差多少"先被看见 -->
      <view v-if="!store.configLoading && chapterLevels.length" class="stage-hero" aria-label="章节作战简报">
        <view class="stage-hero-head">
          <text class="stage-hero-eyebrow">作战简报 · ACTIVE FRONT</text>
          <text class="stage-hero-chapter">{{ (chapters.find(c => c.id === curChapter) || {}).name || '当前章节' }}</text>
        </view>
        <view class="stage-hero-body">
          <view class="stage-hero-level">
            <text class="stage-hero-num mono">{{ activeLevelId }}</text>
            <text class="stage-hero-cap">当前关卡</text>
          </view>
          <view class="stage-hero-meter">
            <view class="stage-hero-meter-head">
              <text class="muted">章节推进</text>
              <text v-if="starsReady" class="mono">{{ chapterStars }}★ / {{ chapterTotal }}★</text>
              <text v-else class="dim">{{ starsLoadError ? '星数不可用' : '加载中…' }}</text>
            </view>
            <view v-if="starsReady" class="stage-hero-track">
              <view
                class="stage-hero-meter-fill"
                :style="{ width: chapterTotal ? (chapterStars / chapterTotal * 100) + '%' : '0%' }"
              />
            </view>
            <view class="stage-hero-rail" aria-label="五元素战线">
              <text class="sh-fire">火</text>
              <text class="sh-ice">冰</text>
              <text class="sh-lightning">雷</text>
              <text class="sh-corrosion">蚀</text>
              <text class="sh-kinetic">动</text>
            </view>
          </view>
        </view>
        <view class="stage-hero-cta" role="button" tabindex="0" @click="enter(activeLevelId)" @keydown.enter="enter(activeLevelId)" @keydown.space.prevent="enter(activeLevelId)">{{ activeLevelId > store.unlockedLevel ? '预览未解锁关卡' : '查看战前详情' }} · 第 {{ activeLevelId }} 关 →</view>
      </view>

      <!-- R5：作战推进眉题 + 当前存档指标 + 规则引擎推进建议 -->
      <view class="section-kicker r5-section r5-enter">
        <text class="section-kicker-cn">作战推进</text>
        <text class="section-kicker-en">FRONT ANALYSIS · RULE ENGINE</text>
        <text class="r3-ai-badge">AI</text>
      </view>
      <view v-if="!store.configLoading && chapterLevels.length && starsReady" class="r3-kpi r5-enter">
        <view class="r3-kpi-main">
          <text class="r3-kpi-num">{{ chapterStars }}/{{ chapterTotal }}</text>
          <text class="r3-kpi-label">本章星级</text>
          <text class="r3-kpi-sub">体力净消耗 {{ energyBudget.net }} · 剩 {{ energyBudget.count }} 关未通关</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ chapterOverview.filter(c => c.pct > 0).length }}</text>
          <text class="r3-kpi-label">已推进章节</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ bossLevels.length }}</text>
          <text class="r3-kpi-label">本章首领关</text>
        </view>
      </view>
      <view v-if="r5AiStage.visible && !store.configLoading" class="r3-ai r5-enter">
        <view class="r3-ai-head">
          <text class="r3-ai-badge">AI</text>
          <text class="r3-ai-title">AI 推进建议</text>
          <text class="r3-ai-engine">规则引擎</text>
        </view>
        <text class="r3-ai-conclusion">{{ r5AiStage.conclusion }}</text>
        <text class="r3-ai-basis">依据：关卡曲线/地形/星数 · 当前存档 · 更新于本次进入 · 关卡首领/敌种/地形配置</text>
        <text class="r3-ai-cta" role="button" @click="r5GoLevel()" tabindex="0" @keydown.enter="r5GoLevel()">{{ r5AiStage.ctaText }}</text>
      </view>

      <!-- 加载中 / 空态（2026-10-21 P6-1）-->
      <view v-if="store.configLoading" class="card">
        <text class="muted">加载中…</text>
      </view>
      <!-- M1（t231）：配置根本没加载成功时这是失败态，不是「本章节没有关卡」；
           也不能把 CTA 指向必然失败的战斗。 -->
      <LoadErrorCard
        v-else-if="!store.config"
        title="配置加载失败"
        message="关卡数据没能加载，无法进入战斗"
        @retry="retryConfig"
      />
      <view v-else-if="chapterLevels.length === 0" class="card empty-block">
        <text class="empty-glyph">🗺️</text>
        <text class="muted">本章节还没有关卡</text>
        <text class="dim">换一个章节看看，或从下方选择其它章节。</text>
        <view class="r3-empty" aria-live="polite" role="status">
          <view class="r3-empty-slot">AI</view>
          <text class="r3-empty-title">章节数据同步中</text>
          <text class="r3-empty-reason">没有关卡曲线与星数就无法计算推进建议，请稍后重试。</text>
          <text class="r3-empty-action" role="button" @click="r5GoLevel()" tabindex="0" @keydown.enter="r5GoLevel()">去看已解锁关卡 →</text>
        </view>
      </view>
      <!-- 章节选择 -->
      <scroll-view scroll-x class="chapter-scroll" :show-scrollbar="false">
        <view class="chapter-row">
          <view
            v-for="ch in chapters"
            :key="ch.id"
            class="chapter-chip"
            :class="{ active: curChapter === ch.id }"
            @click="switchChapter(ch.id)"
            role="button"
            tabindex="0"
            :aria-label="ch.name + (curChapter === ch.id ? '，当前章节' : '，点击切换')"
            @keydown.enter="switchChapter(ch.id)"
            @keydown.space.prevent="switchChapter(ch.id)"
            :aria-pressed="curChapter === ch.id"
          >
            {{ ch.name }}
            <!-- 第六批 R7 关卡数：切章前就知道这一章有多少关 -->
            <text class="chapter-count">{{ chapterLevelCount(ch.id) }}</text>
            <!-- R69 章节全清标记：切章节前就知道哪些已经打完 -->
            <text v-if="chapterAllCleared(ch.id)" class="chapter-clear-dot">★</text>
          </view>
        </view>
      </scroll-view>

      <!-- 章节星级进度（2026-11-01 新一轮第 52 轮）：
           玩家能一眼看到本章节还差多少星才全清。 -->
      <view v-if="chapterLevels.length" class="star-progress">
        <text class="muted">本章节星级</text>
        <!-- 第六批 R68：星级未到之前不要显示成 0/总，避免误读为「一星没拿」 -->
        <text v-if="!starsLoaded" class="dim">加载中…</text>
        <!-- M1（t231）：失败不能再显示成 0/总（假数据）。 -->
        <text v-else-if="starsLoadError" class="dim" role="button" tabindex="0" @click="refreshStars" @keydown.enter="refreshStars">星数不可用 · 重试 →</text>
        <text v-else class="mono">{{ chapterStars }} / {{ chapterTotal }}</text>
        <view v-if="starsReady" class="chapter-star-track">
          <view
            class="chapter-star-fill"
            :style="{ width: chapterTotal ? (chapterStars / chapterTotal * 100) + '%' : '0%' }"
          />
        </view>
      </view>

      <!-- R8 §1G.1 星级口径：满分/门槛都来自服务端配置，解释按满分百分比给星 -->
      <view v-if="selected && selected.max_score > 0 && selected.star_targets.length" class="card star-rule-card">
        <view class="card-title">星级口径<text class="dim">本关配置</text></view>
        <view class="sr-row"><text class="muted">本关满分</text><text class="mono">{{ selected.max_score }}</text></view>
        <view class="sr-row"><text class="muted">1★门槛</text><text class="mono">{{ selected.star_targets[0] }}（约满分的{{ starOnePct }}%）</text></view>
        <view class="sr-row">
          <text class="mono">难度 {{ selected.difficulty }}‰</text>
          <text class="mono">波次 {{ selected.wave_count }}</text>
          <text class="mono">元素上限 {{ selected.element_cap }}</text>
        </view>
        <text class="sr-note">按本关满分百分比给星；关卡难度仍逐级上升，星级门槛按本关满分缩放，因此不同关卡的绝对分数线会升降，不代表高关更容易。</text>
      </view>

      <!-- G85 本章难度曲线：折线看章内难度爬升 -->
      <view v-if="difficultyCurve.pts.length >= 2" class="card diff-curve-card">
        <view class="card-title">本章难度曲线<text class="dim">机制拐点</text></view>
        <svg class="diff-svg" viewBox="0 0 300 112" aria-label="关卡难度曲线与机制拐点">
          <polyline class="diff-line" :points="difficultyCurve.line" />
          <circle
            v-for="p in difficultyCurve.pts"
            :key="p.id"
            :cx="p.x" :cy="p.y" r="3"
            class="diff-dot"
            :class="{ 'diff-dot-boss': p.boss, 'diff-dot-enemy': p.newEnemy, 'diff-dot-terrain': p.terrain }"
          />
          <circle
            v-for="m in difficultyCurve.milestones"
            :key="'m' + m.id"
            :cx="m.x" :cy="m.y" r="6"
            class="diff-marker"
            :class="m.shape"
          />
        </svg>
        <view class="diff-legend">
          <text class="diff-legend-item"><text class="diff-shape boss">◆</text> 首领</text>
          <text class="diff-legend-item"><text class="diff-shape enemy">▲</text> 本关敌种</text>
          <text class="diff-legend-item"><text class="diff-shape terrain">■</text> 地形</text>
        </view>
        <view v-for="m in difficultyCurve.milestones" :key="'t' + m.id" class="diff-milestone">
          <text class="diff-ms-shape" :class="m.shape">{{ m.glyph }}</text>
          <text class="diff-ms-label">第 {{ m.id }} 关 · {{ m.label }}</text>
          <text class="dim">{{ m.reason }}</text>
        </view>
        <text v-if="!difficultyCurve.milestones.length" class="dim">本章难度平稳上升（无首领/敌种/地形拐点）。</text>
      </view>

      <!-- G129 地形关索引 -->
      <view v-if="terrainIndex.length" class="card">
        <view class="card-title">地形关索引</view>
        <view v-for="t in terrainIndex" :key="t.kind" class="ti-row">
          <text class="dim ti-name">{{ t.name }}</text>
          <text class="ti-ids">第 {{ t.ids.join('、') }} 关<text v-if="t.total > t.ids.length"> 等 {{ t.total }} 关</text></text>
        </view>
      </view>

      <!-- G115 本章体力预算 -->
      <view v-if="starsReady && energyBudget.count > 0" class="card energy-budget">
        <view class="card-title">清章体力预算<text class="dim">剩 {{ energyBudget.count }} 关未通关</text></view>
        <text class="dim">总消耗 {{ energyBudget.cost }} · 通关返还 {{ energyBudget.back }} · 净消耗 {{ energyBudget.net }}</text>
      </view>

      <!-- G111 本章 BOSS 清单 -->
      <view v-if="bossLevels.length" class="card boss-list-card">
        <view class="card-title">本章首领关</view>
        <view v-for="b in bossLevels" :key="b.id" class="bl-row">
          <text class="bl-name">第 {{ b.id }} 关 · {{ b.name }}</text>
          <text class="dim">难度 {{ b.difficulty }}‰</text>
          <text v-if="!starsReady" class="dim">—</text>
          <text v-else-if="b.stars > 0" class="bl-cleared">★{{ b.stars }}</text>
          <text v-else class="dim">未通关</text>
        </view>
      </view>

      <!-- G63 全章节星级总览：整体进度 + 每章完成度，跨章节推进度一眼可见 -->
      <view v-if="starsReady && chapterOverview.length" class="card overview-card r3-data-grid">
        <view class="card-title">
          <text>全局进度</text>
          <text class="mono">{{ allStars }} / {{ allStarCap }} ★</text>
        </view>
        <view v-for="ch in chapterOverview" :key="ch.id" class="overview-row">
          <text class="dim overview-name">{{ ch.name }}</text>
          <view class="overview-track">
            <view class="overview-fill" :style="{ width: ch.pct + '%' }" />
          </view>
          <text class="mono overview-pct">{{ ch.pct }}%</text>
        </view>
      </view>

      <!-- 关卡网格 -->
      <view class="grid">
        <view
          v-for="lv in chapterLevels"
          :key="lv.id"
          class="level-cell polish-surface polish-press"
          :class="{
            locked: lv.id > store.unlockedLevel,
            cleared: starOf(lv.id) > 0,
            current: lv.id === activeLevelId,
            terrain: lv.terrain && lv.terrain.length > 0,
            boss: lv.is_boss,
            'polish-locked': lv.id > store.unlockedLevel,
            'polish-lift-gold': lv.is_boss,
          }"
          @click="enter(lv.id)"
          role="button"
          tabindex="0"
          :aria-label="'第 ' + lv.id + ' 关 ' + lv.name"
          @keydown.enter="enter(lv.id)"
          @keydown.space.prevent="enter(lv.id)"
        >
          <!-- 锁定关（100 轮打磨 R11）：锁图标替代纯暗格 —— 「为什么点不了」不再靠猜 -->
          <Icon v-if="lv.id > store.unlockedLevel" name="lock" :size="36" class="lock-glyph" />
          <text class="level-no">{{ lv.id }}</text>
          <!--
            第六批 R2：把「当前」与「最新」拆成两个概念。

            改前两者都绑在 store.unlockedLevel（最新解锁关）：玩家点第 2 关，
            「当前」仍挂在第 4 关上，页面上方毫无反馈，要往下划才知道选了哪关。
            改后「当前」跟着玩家的选择走（点谁谁亮），「最新」才表示进度。
          -->
          <text
            v-if="lv.id === activeLevelId"
            class="level-badge current-badge"
            :class="{ both: lv.id === store.unlockedLevel }"
          >{{ lv.id === store.unlockedLevel ? '当前·最新' : '当前' }}</text>
          <text v-else-if="lv.id === store.unlockedLevel" class="level-badge latest-badge">最新</text>
          <!-- 第六批 R67：BOSS 与地形可同时存在，此前 v-else-if 只显示其中一个 -->
          <text v-if="lv.id !== activeLevelId && lv.id !== store.unlockedLevel && lv.is_boss" class="level-badge">BOSS</text>
          <text
            v-if="lv.id !== activeLevelId && lv.id !== store.unlockedLevel && lv.terrain && lv.terrain.length > 0"
            class="level-badge terrain"
          >地形</text>
          <!-- R41 「可以打」提示保留在最新关：那是下一个该推进的目标 -->
          <text v-if="lv.id === store.unlockedLevel" class="play-glyph">▶</text>
          <view v-if="starOf(lv.id) > 0" class="stars polish-star">
            <text v-for="i in 3" :key="i" class="star" :class="{ off: i > starOf(lv.id) }">★</text>
          </view>
        </view>
      </view>

      <!-- 当前关卡详情（第六批 R2：id 供点选后自动滚动定位） -->
      <view v-if="selected" id="level-detail" class="card">
        <text class="card-title">第 {{ selected.id }} 关 · {{ selected.name }}</text>
        <!-- R70 详情卡补历史最佳：重打前能看到自己这关的最好成绩 -->
        <view v-if="starOf(selected.id) > 0" class="info-row">
          <text class="muted">历史最佳</text>
          <text class="stars-inline">{{ '★'.repeat(starOf(selected.id)) }}</text>
        </view>
        <view class="info-row"><text class="muted">防线血量</text><text class="mono">{{ selected.base_hp }}</text></view>
        <view class="info-row"><text class="muted">波次</text><text class="mono">{{ selected.wave_count }}</text></view>
        <view class="info-row"><text class="muted">难度系数</text><text class="mono">{{ selected.difficulty }}‰</text></view>
        <view class="info-row">
          <text class="muted">体力消耗</text>
          <text class="mono">{{ energyCostText }}</text>
        </view>
        <view class="info-row"><text class="muted">元素层数上限</text><text class="mono">{{ selected.element_cap }}</text></view>
        <text v-if="store.wallet.tokens?.revive_token" class="dim">开战将自动使用 1 枚复活币，当前持有 {{ store.wallet.tokens.revive_token }} 枚。</text>
        <view v-if="selected.terrain && selected.terrain.length" class="info-row">
          <text class="muted">地形</text>
          <text>{{ selected.terrain.map((t) => terrainName(t.kind)).join('、') }}</text>
        </view>
        <!--
          2026-10-21（P4-4）：地形**机制**。
          `TERRAIN_DESCR` 此前零消费 —— 选关页只显示地形**名字**，
          玩家无从知道油桶/潮汐闸/旋翼/崩塌掩体/蓄能塔分别做什么，
          于是「这关有地形」看起来只是个图标。
        -->
        <view v-for="(t, i) in selected.terrain" :key="i" class="terrain-note">
          <text class="terrain-note-name">{{ terrainName(t.kind) }}</text>
          <text class="terrain-note-descr">{{ terrainDescr(t.kind) }}</text>
        </view>
        <!-- 敌人组成预览（2026-10-31 新一轮第 29 轮） -->
        <!-- 敌人预览拉取失败时如实说明并给重试：此前整块静默消失，
             玩家只会看到「击杀金币预估」莫名不见，分不清「这关没有敌人」与「没拉到」。 -->
        <view v-if="detailWavesError" class="card detail-load-error" role="alert" style="border-color: var(--bad)">
          <text class="muted" style="color: var(--bad)">敌人组成加载失败：击杀金币预估暂不可用</text>
          <view
            class="btn detail-load-error-retry"
            role="button"
            tabindex="0"
            aria-label="重试加载敌人组成"
            @click="loadLevelDetail(selected)"
            @keydown.enter="loadLevelDetail(selected)"
            @keydown.space.prevent="loadLevelDetail(selected)"
          >重试</view>
        </view>
        <view v-else-if="detailWaves.length" class="wave-list">
          <text class="muted" style="display: block; margin-bottom: 4rpx">敌人组成</text>
          <view v-for="(w, wi) in detailWaves" :key="wi" class="wave-row">
            <text class="muted">第 {{ wi + 1 }} 波</text>
            <text v-for="(sp, si) in w.spawns" :key="si" class="wave-spawn">
              {{ enemyName(sp.enemy_id) }} ×{{ sp.count }}<text v-if="enemyThreatTag(sp.enemy_id)" class="threat-tag"> {{ enemyThreatTag(sp.enemy_id) }}</text>
            </text>
          </view>
        </view>
        <!-- 通关掉落预览（2026-11-01 新一轮第 39 轮） -->
        <view v-if="dropPreview" class="drop-preview">
          <text class="muted" style="display: block; margin-bottom: 4rpx">通关掉落</text>
          <view class="info-row"><text class="muted">基础金币</text><text class="mono">{{ dropPreview.base }}</text></view>
          <view class="info-row"><text class="muted">三星金币</text><text class="mono">+{{ dropPreview.starCoin }}</text></view>
          <view v-if="dropPreview.totalEnemies > 0" class="info-row">
            <text class="muted">击杀金币（约 {{ dropPreview.totalEnemies }} 只）</text>
            <text class="mono">+{{ dropPreview.killCoin }}</text>
          </view>
          <view class="info-row"><text class="muted">反应加成（每 10 次反应）</text><text class="mono">+{{ dropPreview.reactionBonus }}</text></view>
          <view v-if="dropPreview.keys > 0" class="info-row">
            <text class="muted">三星钥匙</text><text class="mono">×{{ dropPreview.keys }}</text>
          </view>
          <view v-if="dropPreview.energy > 0" class="info-row">
            <text class="muted">通关返还体力</text><text class="mono">+{{ dropPreview.energy }}</text>
          </view>
        </view>
        <view class="star-targets">
          <text class="muted">星级门槛</text>
          <text v-for="(s, i) in selected.star_targets" :key="i" class="target">
            {{ i + 1 }}★ {{ s }}
          </text>
        </view>
      </view>

      <!--
        开始按钮 sticky 置底（2026-11-17 100 轮打磨 R13）：
        详情卡很长（敌人组成/掉落预览/星级门槛），此前按钮压在页尾，
        选完关要滚过三屏才能点「开始」。吸底后随时可开战；
        不可进入时依旧整钮降透明（btn-disabled 语义不变）。
      -->
      <view
        class="btn btn-primary start-btn"
        :class="{ 'btn-disabled': !canEnter, shake: energyGateShake }"
        @click="startBattle"
        role="button"
        tabindex="0"
        :aria-label="startLabel"
        @keydown.enter="startBattle"
        @keydown.space.prevent="startBattle"
      >
        {{ startLabel }}
      </view>
      <!-- t535 ④：toast 一闪而过，这里常驻一行「差多少」，并配可重复的 shake -->
      <text v-if="energyGateText" class="energy-gate-text" role="status" aria-live="polite">{{ energyGateText }}</text>
      <view v-if="energyGateText && canEnter" class="btn" role="button" tabindex="0" @click="goSupply" @keydown.enter="goSupply" @keydown.space.prevent="goSupply">去商城补充体力 →</view>

      <!-- 连续失败时展示针对性诊断（L-1） -->
      <view v-if="diagnoseInfo" class="card" style="border-color: var(--warn)">
        <text class="card-title">
          <text>卡关诊断</text>
          <text class="tag tag-neutral">置信度 {{ diagnoseInfo.confidence }}%</text>
        </text>
        <text class="diag-title">{{ diagnoseInfo.title }}</text>
        <text class="muted" style="display: block; margin-top: 8rpx">{{ diagnoseInfo.detail }}</text>
        <text v-for="(s, i) in diagnoseInfo.suggestions" :key="i" class="diag-tip">· {{ s }}</text>
      </view>

      <!-- R21：个人卡点教练（近 30 天关卡尝试聚合；辅助诊断不参与结算） -->
      <view class="card r21-level-coach" role="region">
        <text class="card-title">
          <text>个人突破档案</text>
          <text class="tag tag-neutral">近 {{ coachWindowDays }} 天</text>
        </text>
        <text v-if="coachResp" class="muted r21-coach-window">{{ coachResp.window_from }} ~ {{ coachResp.window_to }}</text>

        <view v-if="coachRows.length" class="r21-coach-list">
          <view v-for="row in coachRows" :key="row.level_id" class="r21-coach-row" :data-r21-level="row.level_id">
            <view class="r21-row-head">
              <text class="r21-level-name">第 {{ row.level_id }} 关</text>
              <text v-if="row.stuck" class="r21-stuck-tag">卡点</text>
            </view>
            <view class="r21-row-stats">
              <text>尝试 {{ row.attempts }} 次</text>
              <text>胜 {{ row.wins }} 次</text>
              <text>最好第 {{ row.best_wave }} 波</text>
              <text>平均 {{ r21Wave(row.avg_wave) }} 波</text>
            </view>
            <text class="r21-coach-tip">{{ row.coach.title }}：{{ row.coach.detail }}</text>
          </view>
        </view>
        <view v-else class="r21-coach-empty">{{ coachResp ? '近 30 天无关卡尝试记录' : '个人突破档案暂不可用' }}</view>
        <!-- 教练拉取失败时补重试入口：此前只有「暂不可用」一句话，玩家无从恢复。 -->
        <view v-if="coachLoadError" class="r21-coach-retry">
          <view
            class="btn"
            role="button"
            tabindex="0"
            aria-label="重试加载个人突破档案"
            @click="loadCoach()"
            @keydown.enter="loadCoach()"
            @keydown.space.prevent="loadCoach()"
          >重新加载 →</view>
        </view>

        <view v-if="coachRows.length" class="r21-ai-note" role="note">
          <text class="r21-ai-title">AI · 卡点教练</text>
          <text class="r21-ai-conclusion">{{ coachConclusion }}</text>
          <text class="r21-ai-basis">依据：近 30 天的挑战次数、胜场与最高波次。连续失利 2 次会标记为卡点。</text>
          <text class="r21-coach-cta" role="button" tabindex="0" @click="goCoachLevel" @keydown.enter="goCoachLevel" @keydown.space.prevent="goCoachLevel">查看该关详情 →</text>
        </view>
        <text class="r21-honesty-note">仅作辅助诊断，不参与结算，不会影响得分、星级或掉落。</text>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, nextTick } from 'vue'
import {onLoad, onShow} from '@dcloudio/uni-app'
import { useGameStore } from '@/store/game'
import { unlockSfx } from '@/audio/sfx'
import * as api from '@/api/client'
import Icon from '@/components/Icon.vue'
import LoadErrorCard from '@/components/LoadErrorCard.vue'
import { TERRAIN_NAME, TERRAIN_DESCR } from '@/game/terrain'
import type { EnemyDef, LevelSummary, TerrainKind, Wave } from '@/game/types'
import { energyGateFeedback } from './energyGateFeed'

const store = useGameStore()

/**
 * 地形机制说明（2026-10-21 P4-4）。
 *
 * `TERRAIN_DESCR` 是引擎侧的地形说明表，此前**没有任何 UI 消费**。
 * 未知地形回退成「（无机制说明）」而不是空串 ——
 * 空串会让那一行看起来像没内容，而不是像「我不知道」。
 */
function terrainDescr(kind: TerrainKind): string {
  return TERRAIN_DESCR[kind] ?? '（无机制说明）'
}

const curChapter = ref(1)
const selectedId = ref(0)
const stars = ref<Record<number, number>>({})
/** 星级是否已经拉过一次（避免 onLoad + onShow 各拉一次）。 */
const starsLoaded = ref(false)
/** M1（t231）：星级拉取失败要显示「不可用」，不能伪装成 0 星。 */
const starsLoadError = ref(false)
const starsReady = computed(() => starsLoaded.value && !starsLoadError.value)
/** 开始战斗的导航在途锁：双击只进一个战斗页，避免叠加实例重复扣体力。 */
const battleNavigating = ref(false)
const diagnoseInfo = ref<any>(null)

/** R21 个人卡点教练（近 30 天关卡聚合；辅助诊断，权威看 replay_hash）。 */
const coachResp = ref<api.LevelCoachResp | null>(null)
/** 教练接口拉取失败：与「真的没有尝试记录」区分，并给重试入口。 */
const coachLoadError = ref(false)
const coachWindowDays = computed(() => coachResp.value?.window_days ?? 30)
const coachRows = computed<api.LevelCoachItem[]>(() => {
  const items = coachResp.value?.items
  if (!Array.isArray(items)) return []
  return [...items].sort((a, b) => b.attempts - a.attempts)
})
function r21Wave(v: unknown): string {
  const n = typeof v === 'number' ? v : Number(v)
  return Number.isFinite(n) ? n.toFixed(1) : '0.0'
}
const coachConclusion = computed(() => {
  const top = coachRows.value[0]
  if (!top) return '近30天暂无足够记录生成教练建议。'
  return `近30天第 ${top.level_id} 关尝试 ${top.attempts} 次、胜 ${top.wins} 次、最好到第 ${top.best_wave} 波。`
})
function goCoachLevel() {
  const top = coachRows.value[0]
  if (!top) return
  // 只在本页内切到目标关卡，不新造路由；权威状态仍由服务端裁定
  const lv = store.levelMap.get(top.level_id)
  if (!lv) return uni.showToast({ title: '该关卡暂不可用', icon: 'none' })
  curChapter.value = lv.chapter
  enter(lv.id)
}

const chapters = computed(() => store.config?.chapters ?? [])

const chapterLevels = computed<LevelSummary[]>(() => {
  const all = store.config?.levels ?? []
  return all.filter((l) => l.chapter === curChapter.value)
})

/**
 * 章节星级进度（2026-11-01 新一轮第 52 轮）。
 * 星级以服务端 level_stars 为准（starOf 读取 stars.value），
 * 汇总当前章节已获星星与理论上限（关卡数 × 3）。
 */
const chapterStars = computed(() =>
  chapterLevels.value.reduce((sum, lv) => sum + (starOf(lv.id) ?? 0), 0),
)
const chapterTotal = computed(() => chapterLevels.value.length * 3)

/* -------------------------------------------------------------------------- */
/* G85 本章难度曲线（第七批）                                                   */
/* 各关 difficulty 折线，直观看到章内难度爬升与陡增点。数据来自 chapterLevels。     */
/* -------------------------------------------------------------------------- */
/** G111 本章 BOSS 关清单：这些是要专门配装的硬骨头，清单化后不用逐格找。 */
/** G129 地形关索引：按地形类型列出哪些关有它 —— 想练/避开某地形时一次找全。 */
const terrainIndex = computed(() => {
  // 同一关可能配置多个同类地形（如第 59 关有两个 charge_tower），
  // 索引问的是「哪些关有这种地形」而不是「有几块地形」，所以按关卡号去重。
  const m = new Map<string, Set<number>>()
  for (const l of store.config?.levels ?? []) {
    for (const t of l.terrain ?? []) {
      let ids = m.get(t.kind)
      if (!ids) {
        ids = new Set<number>()
        m.set(t.kind, ids)
      }
      ids.add(l.id)
    }
  }
  return [...m.entries()]
    .map(([kind, idSet]) => {
      const ids = [...idSet].sort((a, b) => a - b)
      return { kind, name: terrainName(kind), ids: ids.slice(0, 12), total: ids.length }
    })
    .sort((a, b) => b.total - a.total)
})

/** G115 本章通关体力预算：未通关关卡总消耗 / 通关返还 / 净消耗。 */
const energyBudget = computed(() => {
  const undone = chapterLevels.value.filter((l) => starOf(l.id) === 0)
  const cost = undone.reduce((s, l) => s + (l.energy_cost ?? 0), 0)
  const back = (store.config?.drop_rates?.energy_on_win ?? 0) * undone.length
  return { count: undone.length, cost, back, net: cost - back }
})

const bossLevels = computed(() =>
  chapterLevels.value
    .filter((l) => l.is_boss)
    .map((l) => ({ id: l.id, name: l.name, difficulty: l.difficulty, stars: starOf(l.id) })),
)

/** R8 §1G.1：1★ 门槛占本关满分的百分比只用于解释，不参与任何星级判定。 */
const starOnePct = computed(() => {
  const lv = selected.value
  if (!lv || !lv.max_score || !lv.star_targets.length) return 0
  return Math.round(lv.star_targets[0] / lv.max_score * 100)
})

const difficultyCurve = computed(() => {
  const list = chapterLevels.value
  const max = Math.max(1, ...list.map((l) => l.difficulty ?? 0))
  const min = Math.min(...list.map((l) => l.difficulty ?? 0), max)
  const span = Math.max(1, max - min)
  // /config 不下发每关 waves；detailWaves 只属于当前选中关，不能伪造成整章每关的"首现敌种"。
  // 只在当前关标注它真实的敌种（去重）， label 写"本关敌种"而非"首现"，避免假洞察。
  const currentId = selected.value?.id ?? activeLevelId.value
  const pts = list.map((l, i) => {
    const x = list.length <= 1 ? 150 : (i / (list.length - 1)) * 300
    const y = 80 - ((l.difficulty ?? 0) - min) / span * 64
    const enemyIds = l.id === currentId
      ? [...new Set((detailWaves.value ?? []).flatMap((w) => w.spawns ?? []).map((sp) => sp.enemy_id))]
      : []
    return {
      id: l.id, x, y,
      diff: l.difficulty ?? 0,
      boss: !!l.is_boss,
      terrain: (l.terrain ?? []).length > 0,
      newEnemy: enemyIds.length > 0,
      enemyIds,
    }
  })
  const milestones = pts.flatMap((p, i) => {
    const out: { id: number; x: number; y: number; label: string; reason: string; shape: string; glyph: string }[] = []
    if (p.boss) out.push({ id: p.id, x: p.x, y: p.y, label: '首领关', reason: '首领血量与技能机制改变打法', shape: 'boss', glyph: '◆' })
    for (const eid of p.enemyIds) {
      const e = enemyDefMap.value.get(eid)
      if (!e) continue
      const threat = enemyThreatTag(eid).replace(/[][]/g, '') || '新机制'
      out.push({ id: p.id, x: p.x, y: p.y, label: `本关敌种 ${e.name}`, reason: `${threat} · 调整对空/远程/清场手段`, shape: 'enemy', glyph: '▲' })
    }
    const lv = list[i]
    for (const t of lv?.terrain ?? []) {
      out.push({ id: p.id, x: p.x, y: p.y, label: `地形变化 ${terrainName(t.kind)}`, reason: terrainDescr(t.kind), shape: 'terrain', glyph: '■' })
    }
    return out
  })
  return { pts, milestones, line: pts.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ') }
})

/* -------------------------------------------------------------------------- */
/* G63 全章节星级总览（第七批）                                                 */
/* 此前只有「本章」进度；这里汇总全部关卡的已获星/总星，并给每章一个完成度，      */
/* 玩家一眼看到整体推进度与各章差距。数据来自 stars + config.levels/chapters。   */
/* -------------------------------------------------------------------------- */
const allStars = computed(() => (store.config?.levels ?? []).reduce((s, lv) => s + (starOf(lv.id) ?? 0), 0))
const allStarCap = computed(() => (store.config?.levels ?? []).length * 3)
const chapterOverview = computed(() =>
  chapters.value.map((ch) => {
    const lv = (store.config?.levels ?? []).filter((l) => l.chapter === ch.id)
    const got = lv.reduce((s, l) => s + (starOf(l.id) ?? 0), 0)
    const cap = lv.length * 3
    return { id: ch.id, name: ch.name, got, cap, pct: cap ? Math.round(got / cap * 100) : 0 }
  }),
)

// 选关页只读元数据（章节/名称/难度/体力/星级/地形），**不需要 waves** ——
// 所以这里用摘要类型就够，不必为此把完整关卡拉回来。
const selected = computed<LevelSummary | null>(() => {
  if (selectedId.value) return store.levelMap.get(selectedId.value) ?? null
  return chapterLevels.value.find((l) => l.id === store.unlockedLevel) ?? null
})

/**
 * 第六批 R2：玩家正在查看的关卡 id。
 *
 * 未显式点选时回落到最新解锁关（保持进入页面的初始行为不变）；
 * 点选后就是被点中的那关 ——「当前」徽章与呼吸描边都跟着它走。
 * 「最新」仍然由 store.unlockedLevel 单独表达，两者不再混淆。
 */
const activeLevelId = computed(() => selected.value?.id ?? chapterLevels.value[0]?.id ?? store.unlockedLevel)

/** R5：按章内难度最大爬升点给出推进建议，输入全部来自当前存档。 */
const r5AiStage = computed(() => {
  const pts = difficultyCurve.value.pts
  const ms = difficultyCurve.value.milestones
  const ahead = ms.filter((m) => m.id >= activeLevelId.value)
  const next = ahead[0] ?? ms[0]
  const nextBoss = bossLevels.value.find((b) => b.id > activeLevelId.value) ?? bossLevels.value[0]
  const fallback = pts.find((p) => p.id >= activeLevelId.value) ?? pts[0]
  const target = next?.id ?? nextBoss?.id ?? fallback?.id ?? activeLevelId.value
  const unlocked = target <= store.unlockedLevel
  const conclusion = next
    ? `第 ${target} 关是机制拐点：${next.label}（${next.reason}）。难度爬升来自机制变化，不能只看分数斜率。`
    : nextBoss
      ? `第 ${target} 关是首领关（难度 ${nextBoss.difficulty}‰），需要针对机制配装。`
      : pts.length
        ? '本章难度平稳上升，没有首领/新敌种/地形拐点；按当前节奏推进即可。'
        : '关卡配置未下发，暂时无法判断机制节奏。'
  return {
    visible: pts.length > 0,
    target,
    conclusion,
    ctaText: unlocked ? `直达第 ${target} 关 →` : '先去装备页补强 →',
    unlocked,
  }
})
function r5GoLevel(): void {
  const r = r5AiStage.value
  if (!chapterLevels.value.length) {
    const latest = store.levelMap.get(store.unlockedLevel)
    if (!latest) return void retryConfig()
    curChapter.value = latest.chapter
    enter(latest.id)
    return
  }
  if (!r.unlocked) {
    uni.navigateTo({ url: '/pages/equipment/equipment' })
    return
  }
  enter(r.target)
}

const canEnter = computed(() => !!selected.value && selected.value.id <= store.unlockedLevel)

/**
 * 敌人组成预览（2026-10-31 新一轮第 29 轮）。
 *
 * 选关页此前只显示血量/波次/难度/地形/星级门槛 —— 玩家不知道这关
 * 会遇到什么敌人（飞行/精英/Boss 等），「这关为什么难」只能进战斗
 * 试错。`/levels/:id` 本就返回完整波次，这里按需拉取并展示每波敌人。
 */
const detailWaves = ref<Wave[]>([])
/** 敌人组成拉取失败（与「这关没敌人」区分，并给重试）。 */
const detailWavesError = ref(false)

const enemyNameMap = computed(() => {
  const m = new Map<number, string>()
  for (const e of store.config?.enemies ?? []) m.set(e.id, e.name)
  return m
})

function enemyName(id: number): string {
  return enemyNameMap.value.get(id) ?? `#${id}`
}

/**
 * R8 敌人辨识度：波次预览只写名字时，玩家看不出「浮空囊」要对空、
 * 「潜地者」需要范围清场。服务端配置本就带 fly_height / burrow /
 * attack_range / is_boss，直接标出来，不必进战斗试错。
 */
const enemyDefMap = computed(() => {
  const m = new Map<number, EnemyDef>()
  for (const e of store.config?.enemies ?? []) m.set(e.id, e)
  return m
})

function enemyThreatTag(id: number): string {
  const e = enemyDefMap.value.get(id)
  if (!e) return ''
  if (e.is_boss) return '[首领]'
  if (e.fly_height > 0) return '[飞行]'
  if (e.burrow) return '[潜地]'
  if (e.attack_range > 0) return '[远程]'
  return ''
}

// 第 69 轮：切关竞态守卫。快速点选关卡时，先发请求可能晚到；
// 没有序号守卫时旧关的 waves 会覆盖新关预览（「击杀金币（约 N 只）」显示成上一关）。
// 与 battles.vue 的 listReqSeq / signin.vue 的 loadSeq 同一策略。
let detailReqSeq = 0
/**
 * 当前关的敌人组成（`/levels/:id` 的完整波次）。
 *
 * 失败时置 `detailWavesError`：详情卡会显示「加载失败 + 重试」，
 * 而不是静默消失 —— 玩家此前只看到「击杀金币预估」莫名不见，
 * 分不清「这关没有敌人」与「没拉到数据」。
 */
async function loadLevelDetail(lv: LevelSummary | null): Promise<void> {
  const seq = ++detailReqSeq
  detailWaves.value = []
  detailWavesError.value = false
  if (!lv) return
  try {
    const detail = await api.fetchLevel(lv.id)
    if (seq !== detailReqSeq) return
    detailWaves.value = detail.waves ?? []
  } catch {
    // 敌人预览是辅助信息，拉取失败不阻塞选关，但必须可解释、可重试。
    if (seq !== detailReqSeq) return
    detailWaves.value = []
    detailWavesError.value = true
  }
}
watch(selected, (lv) => {
  void loadLevelDetail(lv)
}, { immediate: true })

/**
 * 体力消耗文案（2026-10-21 P4-6）。
 *
 * 此前只显示 `energy_cost`（如 6），而**通关会返还 5 点** ——
 * 于是玩家看到「消耗 6」，实际净消耗是 1。
 * 「看到的数」与「实际付出的数」不是一回事，这正是本项目反复修的那类缺陷。
 *
 * 现在两个数都给：失败全损、通关返还。
 */
const energyCostText = computed(() => {
  const cost = selected.value?.energy_cost ?? 0
  const back = store.config?.drop_rates?.energy_on_win ?? 0
  if (back <= 0) return String(cost)
  const net = cost - back
  return net > 0 ? `${cost}（通关净消耗 ${net}）` : `${cost}（通关不扣体力）`
})

/**
 * 通关掉落预览（2026-11-01 新一轮第 39 轮）。
 *
 * `/config` 的 `drop_rates` 从第一天就下发，但只有 `energy_on_win`
 * 被体力消耗文案消费 —— 玩家进关前看不到这关能拿多少金币/钥匙，
 * 「打这关值不值」只能打完看结算。
 *
 * 这里汇总成收益预览：基础金币 + 三星金币（3 颗星）+ 击杀金币预估
 * （按敌人组成求和，实际以战斗表现为准，所以标「约」）+ 反应加成
 * （每 10 次反应）+ 三星钥匙 + 通关返还体力。
 * `detailWaves` 拉取失败时击杀预估自动隐藏，其余规则照常展示。
 */
const dropPreview = computed(() => {
  const d = store.config?.drop_rates
  if (!d) return null
  const totalEnemies = detailWaves.value.reduce(
    (sum, w) => sum + w.spawns.reduce((s, sp) => s + sp.count, 0),
    0,
  )
  return {
    base: d.coin_base,
    starCoin: d.coin_per_star * 3,
    killCoin: d.coin_per_kill * totalEnemies,
    totalEnemies,
    reactionBonus: d.reaction_bonus,
    keys: d.keys_on_three_star,
    energy: d.energy_on_win,
  }
})

const startLabel = computed(() => {
  if (!selected.value) return '未选择关卡'
  if (selected.value.id > store.unlockedLevel) return `第 ${selected.value.id} 关未解锁`
  if (store.wallet.energy < selected.value.energy_cost) return '体力不足'
  return `开始战斗（消耗 ${selected.value.energy_cost} 体力）`
})

/**
 * t535 ④ 体力门禁的可见反馈。
 *
 * 此前体力不足只弹一次 toast（瞬间消失），按钮本身纹丝不动 —— 连点没反应、
 * 也不知道差多少。这里给出常驻文案（数字来自真实钱包/关卡配置）和一个
 * 可重复触发的 shake 类；纯计算放在 energyGateFeed.ts 里单独测试。
 */
const energyGateText = computed(() => {
  const cost = selected.value?.energy_cost ?? 0
  return energyGateFeedback(cost, store.wallet.energy).text
})
const energyGateShake = ref(false)
let energyShakeTimer: ReturnType<typeof setTimeout> | null = null
function triggerEnergyShake() {
  // 先摘再挂：连点时同名类不会重放 CSS 动画，必须在下一拍重新挂上。
  energyGateShake.value = false
  if (energyShakeTimer) clearTimeout(energyShakeTimer)
  void nextTick(() => {
    energyGateShake.value = true
  })
  energyShakeTimer = setTimeout(() => {
    energyGateShake.value = false
    energyShakeTimer = null
  }, 500)
}

/** 第六批 R7 章节关卡数（内容元数据，只读）。 */
function chapterLevelCount(id: number): number {
  return (store.config?.levels ?? []).filter((l) => l.chapter === id).length
}

/** R69 本章所有关卡是否都已拿到星。 */
function chapterAllCleared(id: number): boolean {
  const levels = (store.config?.levels ?? []).filter((l) => l.chapter === id)
  return levels.length > 0 && levels.every((l) => starOf(l.id) > 0)
}

function starOf(id: number): number {
  return starsReady.value ? stars.value[id] ?? 0 : 0
}

function terrainName(kind: string): string {
  return TERRAIN_NAME[kind as TerrainKind] ?? kind
}

function switchChapter(id: number) {
  curChapter.value = id
  selectedId.value = chapterLevels.value.some((level) => level.id === store.unlockedLevel) ? 0 : chapterLevels.value[0]?.id ?? 0
  diagnoseInfo.value = null
}

function enter(id: number) {
  selectedId.value = id
  diagnoseInfo.value = null
  // 第六批 R2：点关卡后立刻把详情卡滚进视野 —— 此前只有下方详情卡在变，
  // 玩家不往下划就以为「点了没反应」。等 DOM 更新（当前徽章/详情都就位）后再滚。
  void nextTick(() => {
    uni.pageScrollTo({ selector: '#level-detail', duration: 250 })
  })
}

function goSupply() {
  uni.navigateTo({ url: '/subPackages/extra/pages/shop/shop', fail: () => uni.showToast({ title: '商城打开失败，请重试', icon: 'none' }) })
}

function startBattle() {
  // 导航在途锁（synchronous）：双击 / 连点只进一个战斗页。
  // navigateTo 是同步的，两个 battle.vue 实例会各自 onLoad→api.startBattle，
  // 服务端扣两次体力；这里在第一击就锁住，第二击直接返回。
  if (battleNavigating.value) return
  // t535 ④：体力不足必须给出可见反馈，而不是静默。toast 一闪而过，
  // 所以再配按钮抖动（可重复）与按钮旁常驻的差额文案。
  if (selected.value && store.wallet.energy < (selected.value.energy_cost ?? 0)) {
    uni.showToast({ title: '体力不足', icon: 'none' })
    triggerEnergyShake()
    void store.refreshWallet()
    return
  }
  if (!canEnter.value || !selected.value) {
    return
  }
  battleNavigating.value = true
  // 解锁音频（2026-10-23）。这里是一次真实的用户手势，且是进入战斗前的
  // **最后一个手势** —— 在这里解锁，进战斗后第一发子弹就有声音，
  // 不必等玩家去碰战斗页的屏幕。
  unlockSfx()
  // t654：导航在途锁必须在失败/异常时也复位，否则一次 navigateTo 失败
  // 会让锁永久停在 true（onShow 只在页面真正显示时触发），玩家再点被挡死。
  // fail/complete 都是异步回调：同步双击的第二次 tap 发生在回调之前，
  // 仍被锁挡住 —— 「双击只导航一次」的成功路径语义不变。
  const resetNavLock = () => { battleNavigating.value = false }
  const navFailed = () => {
    resetNavLock()
    uni.showToast({ title: '战斗页打开失败，请重试', icon: 'none' })
  }
  try {
    uni.navigateTo({
      url: `/pages/battle/battle?level=${selected.value.id}`,
      fail: navFailed,
      complete: resetNavLock,
    })
  } catch {
    // navigateTo 同步抛错（参数异常 / mock 抛错）同样复位，避免锁残留。
    navFailed()
  }
}

/**
 * 刷新星级（2026-10-21 P6-3）。
 *
 * 此前星级**只在 onLoad 拉一次** —— 于是打完一局返回选关页，
 * 刚拿到的星星**不亮**（要退出重进才更新）。
 * 玩家看到的是「我明明通关了，但没给星」。
 */
let starsSeq = 0
async function refreshStars(): Promise<void> {
  const seq = ++starsSeq
  try {
    const r = await api.fetchMyStars()
    if (seq !== starsSeq) return
    stars.value = r.stars ?? {}
    starsLoadError.value = false
  } catch {
    // M1（t231）：失败信息要上屏（星数不可用 + 重试），不能静默显示 0 星。
    if (seq === starsSeq) starsLoadError.value = true
  } finally {
    if (seq === starsSeq) starsLoaded.value = true
  }
}

/** M1（t231）：配置缺失时给一条真正的重试路径，而不是把玩家送去必然失败的战斗。 */
async function retryConfig(): Promise<void> {
  try {
    await store.loadConfig()
  } catch (e) {
    uni.showToast({ title: (e as Error)?.message || '配置加载失败', icon: 'none' })
  }
}

/** 诊断与个人教练：首屏 onLoad 与从战斗返回 onShow 共用，避免返回后读数陈旧。 */
let diagnosisSeq = 0
async function refreshDiagnosisAndCoach(): Promise<void> {
  const seq = ++diagnosisSeq
  const target = selected.value?.id ?? store.unlockedLevel
  try {
    const d = await api.diagnose(target)
    if (seq !== diagnosisSeq) return
    diagnoseInfo.value = target === (selected.value?.id ?? store.unlockedLevel) && d && d.stuck && d.stage !== 'unclear' ? d : null
  } catch {
    if (seq !== diagnosisSeq) return
    /* 诊断不可用不阻塞选关；清掉上一次的卡关诊断，避免误导 */
    diagnoseInfo.value = null
  }
  try {
    const coach = await api.fetchMyLevelCoach(30)
    if (seq === diagnosisSeq) coachResp.value = coach
    coachLoadError.value = false
  } catch {
    if (seq !== diagnosisSeq) return
    coachResp.value = null
    coachLoadError.value = true
  }
}

/** 教练接口失败后的重试：只重拉教练，不动卡关诊断。 */
function loadCoach(): void {
  void (async () => {
    try {
      const coach = await api.fetchMyLevelCoach(30)
      coachResp.value = coach
      coachLoadError.value = false
    } catch {
      coachLoadError.value = true
    }
  })()
}

/** 从战斗页返回时刷新星级与诊断/教练。 */
// 首屏 onLoad 完成前 onShow 可能先触发（uni-app 生命周期顺序与测试均如此），
// 用 initialLoadDone 而非 starsLoaded（refreshStars 首行就置位）挡首屏重复请求。
let initialLoadDone = false
onShow(() => {
  // 从战斗页返回：本次导航在途结束，允许再次进入。
  battleNavigating.value = false
  // ⚠️ onLoad 也会拉一次 —— 两者都跑就是**两次请求**，
  // 而且 onShow 那次不 await，可能在令牌就绪前发出 → 401 被静默吞掉。
  // 这里用 `starsLoaded` 挡住重复拉取。
  if (starsLoaded.value && initialLoadDone) {
    void refreshStars()
    void refreshDiagnosisAndCoach()
  }
})

onLoad(async (query) => {
  if (!store.loggedIn) await store.login()
  const lv = Number(query?.level ?? 0)
  const target = store.levelMap.get(lv > 0 ? lv : store.unlockedLevel)
  if (target) curChapter.value = target.chapter
  selectedId.value = lv > 0 ? lv : 0
  // 星级以服务端的 level_stars（历史 GREATEST）为准：
  // 不拉这份数据，stars.value 永远空，starOf() 恒为 0，
  // 「已通关」与星级行在选关页永远不亮。
  await refreshStars()
  // 卡关诊断：失败次数由**服务端**算（2026-10-21 P2-7）。
  //
  // 此前这里传的是硬编码的 2，于是**每个人**第一次进关都能看到
  // 「卡关诊断」卡片 —— 一张对所有人说同一句话的卡片。
  // 现在只认服务端给的 `stuck`（连续失败 >= 2）。
  // R21 个人卡点教练（辅助诊断，失败只走空态，不阻塞选关）
  await refreshDiagnosisAndCoach()
  initialLoadDone = true
})

onMounted(() => {
  if (!store.loggedIn) store.login()
})
</script>

<style scoped>
.chapter-scroll {
  white-space: nowrap;
  margin-bottom: 20rpx;
  /* 章节 chips 吸顶：切章不必滚回页首 */
  position: sticky;
  top: 0;
  z-index: 5;
  padding: 12rpx 0;
  background: linear-gradient(180deg, var(--bg) 82%, rgba(7, 10, 16, 0));
}

/* 基线 h5-03：章节 chip 超出 560rpx 视口后被直接裁掉（「母巢核…」不可点）。
   改为横向滚动条：所有章节仍一屏可见入口，滚动即可触达最后的 chip。 */
.chapter-row {
  display: flex;
  flex-direction: row;
  gap: 12rpx;
  overflow-x: auto;
  -webkit-overflow-scrolling: touch;
  scrollbar-width: none;
  padding-bottom: 6rpx;
}

.chapter-row::-webkit-scrollbar {
  display: none;
}

.chapter-chip {
  flex: 0 0 auto;
  padding: 12rpx 26rpx;
  border-radius: 999rpx;
  background: var(--panel);
  border: 1rpx solid var(--border-soft);
  font-size: 24rpx;
  color: var(--muted);
  white-space: nowrap;
}

.chapter-chip.active {
  background: rgba(255, 107, 53, 0.16);
  border-color: var(--fire);
  color: var(--fire);
}

/* 第六批 R7 章节关卡数 */
.chapter-count {
  margin-left: 8rpx;
  font-size: 20rpx;
  color: var(--muted);
}

/* R69 章节全清星标 */
.chapter-clear-dot {
  margin-left: 8rpx;
  font-size: 20rpx;
  color: var(--warn);
}

/* G129 地形关索引 */
.ti-row { display: flex; flex-direction: row; gap: 12rpx; padding: 8rpx 0; border-bottom: 1rpx solid var(--border-soft); }
.ti-name { width: 140rpx; flex-shrink: 0; }
.ti-ids { flex: 1; font-size: 22rpx; color: var(--text-2); }

/* G111 本章 BOSS 清单 */
.bl-row { display: flex; flex-direction: row; align-items: center; gap: 12rpx; padding: 8rpx 0; border-bottom: 1rpx solid var(--border-soft); }
.bl-name { flex: 1; font-size: 24rpx; }
.bl-cleared { color: var(--warn); font-weight: 600; }

/* G85 本章难度曲线 */
/* R8 §1G.1 星级口径说明卡 */
.sr-row { display: flex; flex-direction: row; align-items: center; gap: 14rpx; padding: 6rpx 0; font-size: 23rpx; }
.sr-note { display: block; margin-top: 8rpx; font-size: 21rpx; line-height: 1.5; color: var(--text-2); }

.diff-svg { width: 100%; height: 184rpx; overflow: visible; }
.diff-line { fill: none; stroke: var(--fire); stroke-width: 2; stroke-linejoin: round; }
.diff-dot { fill: var(--warn); }
.diff-dot-boss { fill: var(--fire); }
.diff-dot-enemy { fill: var(--ice); }
.diff-dot-terrain { fill: var(--corrosion); }
.diff-marker { fill: none; stroke-width: 2; }
.diff-marker.boss { stroke: var(--fire); }
.diff-marker.enemy { stroke: var(--ice); }
.diff-marker.terrain { stroke: var(--corrosion); }
.diff-legend { display: flex; flex-direction: row; flex-wrap: wrap; gap: 18rpx; margin-top: 6rpx; font-size: 20rpx; color: var(--text-2); }
.diff-shape.boss { color: var(--fire); }
.diff-shape.enemy { color: var(--ice); }
.diff-shape.terrain { color: var(--corrosion); }
.diff-milestone { display: flex; flex-direction: row; align-items: baseline; gap: 10rpx; padding: 6rpx 0; border-bottom: 1rpx solid var(--border-soft); font-size: 21rpx; }
.diff-ms-shape { font-size: 22rpx; }
.diff-ms-shape.boss { color: var(--fire); }
.diff-ms-shape.enemy { color: var(--ice); }
.diff-ms-shape.terrain { color: var(--corrosion); }
.diff-ms-label { flex-shrink: 0; }

/* G63 全章节星级总览 */
.overview-card .card-title .mono { color: var(--warn); }
.overview-row { display: flex; flex-direction: row; align-items: center; gap: 12rpx; margin: 8rpx 0; }
.overview-name { width: 140rpx; flex-shrink: 0; }
.overview-track { flex: 1; height: 10rpx; background: var(--panel-3); border-radius: 999rpx; overflow: hidden; }
.overview-fill { height: 100%; background: var(--warn); border-radius: 999rpx; }
.overview-pct { width: 72rpx; text-align: right; font-size: 22rpx; color: var(--warn); }

/* 章节星级进度（2026-11-01 新一轮第 52 轮） */
.star-progress {
  display: flex;
  flex-direction: row;
  justify-content: space-between;
  align-items: center;
  padding: 12rpx 20rpx;
  margin-bottom: 20rpx;
  border-radius: 12rpx;
  background: var(--panel);
  border: 1rpx solid var(--border);
  font-size: 26rpx;
}

.star-progress .mono {
  color: var(--warn);
  font-weight: 600;
}

/* R54 章节星级进度条：数字之外给一条可扫读的进度 */
.star-progress {
  flex-wrap: wrap;
  row-gap: 10rpx;
}

.chapter-star-track {
  width: 100%;
  height: 10rpx;
  border-radius: 999rpx;
  background: var(--panel-3);
  overflow: hidden;
}

.chapter-star-fill {
  height: 100%;
  border-radius: 999rpx;
  background: var(--warn);
  transition: width 0.3s ease-out;
  /* R91 星级进度条淡入光泽，强化「接近全清」的正反馈 */
  box-shadow: 0 0 8rpx rgba(255, 211, 61, 0.4);
}

.grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 16rpx;
  margin-bottom: 20rpx;
}

.level-cell {
  height: 150rpx;
  border-radius: var(--radius);
  background: var(--panel);
  border: 1rpx solid var(--border-soft);
  box-shadow: var(--shadow-1);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  position: relative;
}

.level-cell.locked {
  opacity: 0.5;
  box-shadow: none;
}

/* 锁定关锁图标（100 轮打磨 R11）：盖在暗格中央，编号让位 */
.lock-glyph {
  color: var(--muted);
  margin-bottom: 2rpx;
}

/* 当前关（100 轮打磨 R12）：品牌色描边 + 呼吸光晕 —— 「下一步打哪」一眼可见 */
.level-cell.current {
  border-color: var(--fire);
  animation: current-glow 1.6s ease-in-out infinite;
}

@keyframes current-glow {
  0%, 100% { box-shadow: 0 0 0 rgba(255, 107, 53, 0); }
  50%      { box-shadow: 0 0 18rpx rgba(255, 107, 53, 0.4); }
}

.level-badge.current-badge {
  color: var(--fire);
  font-weight: 600;
}

/* 第六批 R2：最新关（进度）用亮蓝，与「当前」（玩家选择，橙）区分 */
.level-badge.latest-badge {
  color: #58a6ff;
  font-weight: 600;
}

.level-badge.current-badge.both {
  font-size: 20rpx;
}

/* R41 当前关播放键：呼吸提醒「这关可打」 */
.play-glyph {
  position: absolute;
  left: 10rpx;
  bottom: 8rpx;
  font-size: 20rpx;
  color: var(--fire);
  animation: play-pulse 1.6s ease-in-out infinite;
}

@keyframes play-pulse {
  0%, 100% { opacity: 0.45; transform: scale(0.9); }
  50% { opacity: 1; transform: scale(1.1); }
}

.level-cell.cleared {
  border-color: rgba(126, 231, 135, 0.4);
}

/* 开始按钮吸底（100 轮打磨 R13）：详情卡再长也随时可开战 */
.start-btn {
  position: sticky;
  bottom: calc(16rpx + env(safe-area-inset-bottom));
  z-index: 15;
}

/* t535 ④：体力不足时给按钮一个可重复的抖动 + 常驻差额文案 */
.start-btn.shake {
  animation: energy-shake 0.5s ease;
}

@keyframes energy-shake {
  0%, 100% { transform: translateX(0); }
  20% { transform: translateX(-10rpx); }
  40% { transform: translateX(10rpx); }
  60% { transform: translateX(-6rpx); }
  80% { transform: translateX(6rpx); }
}

.energy-gate-text {
  display: block;
  text-align: center;
  font-size: 22rpx;
  color: var(--warn);
  margin: 8rpx 0 16rpx;
  padding: 0 24rpx;
}

@media (prefers-reduced-motion: reduce) {
  .start-btn.shake { animation: none; }
}

.level-cell.terrain {
  border-color: rgba(201, 167, 255, 0.4);
}

.level-cell.boss {
  border-color: var(--fire);
  background: linear-gradient(160deg, #2a1a1f, #161b22);
}

.level-no {
  font-size: 36rpx;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.level-badge {
  position: absolute;
  top: 6rpx;
  right: 8rpx;
  font-size: 22rpx;
  color: var(--fire);
}

.level-badge.terrain {
  left: 8rpx;
  right: auto;
  color: var(--kinetic);
}

.stars {
  display: flex;
  flex-direction: row;
  margin-top: 4rpx;
}

.star {
  font-size: 20rpx;
  color: var(--warn);
}

.star.off {
  color: var(--border);
}

.info-row {
  display: flex;
  flex-direction: row;
  justify-content: space-between;
  padding: 8rpx 0;
  font-size: 26rpx;
}

/* R70 历史最佳星数 */
.stars-inline {
  color: var(--warn);
  letter-spacing: 4rpx;
}
/* 地形机制说明（2026-10-21 P4-4）：只显示名字不够，玩家要知道它做什么 */
.terrain-note {
  display: flex;
  flex-direction: row;
  gap: 12rpx;
  padding: 8rpx 0 8rpx 8rpx;
  border-left: 4rpx solid rgba(88, 166, 255, 0.5);
}
.terrain-note-name {
  flex-shrink: 0;
  font-size: 24rpx;
  color: #58a6ff;
}
.terrain-note-descr {
  flex: 1;
  font-size: 24rpx;
  color: var(--muted);
  line-height: 1.5;
}

/* 敌人组成预览（2026-10-31 新一轮第 29 轮） */
.wave-list {
  margin-top: 8rpx;
}
/* 敌人预览拉取失败：与真空态区分，重试入口与其它按钮同宽。 */
.detail-load-error {
  margin-top: 8rpx;
}
.detail-load-error .btn {
  margin-top: 8rpx;
  font-size: 24rpx;
}
.wave-row {
  display: flex;
  flex-direction: row;
  flex-wrap: wrap;
  gap: 8rpx 16rpx;
  padding: 4rpx 0;
  font-size: 24rpx;
}
.wave-spawn {
  color: var(--muted);
}
.threat-tag {
  color: var(--fire);
  font-size: 22rpx;
}

/* 通关掉落预览（2026-11-01 新一轮第 39 轮） */
.drop-preview {
  margin-top: 8rpx;
  padding-top: 8rpx;
  border-top: 1rpx dashed var(--border);
}

.star-targets {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 20rpx;
  margin-top: 12rpx;
  padding-top: 12rpx;
  border-top: 1rpx solid var(--border);
}

.target {
  font-size: 22rpx;
  color: var(--warn);
}

.diag-title {
  font-size: 28rpx;
  font-weight: 600;
  color: var(--warn);
}

.diag-tip {
  font-size: 22rpx;
  color: var(--muted);
  line-height: 1.7;
  display: block;
  margin-top: 6rpx;
}

/* t13 / F-10-1：选关首屏作战简报 —— 用明度差与元素光代替又一层细描边 */
.stage-hero {
  position: relative;
  margin-bottom: 20rpx;
  padding: 22rpx 24rpx 20rpx;
  border-radius: 20rpx;
  border: 1rpx solid var(--border-soft);
  background: linear-gradient(116deg, rgba(255, 107, 53, 0.10), var(--panel) 44%, rgba(88, 166, 255, 0.08));
  box-shadow: 0 10rpx 30rpx rgba(0, 0, 0, 0.32), inset 0 1rpx 0 rgba(255, 255, 255, 0.06);
  overflow: hidden;
  animation: stage-hero-in var(--motion-base) var(--motion-ease) both;
}

.stage-hero::before {
  content: "";
  position: absolute;
  inset: 0;
  background-image: linear-gradient(rgba(255, 255, 255, 0.022) 1rpx, transparent 1rpx),
    linear-gradient(90deg, rgba(255, 255, 255, 0.022) 1rpx, transparent 1rpx);
  background-size: 48rpx 48rpx;
  pointer-events: none;
}

.stage-hero-head,
.stage-hero-body,
.stage-hero-cta {
  position: relative;
}

.stage-hero-head {
  display: flex;
  flex-direction: row;
  align-items: baseline;
  justify-content: space-between;
  gap: 12rpx;
}

.stage-hero-eyebrow {
  font-size: 20rpx;
  letter-spacing: 2rpx;
  color: var(--muted);
}

.stage-hero-chapter {
  font-size: 26rpx;
  font-weight: 700;
  color: var(--text);
}

.stage-hero-body {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 24rpx;
  margin-top: 14rpx;
}

.stage-hero-level {
  flex: 0 0 150rpx;
  display: flex;
  flex-direction: column;
  align-items: center;
}

.stage-hero-num {
  font-size: 72rpx;
  line-height: 1;
  font-weight: 700;
  color: var(--fire);
  text-shadow: 0 0 18rpx rgba(255, 107, 53, 0.35);
}

.stage-hero-cap {
  margin-top: 4rpx;
  font-size: 20rpx;
  color: var(--text-2);
}

.stage-hero-meter {
  flex: 1;
  min-width: 0;
}

.stage-hero-meter-head {
  display: flex;
  flex-direction: row;
  justify-content: space-between;
  font-size: 22rpx;
}

.stage-hero-track {
  height: 14rpx;
  margin-top: 10rpx;
  border-radius: 999rpx;
  background: var(--panel-3);
  overflow: hidden;
}

.stage-hero-meter-fill {
  height: 100%;
  border-radius: 999rpx;
  background: linear-gradient(90deg, var(--fire), var(--ice), var(--lightning), var(--corrosion), var(--kinetic));
  box-shadow: 0 0 12rpx rgba(255, 107, 53, 0.35);
  transition: width var(--motion-slow) ease-out;
}

.stage-hero-rail {
  display: flex;
  flex-direction: row;
  gap: 14rpx;
  margin-top: 10rpx;
  font-size: 20rpx;
}

.sh-fire { color: var(--fire); }
.sh-ice { color: var(--ice); }
.sh-lightning { color: var(--lightning); }
.sh-corrosion { color: var(--corrosion); }
.sh-kinetic { color: var(--kinetic); }

.stage-hero-cta {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 88rpx;
  margin-top: 16rpx;
  border-radius: 12rpx;
  background: var(--accent-grad);
  font-size: 26rpx;
  font-weight: 700;
  color: var(--text);
}

/* 五元素分色只做小面积描边/色条，编号仍是主要辨识线索 */
.grid .level-cell:nth-child(5n+1) { --cell-accent: var(--fire); }
.grid .level-cell:nth-child(5n+2) { --cell-accent: var(--ice); }
.grid .level-cell:nth-child(5n+3) { --cell-accent: var(--lightning); }
.grid .level-cell:nth-child(5n+4) { --cell-accent: var(--corrosion); }
.grid .level-cell:nth-child(5n+5) { --cell-accent: var(--kinetic); }

.grid .level-cell::before {
  content: "";
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 5rpx;
  border-radius: var(--radius) 0 0 var(--radius);
  background: var(--cell-accent, var(--border));
  opacity: 0.8;
}

.grid .level-cell.current {
  border-color: var(--cell-accent, var(--fire));
}

@keyframes stage-hero-in {
  from { opacity: 0; transform: translateY(12rpx); }
  to { opacity: 1; transform: translateY(0); }
}

@media (prefers-reduced-motion: reduce) {
  .stage-hero { animation: none; }
  .level-cell.current,
  .play-glyph { animation: none; }
}

/* R21 个人卡点教练 */
.r21-level-coach { border-left: 6rpx solid var(--accent, var(--border)); }
.r21-coach-window { display: block; margin-top: 6rpx; }
.r21-coach-list { margin-top: 12rpx; }
.r21-coach-row { padding: 12rpx 0; border-bottom: 1rpx solid var(--border); }
.r21-row-head { display: flex; align-items: center; gap: 10rpx; }
.r21-level-name { font-weight: 600; }
.r21-stuck-tag { color: var(--warn); font-size: 22rpx; }
.r21-row-stats { display: flex; flex-wrap: wrap; gap: 12rpx; margin-top: 6rpx; font-size: 24rpx; color: var(--text-2); }
.r21-coach-tip { display: block; margin-top: 6rpx; color: var(--text-2); }
.r21-coach-empty { margin-top: 12rpx; color: var(--text-2); }
.r21-coach-retry { margin-top: 8rpx; }
.r21-coach-retry .btn { font-size: 24rpx; }
.r21-ai-note { margin-top: 14rpx; padding: 12rpx; background: rgba(88,166,255,.08); border-radius: var(--radius); }
.r21-ai-title { display: block; font-weight: 600; color: var(--accent, var(--text-2)); }
.r21-ai-conclusion { display: block; margin-top: 6rpx; }
.r21-ai-basis { display: block; margin-top: 6rpx; font-size: 22rpx; color: var(--text-2); }
.r21-coach-cta { display: inline-block; margin-top: 10rpx; color: var(--accent, var(--text-2)); }
.r21-honesty-note { display: block; margin-top: 10rpx; font-size: 22rpx; color: var(--text-2); }
</style>
