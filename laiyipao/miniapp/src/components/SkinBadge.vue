<template>
  <view class="skin-badge pct-badge" :style="{ color: tint }" role="img" :aria-label="name + '徽章'">
    <DefIcon :name="element ? 'elem:' + element : 'enemy:boss'" :size="44" />
  </view>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { ELEMENT_COLOR } from '@/game/elements'
import { skinElement } from '@/utils/skinElement'
import DefIcon from './DefIcon.vue'

const props = defineProps<{ name: string; passive: string }>()
const element = computed(() => skinElement[props.passive])
const tint = computed(() => element.value ? ELEMENT_COLOR[element.value] : 'var(--warn)')
</script>

<style scoped>
.skin-badge {
  display: flex;
  align-items: center;
  justify-content: center;
  flex: none;
  box-sizing: border-box;
  width: 72rpx;
  height: 72rpx;
  border: 2rpx solid var(--pct-border-control);
  border-radius: var(--pct-radius-md);
  background: var(--pct-surface);
  box-shadow: inset 0 -4rpx currentColor;
}
</style>
