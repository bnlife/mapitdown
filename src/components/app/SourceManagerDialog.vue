<script setup lang="ts">
import { computed, ref } from 'vue'
import { Trash2, HardDrive, CircleHelp } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { Dialog, DialogContent, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { ScrollArea } from '@/components/ui/scroll-area'
import { useSourceStore } from '@/stores/sourceStore'
import { clearThumbnailCache } from '@/lib/thumbnail'
import { toast } from 'vue-sonner'
import { formatBytes } from '@/lib/utils'
import type { TileSource, SourceKind } from '@/types'

const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{ (e: 'update:open', v: boolean): void }>()

const sources = useSourceStore()
const isOpen = computed({
  get: () => props.open,
  set: (v: boolean) => emit('update:open', v),
})

const form = ref({ name: '', template: '', attribution: '', kind: 'basemap' as SourceKind })
const customTileSize = ref(false)
const customSources = computed(() => sources.sources.filter((s) => !s.builtin))
const statsText = computed(() => `${formatBytes(sources.stats.bytes)} · ${sources.stats.files} 张瓦片`)

async function addSource() {
  const t = form.value.template.trim()
  if (!form.value.name.trim() || !t) {
    toast.warning('请填写名称与 URL 模板')
    return
  }
  if (!t.includes('{z}')) {
    toast.warning('URL 模板必须包含 {z} 占位符')
    return
  }
  const src: TileSource = {
    id: `src-${Date.now()}`,
    name: form.value.name.trim(),
    template: t,
    attribution: form.value.attribution.trim(),
    tile_size: customTileSize.value ? 512 : 256,
    min_zoom: 0,
    max_zoom: 19,
    kind: form.value.kind,
    category: form.value.kind === 'overlay' ? '参考' : '其他',
    opacity: 1,
    builtin: false,
  }
  try {
    await sources.add(src)
    toast.success('图源已添加')
    form.value = { name: '', template: '', attribution: '', kind: 'basemap' }
    customTileSize.value = false
  } catch (e) {
    toast.error(`添加失败: ${e}`)
  }
}

async function remove(id: string) {
  try {
    await sources.remove(id)
    clearThumbnailCache()
    toast.success('已删除')
  } catch (e) {
    toast.error(`删除失败: ${e}`)
  }
}

async function clearCache() {
  await sources.clearCache()
  clearThumbnailCache()
  toast.success('瓦片缓存已清空')
}
</script>

<template>
  <Dialog v-model:open="isOpen">
    <DialogContent class="flex max-h-[86vh] flex-col gap-3 p-4 sm:max-w-[520px]">
      <div class="pr-8">
        <DialogTitle class="text-sm font-medium">管理图源</DialogTitle>
        <DialogDescription class="text-xs text-muted-foreground">
          内置预设不可删除；自定义图源会写进本机配置，随工程一起保留。
        </DialogDescription>
      </div>

      <ScrollArea class="max-h-[62vh] pr-1">
        <div class="flex flex-col gap-4">
          <div>
            <div class="panel-label mb-1.5">自定义图源 · {{ customSources.length }}</div>
            <div v-if="!customSources.length" class="text-xs text-muted-foreground">暂无</div>
            <div v-for="s in customSources" :key="s.id"
              class="flex items-center gap-2 rounded-md border border-border px-2 py-1.5 text-xs">
              <span class="min-w-0 flex-1 truncate">{{ s.name }}</span>
              <span class="shrink-0 text-muted-foreground">{{ s.kind === 'overlay' ? '叠加层' : '底图' }}</span>
              <Button variant="ghost" size="icon" class="size-6 shrink-0" title="删除" @click="remove(s.id)">
                <Trash2 class="size-3" />
              </Button>
            </div>
          </div>

          <div class="flex flex-col gap-2 border-t border-border pt-3">
            <div class="text-sm font-medium">添加自定义图源</div>
            <Label class="panel-label">名称</Label>
            <Input v-model="form.name" placeholder="如 Google Earth / OSM" size="sm" />
            <Label class="panel-label">URL 模板（含 {z} {x} {y}）</Label>
            <Input v-model="form.template" placeholder="https://.../{z}/{x}/{y}.png" size="sm" />
            <Label class="panel-label">署名（可选）</Label>
            <Input v-model="form.attribution" placeholder="© 服务商" size="sm" />
            <Label class="panel-label">类型</Label>
            <div class="flex items-center gap-1">
              <Button :variant="form.kind === 'basemap' ? 'active' : 'ghost'" size="default"
                @click="form.kind = 'basemap'">底图</Button>
              <Button :variant="form.kind === 'overlay' ? 'active' : 'ghost'" size="default"
                @click="form.kind = 'overlay'">叠加层</Button>
            </div>
            <div class="flex items-center justify-between">
              <Label class="panel-label">512px 瓦片</Label>
              <Switch v-model="customTileSize" />
            </div>
            <p class="text-xs text-muted-foreground">
              ArcGIS 服务常用 {'{z}/{y}/{x}'} 顺序，标准 XYZ 用 {'{z}/{x}/{y}'}，模板写什么顺序就按什么顺序取。
            </p>
            <Button size="default" @click="addSource">添加并保存</Button>
          </div>
        </div>
      </ScrollArea>

      <div class="flex items-center justify-between border-t pt-2">
        <div class="flex items-center gap-1 text-xs text-muted-foreground">
          <HardDrive class="size-3.5" /> {{ statsText }}
          <Tooltip>
            <TooltipTrigger as-child>
              <Button variant="ghost" size="icon" class="size-6" aria-label="缓存机制说明">
                <CircleHelp class="size-3.5" />
              </Button>
            </TooltipTrigger>
            <TooltipContent side="top">
              瓦片按图源分目录缓存，命中缓存不再请求源站；源站失败时回退旧缓存。
            </TooltipContent>
          </Tooltip>
        </div>
        <Button variant="ghost" size="default" class="h-6 text-xs" @click="clearCache">清空缓存</Button>
      </div>
    </DialogContent>
  </Dialog>
</template>
