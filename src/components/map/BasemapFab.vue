<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue'
import { Layers, Map as MapIcon } from 'lucide-vue-next'
import { useSourceStore } from '@/stores/sourceStore'
import { getThumbnail } from '@/lib/thumbnail'

/**
 * 画布右下角的底图切换控件（手机地图 App 风格）：
 * 用当前底图的真实瓦片缩略图作封面，叠加「底图」小标与底图名，点按打开底图选择器。
 */
const emit = defineEmits<{ (e: 'open'): void }>()

const sources = useSourceStore()
const thumb = ref<string | null>(null)
let alive = true
let seq = 0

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
</script>

<template>
  <button type="button" class="basemap-fab" :title="`切换底图 · 当前：${sources.active?.name ?? '—'}`"
    aria-label="切换底图" @click="emit('open')">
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
