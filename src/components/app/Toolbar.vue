<script setup lang="ts">
import { ref } from 'vue'
import type { Component } from 'vue'
import {
  Ruler, AreaChart, ChevronDown, FolderOpen, Save, Upload,
  FileImage, FileJson, Database, Moon, Sun, Maximize2,
  CircleDot, Spline, Pentagon, ListTodo, Pencil, Eraser, Layers,
} from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu, DropdownMenuTrigger, DropdownMenuContent,
  DropdownMenuItem, DropdownMenuSeparator,
} from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import SourceManagerDialog from '@/components/app/SourceManagerDialog.vue'
import TasksDialog from '@/components/app/TasksDialog.vue'
import OverlayChips from '@/components/app/OverlayChips.vue'
import BuiltinMenu from '@/components/app/BuiltinMenu.vue'
import { useToolStore } from '@/stores/toolStore'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import { useTaskStore } from '@/stores/taskStore'
import { buildProjectPayload } from '@/stores/taskStore'
import { open, save } from '@tauri-apps/plugin-dialog'
import { projectBridge } from '@/bridge/project'
import { log } from '@/bridge/log'
import { toast } from 'vue-sonner'
import type { ToolMode } from '@/types'

const props = defineProps<{ sidebarOpen?: boolean }>()

const emit = defineEmits<{
  (e: 'export-png'): void
  (e: 'toggle-sidebar'): void
}>()

const tool = useToolStore()
const layers = useLayerStore()
const project = useProjectStore()
const tasks = useTaskStore()
const managerOpen = ref(false)
const tasksOpen = ref(false)

/** 几何工具（图标化，悬停出文字）：手绘（数位板/鼠标拖拽）右侧紧挨橡皮擦，再排逐点点击的点/线/面。 */
const modes: { mode: ToolMode; label: string; icon: Component }[] = [
  { mode: 'freehand', label: '手绘', icon: Pencil },
  { mode: 'erase', label: '橡皮擦', icon: Eraser },
  { mode: 'point', label: '画点', icon: CircleDot },
  { mode: 'line', label: '画线', icon: Spline },
  { mode: 'polygon', label: '画面', icon: Pentagon },
]
function modeTip(m: ToolMode): string {
  if (m === 'freehand') return tool.mode === 'freehand' ? '退出手绘（H）' : '手绘（H）'
  if (m === 'erase') return tool.mode === 'erase' ? '退出橡皮擦（E）' : '橡皮擦（E）'
  const hit = modes.find((x) => x.mode === m)
  return hit ? hit.label : m
}
/** 再点一次当前工具即回到浏览，配合 Esc 作为退出绘制的入口。 */
function toggleMode(m: ToolMode) {
  tool.setMode(tool.mode === m ? 'pan' : m)
}

/** 量测与几何工具同样平铺成两个直选按钮（不再用下拉小 ▾），再点当前项退回浏览。 */
const measures: { mode: 'measure-line' | 'measure-polygon'; label: string; icon: Component }[] = [
  { mode: 'measure-line', label: '测距', icon: Ruler },
  { mode: 'measure-polygon', label: '测面积', icon: AreaChart },
]
function toggleMeasure(mode: 'measure-line' | 'measure-polygon') {
  tool.setMode(tool.mode === mode ? 'pan' : mode)
}
function measureTip(m: 'measure-line' | 'measure-polygon'): string {
  if (m === 'measure-line') return tool.mode === 'measure-line' ? '退出测距' : '测距'
  return tool.mode === 'measure-polygon' ? '退出测面积' : '测面积'
}

async function doImport() {
  try {
    const picked = await open({
      multiple: true,
      filters: [{ name: '地理数据', extensions: ['geojson', 'json', 'csv', 'tsv'] }],
    })
    if (!picked) return
    const paths = Array.isArray(picked) ? picked : [picked]
    const r = await layers.importFiles(paths)
    if (r.failures.length) {
      toast.warning(`导入完成，${r.failures.length} 个文件失败`, { description: r.failures.join('；') })
    } else {
      toast.success(`已导入 ${r.succeeded} 个图层`)
    }
    project.markDirty()
  } catch (e) {
    toast.error(`导入失败: ${e}`)
    await log('error', `FE::toolbar | import failed: ${e}`)
  }
}

/** 另存一份 .maploom.json 工程副本；当前任务仍走自动保存，不改动任务状态。 */
async function doSaveCopy() {
  try {
    const path = await save({
      filters: [{ name: 'Maploom 工程', extensions: ['maploom.json', 'json'] }],
      defaultPath: `${project.name}.maploom.json`,
    })
    if (!path) return
    await projectBridge.save(path, buildProjectPayload())
    toast.success('已另存工程副本')
  } catch (e) {
    toast.error(`保存失败: ${e}`)
  }
}

/** 打开 .maploom.json 作为新任务导入（v1 由后端自动升级），不覆盖当前任务。 */
async function doImportProject() {
  try {
    const path = await open({ filters: [{ name: 'Maploom 工程', extensions: ['maploom.json', 'json'] }] })
    if (!path) return
    const meta = await tasks.importProject(path)
    toast.success(`已导入任务「${meta.name}」`)
  } catch (e) {
    toast.error(`导入失败: ${e}`)
  }
}

async function doExportGeojson() {
  try {
    const fc = layers.mergedCollection()
    if (fc.features.length === 0) {
      toast.warning('没有可导出的要素')
      return
    }
    const path = await save({ filters: [{ name: 'GeoJSON', extensions: ['geojson'] }], defaultPath: 'export.geojson' })
    if (!path) return
    await projectBridge.exportGeojson(path, fc)
    toast.success(`已导出 ${fc.features.length} 个要素`)
  } catch (e) {
    toast.error(`导出失败: ${e}`)
  }
}
</script>

<template>
  <div class="flex h-11 shrink-0 items-center gap-2 border-b bg-card px-3">
    <!-- 文件菜单占据顶栏最左位（原任务按钮位）；任务管理收进菜单里，顶栏不再显示会随保存状态抖动的任务名 -->
    <DropdownMenu>
      <DropdownMenuTrigger as-child>
        <Button variant="ghost" size="default" class="topbar-file-btn shrink-0" title="文件与导出">
          文件 <ChevronDown class="size-3 text-muted-foreground" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" class="w-48">
        <DropdownMenuItem @select="() => { tasksOpen = true }">
          <ListTodo class="size-4" /> 管理任务
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem @select="() => doImportProject()">
          <FolderOpen class="size-4" /> 导入工程文件
        </DropdownMenuItem>
        <DropdownMenuItem @select="() => doSaveCopy()">
          <Save class="size-4" /> 另存工程副本
        </DropdownMenuItem>
        <DropdownMenuItem @select="() => doImport()">
          <Upload class="size-4" /> 导入本地数据
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem @select="() => emit('export-png')">
          <FileImage class="size-4" /> 导出 PNG
        </DropdownMenuItem>
        <DropdownMenuItem @select="() => doExportGeojson()">
          <FileJson class="size-4" /> 导出 GeoJSON
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem @select="() => { managerOpen = true }">
          <Database class="size-4" /> 管理图源
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem @select="() => tool.toggleFocus()">
          <Maximize2 class="size-4" /> {{ tool.focusMode ? '退出专注模式' : '专注模式' }}
        </DropdownMenuItem>
        <DropdownMenuItem @select="() => tool.toggleDark()">
          <Sun v-if="tool.darkMode" class="size-4" />
          <Moon v-else class="size-4" />
          {{ tool.darkMode ? '切换亮色' : '切换暗色' }}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>

    <div class="segmented ml-1 shrink-0">
      <Tooltip v-for="m in modes" :key="m.mode">
        <TooltipTrigger as-child>
          <Button variant="ghost" size="icon"
            :class="['segmented-item', tool.mode === m.mode && 'segmented-item-active']"
            :aria-label="m.label" :aria-pressed="tool.mode === m.mode" @click="toggleMode(m.mode)">
            <component :is="m.icon" class="size-4" />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="bottom">{{ modeTip(m.mode) }}</TooltipContent>
      </Tooltip>
    </div>

    <div class="segmented shrink-0">
      <Tooltip v-for="m in measures" :key="m.mode">
        <TooltipTrigger as-child>
          <Button variant="ghost" size="icon"
            :class="['segmented-item', tool.mode === m.mode && 'segmented-item-active']"
            :aria-label="m.label" :aria-pressed="tool.mode === m.mode" @click="toggleMeasure(m.mode)">
            <component :is="m.icon" class="size-4" />
          </Button>
        </TooltipTrigger>
        <TooltipContent side="bottom">{{ measureTip(m.mode) }}</TooltipContent>
      </Tooltip>
    </div>

    <OverlayChips class="min-w-0" />
    <BuiltinMenu />

    <Tooltip>
      <TooltipTrigger as-child>
        <Button variant="ghost" size="default"
          :class="['topbar-layers-btn ml-auto shrink-0', props.sidebarOpen && 'topbar-layers-btn-active']"
          :aria-pressed="props.sidebarOpen" @click="emit('toggle-sidebar')">
          <Layers class="size-4" /> 图层
        </Button>
      </TooltipTrigger>
      <TooltipContent side="bottom">{{ props.sidebarOpen ? '收起图层' : '展开图层' }}</TooltipContent>
    </Tooltip>

    <SourceManagerDialog v-model:open="managerOpen" />
    <TasksDialog v-model:open="tasksOpen" />
  </div>
</template>
