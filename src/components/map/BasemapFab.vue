<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Layers, Map as MapIcon } from 'lucide-vue-next'
import { useSourceStore } from '@/stores/sourceStore'
import { getThumbnail } from '@/lib/thumbnail'

/**
 * 画布右下角的底图切换控件（手机地图 App 风格）：
 * 默认展开——当前底图的真实瓦片缩略图作封面，叠加「底图」小标与底图名，点击打开底图选择器；
 * 地图被滚轮缩放或拖动时（MapCanvas 的 `interact`）自动收成一个 40×40 的缩略图小控件，
 * 鼠标悬停（或触屏点按/键盘激活）时临时展开回完整卡片，移开后重新收起；展开态点击才打开底图选择器。
 */
const emit = defineEmits<{ (e: 'open'): void }>()

const sources = useSourceStore()
// expanded = 交互前的常驻展开；peek = 鼠标悬停等临时展开（仅对收起的控件生效）
const expanded = ref(true)
const peek = ref(false)
const isOpen = computed(() => expanded.value || peek.value)
const thumb = ref<string | null>(null)
let alive = true
let seq = 0

function collapse(): void {
  expanded.value = false
  peek.value = false
}

function onClick(): void {
  if (!isOpen.value) {
    // 无 hover 的场景（触屏 / 键盘）：第一次点按先展开，再点才打开选择器
    peek.value = true
    return
  }
  emit('open')
}

watch(() => sources.activeId, async (id) => {
  const mine = ++seq
  thumb.value = null
  if (!id) return
  const url = await getThumbnail(id)
  if (!alive || mine !== seq) return
  thumb.value = url
}, { immediate: true })

onBeforeUnmount(() => {
  alive = false
})

defineExpose({ collapse })
</script>

<template>
  <button type="button" :class="['basemap-fab', !isOpen && 'basemap-fab-collapsed']"
    :title="isOpen ? `切换底图 · 当前：${sources.active?.name ?? '—'}` : '悬停展开底图控件'"
    :aria-label="isOpen ? '切换底图' : '悬停展开底图控件'" :aria-expanded="isOpen"
    @mouseenter="peek = true" @mouseleave="peek = false" @click="onClick">
    <img v-if="thumb" :src="thumb" alt="" class="basemap-fab-thumb" draggable="false" />
    <span v-else class="basemap-fab-fallback">
      <MapIcon class="size-6" />
    </span>
    <span class="basemap-fab-scrim" />
    <span class="basemap-fab-label">
      <span class="basemap-fab-kicker"><Layers class="size-2.5" /> 底图</span>
      <span class="basemap-fab-name">{{ sources.active?.name ?? '选择底图' }}</span>
    </span>
  </button>
</template>
