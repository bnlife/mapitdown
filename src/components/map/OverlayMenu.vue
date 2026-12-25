<script setup lang="ts">
import { ref, watch } from 'vue'
import { Layers3, Check, Plus, ChevronDown } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuTrigger, DropdownMenuContent, DropdownMenuItem,
  DropdownMenuLabel, DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu'
import { useSourceStore } from '@/stores/sourceStore'
import { useOverlayStore } from '@/stores/overlayStore'
import { getThumbnail } from '@/lib/thumbnail'
import { toast } from 'vue-sonner'

const props = withDefaults(defineProps<{
  /** 触发按钮文字；图层面板用「叠加层」，顶栏折叠态同样用「叠加层」但带计数 */
  label?: string
  /** 显示成「叠加层 (已选/总数)」下拉触发按钮 */
  count?: boolean
  buttonClass?: string
}>(), {
  label: '叠加层',
  count: false,
  buttonClass: 'overlay-add-btn',
})

const sources = useSourceStore()
const overlays = useOverlayStore()
const open = ref(false)
const thumbs = ref<Record<string, string>>({})

watch(open, async (v) => {
  if (!v) return
  for (const s of sources.overlayCatalog) {
    if (thumbs.value[s.id]) continue
    const url = await getThumbnail(s.id)
    if (url) thumbs.value = { ...thumbs.value, [s.id]: url }
  }
})

/** 阻止菜单关闭，方便连续勾选多个叠加层。 */
function toggle(s: (typeof sources.overlayCatalog)[number], e: Event) {
  e.preventDefault()
  const on = overlays.toggleSource(s)
  toast.success(on ? `已叠加「${s.name}」` : `已移除「${s.name}」`, {
    description: on ? '在图层列表里调整顺序与透明度' : undefined,
  })
}
</script>

<template>
  <DropdownMenu v-model:open="open">
    <DropdownMenuTrigger as-child>
      <Button variant="secondary" size="default" :class="props.buttonClass">
        <Layers3 v-if="props.count" class="size-3.5" />
        <Plus v-else class="size-3.5" />
        <span class="whitespace-nowrap">
          {{ props.label }}<template v-if="props.count"> ({{ overlays.overlays.length }}/{{ sources.overlayCatalog.length }})</template>
        </span>
        <ChevronDown v-if="props.count" class="size-3" />
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="start" class="w-64">
      <DropdownMenuLabel class="flex items-center gap-2 text-xs font-medium">
        <Layers3 class="size-3.5" /> 透明瓦片叠加层 · 可勾多个
      </DropdownMenuLabel>
      <DropdownMenuSeparator />
      <DropdownMenuItem v-for="s in sources.overlayCatalog" :key="s.id"
        class="gap-2" @select="(e: Event) => toggle(s, e)">
        <span class="overlay-thumb">
          <img v-if="thumbs[s.id]" :src="thumbs[s.id]" :alt="s.name" class="h-full w-full object-cover" />
        </span>
        <span class="min-w-0 flex-1 truncate">{{ s.name }}</span>
        <span class="shrink-0 text-[10px] tabular-nums text-muted-foreground">z{{ s.max_zoom }}</span>
        <Check v-if="overlays.hasSource(s.id)" class="size-3.5 shrink-0 text-primary" />
        <span v-else class="size-3.5 shrink-0" />
      </DropdownMenuItem>
      <DropdownMenuSeparator />
      <div class="px-2 py-1 text-[11px] text-muted-foreground">
        {{ overlays.overlays.length }} / {{ sources.overlayCatalog.length }} 已叠加 · 进统一图层栈
      </div>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
