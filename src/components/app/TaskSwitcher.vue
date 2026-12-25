<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ChevronDown, Pencil, Plus, Trash2 } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Dialog, DialogContent, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import { useTaskStore } from '@/stores/taskStore'
import { useProjectStore } from '@/stores/projectStore'
import { cn } from '@/lib/utils'
import { toast } from 'vue-sonner'
import type { TaskMeta } from '@/types'

const tasks = useTaskStore()
const project = useProjectStore()

/** 顶栏当前任务按钮 + 下拉弹出层：任务切换、新建、内联重命名、删除确认。 */
const open = ref(false)
const rootEl = ref<HTMLElement | null>(null)

const triggerTitle = computed(() => {
  if (tasks.saving) return '正在保存…'
  if (project.dirty) return '有未保存的改动（自动保存中）'
  return '切换或管理任务'
})

const editingId = ref<string | null>(null)
const editingName = ref('')
const inputEl = ref<HTMLInputElement | null>(null)
const pendingDelete = ref<TaskMeta | null>(null)

/** 相对时间每分钟刷新一次，避免列表里的「x 分钟前」长期不更新。 */
const nowMs = ref(Date.now())
let timer: number | undefined

function onDocPointerDown(e: PointerEvent): void {
  if (!open.value) return
  const el = rootEl.value
  if (el && e.target instanceof Node && !el.contains(e.target)) open.value = false
}

function onDocKeyDown(e: KeyboardEvent): void {
  if (e.key === 'Escape' && open.value) open.value = false
}

onMounted(() => {
  document.addEventListener('pointerdown', onDocPointerDown, true)
  document.addEventListener('keydown', onDocKeyDown)
  timer = window.setInterval(() => {
    nowMs.value = Date.now()
  }, 60_000)
})

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onDocPointerDown, true)
  document.removeEventListener('keydown', onDocKeyDown)
  if (timer) window.clearInterval(timer)
})

watch(open, (v) => {
  if (!v) cancelRename()
})

function relativeTime(ms: number, now: number): string {
  const diff = Math.max(0, now - ms)
  if (diff < 60_000) return '刚刚'
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)} 分钟前`
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)} 小时前`
  const d = new Date(ms)
  const md = `${d.getMonth() + 1}/${d.getDate()}`
  return d.getFullYear() === new Date(now).getFullYear() ? md : `${d.getFullYear()}/${md}`
}

function subtitle(t: TaskMeta): string {
  const rel = relativeTime(t.updated_at, nowMs.value)
  const n = t.layer_count ?? 0
  return n > 0 ? `${rel} · ${n} 层` : rel
}

function setInputRef(el: unknown): void {
  const node = (el as { $el?: Element } | null)?.$el ?? el
  inputEl.value = node instanceof HTMLInputElement ? node : null
}

async function startRename(t: TaskMeta): Promise<void> {
  editingId.value = t.id
  editingName.value = t.name
  await nextTick()
  inputEl.value?.focus()
  inputEl.value?.select()
}

function cancelRename(): void {
  editingId.value = null
  editingName.value = ''
}

async function commitRename(): Promise<void> {
  const id = editingId.value
  if (!id) return
  const name = editingName.value.trim()
  editingId.value = null
  editingName.value = ''
  if (!name) return
  const cur = tasks.tasks.find((t) => t.id === id)
  if (cur && cur.name === name) return
  try {
    await tasks.renameTask(id, name)
  } catch (e) {
    toast.error(`重命名失败: ${e}`)
  }
}

async function select(t: TaskMeta): Promise<void> {
  if (editingId.value === t.id) return
  if (t.id === tasks.currentId) {
    open.value = false
    return
  }
  try {
    await tasks.switchTask(t.id)
    open.value = false
  } catch (e) {
    toast.error(`切换任务失败: ${e}`)
  }
}

async function create(): Promise<void> {
  try {
    const meta = await tasks.createTask()
    await startRename(meta)
  } catch (e) {
    toast.error(`新建任务失败: ${e}`)
  }
}

function askDelete(t: TaskMeta): void {
  pendingDelete.value = t
  open.value = false
}

async function confirmDelete(): Promise<void> {
  const t = pendingDelete.value
  if (!t) return
  pendingDelete.value = null
  try {
    await tasks.deleteTask(t.id)
    toast.success(`已删除任务「${t.name}」`)
  } catch (e) {
    toast.error(`删除失败: ${e}`)
  }
}
</script>

<template>
  <div ref="rootEl" class="relative shrink-0">
    <Button variant="ghost" size="default" class="task-title-btn"
      :title="triggerTitle" aria-haspopup="dialog" :aria-expanded="open" @click="open = !open">
      <span class="max-w-[150px] truncate">{{ project.name }}</span>
      <span v-if="tasks.saving || project.dirty" class="task-save-dot"
        :class="tasks.saving && 'task-save-dot-busy'" />
      <ChevronDown class="size-3 text-muted-foreground transition-transform" :class="open && 'rotate-180'" />
    </Button>

    <div v-if="open" class="task-pop" role="dialog" aria-label="任务列表">
      <div class="task-pop-head">
        <span class="task-pop-title">
          任务
          <span class="font-normal tabular-nums text-muted-foreground">{{ tasks.tasks.length }}</span>
        </span>
        <Button variant="ghost" size="default" class="task-pop-new" title="新建任务" @click="create">
          <Plus class="size-3.5" /> 新建
        </Button>
      </div>
      <div class="task-pop-list">
        <div v-for="t in tasks.tasks" :key="t.id"
          :class="cn('task-item group', t.id === tasks.currentId && 'task-item-active')"
          @click="select(t)" @dblclick="startRename(t)">
          <div class="flex min-w-0 flex-1 flex-col">
            <Input v-if="editingId === t.id" :ref="setInputRef" v-model="editingName"
              class="task-inline-input" @click.stop
              @keydown.enter.prevent.stop="commitRename" @keydown.esc.prevent.stop="cancelRename"
              @blur="commitRename" />
            <template v-else>
              <span class="task-item-name truncate text-[13px] leading-tight">{{ t.name }}</span>
              <span class="truncate text-[10px] leading-tight text-muted-foreground">{{ subtitle(t) }}</span>
            </template>
          </div>
          <span v-if="t.id === tasks.currentId && project.dirty" class="task-dirty-dot"
            title="有改动，稍后自动保存" />
          <div v-if="editingId !== t.id" class="task-row-actions">
            <Button variant="ghost" size="icon" class="task-more-btn" title="重命名"
              @click.stop="startRename(t)">
              <Pencil class="size-3" />
            </Button>
            <Button variant="ghost" size="icon" class="task-more-btn" title="删除"
              @click.stop="askDelete(t)">
              <Trash2 class="size-3" />
            </Button>
          </div>
        </div>
      </div>
    </div>

    <Dialog :open="pendingDelete !== null"
      @update:open="(v: boolean) => { if (!v) pendingDelete = null }">
      <DialogContent class="max-w-sm gap-3 p-4">
        <DialogTitle class="text-sm font-medium">删除任务？</DialogTitle>
        <DialogDescription class="text-xs text-muted-foreground">
          将永久删除「{{ pendingDelete?.name }}」的地图数据，无法恢复。
        </DialogDescription>
        <div class="flex justify-end gap-2 pt-1">
          <Button variant="secondary" size="default" @click="pendingDelete = null">取消</Button>
          <Button variant="destructive" size="default" @click="confirmDelete">删除</Button>
        </div>
      </DialogContent>
    </Dialog>
  </div>
</template>
