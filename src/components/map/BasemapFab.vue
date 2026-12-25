<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue'
import { Layers, Map as MapIcon } from 'lucide-vue-next'
import { useSourceStore } from '@/stores/sourceStore'
import { getThumbnail } from '@/lib/thumbnail'

/**
 * 画布右下角的底图切换控件（手机地图 App 风格）：
 * 默认展开——当前底图的真实瓦片缩略图作封面，叠加「底图」小标与底图名，点按打开底图选择器；
 * 地图被滚轮缩放或拖动时（MapCanvas 的 `interact`）自动收成一个 40×40 的缩略图小控件，点按再展开。
 */
const emit = defineEmits<{ (e: 'open'): void }>()

const sources = useSourceStore()
const expanded = ref(true)
const thumb = ref<string | null>(null)
let alive = true
let seq = 0

function collapse(): void {
  expanded.value = false
}

function onClick(): void {
  if (!expanded.value) {
    expanded.value = true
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
  <button type="button" :class="['basemap-fab', !expanded && 'basemap-fab-collapsed']"
    :title="expanded ? `切换底图 · 当前：${sources.active?.name ?? '—'}` : '展开底图控件'"
    :aria-label="expanded ? '切换底图' : '展开底图控件'" :aria-expanded="expanded" @click="onClick">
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
