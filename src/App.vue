<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Toaster, toast } from 'vue-sonner'
import { save } from '@tauri-apps/plugin-dialog'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Layers, ListTodo, X, Minimize2 } from 'lucide-vue-next'
import { projectBridge } from '@/bridge/project'
import { log } from '@/bridge/log'
import { TooltipProvider } from '@/components/ui/tooltip'
import { Button } from '@/components/ui/button'
import Toolbar from '@/components/app/Toolbar.vue'
import StatusBar from '@/components/app/StatusBar.vue'
import TasksPanel from '@/components/app/TasksPanel.vue'
import BasemapPicker from '@/components/map/BasemapPicker.vue'
import BasemapFab from '@/components/map/BasemapFab.vue'
import MapCanvas from '@/components/map/MapCanvas.vue'
import LayersPanel from '@/components/map/LayersPanel.vue'
import StylePanel from '@/components/map/StylePanel.vue'
import { useToolStore } from '@/stores/toolStore'
import { useProjectStore } from '@/stores/projectStore'
import { useTaskStore } from '@/stores/taskStore'

type PanelKey = 'layers' | 'styles'

const tool = useToolStore()
const project = useProjectStore()
const tasks = useTaskStore()
/** 默认收起侧栏，画布占满；点角落「任务」「图层」或进入绘制模式时再展开。 */
const sidebarOpen = ref(false)
const panelTab = ref<PanelKey>('layers')
const basemapOpen = ref(false)
const canvas = ref<InstanceType<typeof MapCanvas> | null>(null)

let stopDirtyWatch: (() => void) | undefined
let unlistenClose: (() => void) | undefined

function openSidebar(tab?: PanelKey) {
  if (tab) panelTab.value = tab
  sidebarOpen.value = true
}

function selectPanel(v: PanelKey) {
  if (sidebarOpen.value && panelTab.value === v) {
    sidebarOpen.value = false
    return
  }
  panelTab.value = v
  sidebarOpen.value = true
}

async function exportPng() {
  const dataUrl = canvas.value?.exportPng()
  if (!dataUrl) {
    toast.error('画布尚未就绪')
    return
  }
  try {
    const path = await save({ filters: [{ name: 'PNG 图片', extensions: ['png'] }], defaultPath: 'map.png' })
    if (!path) return
    await projectBridge.exportPng(path, dataUrl)
    toast.success('PNG 已导出')
  } catch (e) {
    toast.error(`导出失败: ${e}`)
  }
}

function fitBbox(bbox: [number, number, number, number]) {
  canvas.value?.fitBbox(bbox)
}

function flushOnLeave() {
  void tasks.flush()
}

function onVisibility() {
  if (document.visibilityState === 'hidden') flushOnLeave()
}

watch(() => tool.mode, (m) => {
  // 量测不需要图层面板，不自动展开侧栏，把画布留给测量
  if (m !== 'pan' && !tool.isMeasure && !tool.focusMode) openSidebar('layers')
})

onMounted(async () => {
  // 文档内容变化 → 任务防抖自动保存（具体防抖在 taskStore）
  stopDirtyWatch = watch(() => project.dirty, (d) => {
    if (d) tasks.scheduleSave()
  })
  window.addEventListener('blur', flushOnLeave)
  document.addEventListener('visibilitychange', onVisibility)
  // 关窗前落盘：handler 完成后 API 才会销毁窗口
  try {
    unlistenClose = await getCurrentWindow().onCloseRequested(async () => {
      await tasks.flush()
    })
  } catch (e) {
    await log('warn', `FE::app | close hook failed: ${e}`)
  }
})

onBeforeUnmount(() => {
  stopDirtyWatch?.()
  unlistenClose?.()
  window.removeEventListener('blur', flushOnLeave)
  document.removeEventListener('visibilitychange', onVisibility)
})
</script>

<template>
  <TooltipProvider>
    <Toaster position="bottom-center" rich-colors />
    <div class="flex h-screen w-screen overflow-hidden bg-muted text-foreground">
      <div class="flex min-w-0 flex-1 flex-col">
        <Toolbar v-if="!tool.focusMode" @export-png="exportPng" @open-tasks="openSidebar()" />

        <div class="flex min-h-0 flex-1">
          <div v-if="sidebarOpen && !tool.focusMode"
            class="flex w-72 shrink-0 flex-col overflow-hidden border-r bg-muted">
            <TasksPanel class="shrink-0" />
            <div class="panel-tabs">
              <Button variant="ghost" size="default"
                :class="['panel-tab', panelTab === 'layers' && 'panel-tab-active']"
                @click="selectPanel('layers')">图层</Button>
              <Button variant="ghost" size="default"
                :class="['panel-tab', panelTab === 'styles' && 'panel-tab-active']"
                @click="selectPanel('styles')">样式</Button>
              <Button variant="ghost" size="icon" class="ml-auto size-7" title="收起侧栏"
                @click="sidebarOpen = false">
                <X class="size-3.5" />
              </Button>
            </div>
            <div class="min-h-0 flex-1 p-2 pt-1">
              <LayersPanel v-if="panelTab === 'layers'" @fit="fitBbox" />
              <StylePanel v-else />
            </div>
          </div>

          <div class="relative min-w-0 flex-1">
            <MapCanvas ref="canvas" />
            <Button v-if="tool.focusMode" variant="secondary" size="default" class="canvas-corner-btn"
              @click="tool.toggleFocus()">
              <Minimize2 class="size-3.5" /> 退出专注
            </Button>
            <div v-else-if="!sidebarOpen" class="canvas-corner-group">
              <Button variant="secondary" size="default" class="canvas-corner-btn" title="打开任务列表"
                @click="openSidebar()">
                <ListTodo class="size-3.5" /> 任务
              </Button>
              <Button variant="secondary" size="default" class="canvas-corner-btn" title="打开图层面板"
                @click="openSidebar('layers')">
                <Layers class="size-3.5" /> 图层
              </Button>
            </div>
            <BasemapFab v-if="!tool.focusMode" @open="basemapOpen = true" />
          </div>
        </div>

        <StatusBar />
      </div>
    </div>
    <BasemapPicker v-model:open="basemapOpen" />
  </TooltipProvider>
</template>
