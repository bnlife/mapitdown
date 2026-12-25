<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import {
  ListTodo, Plus, MoreHorizontal, Pencil, Trash2, ChevronDown, ChevronRight,
} from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  DropdownMenu, DropdownMenuTrigger, DropdownMenuContent, DropdownMenuItem,
} from '@/components/ui/dropdown-menu'
import { Dialog, DialogContent, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import { useTaskStore } from '@/stores/taskStore'
import { useProjectStore } from '@/stores/projectStore'
import { cn } from '@/lib/utils'
import { toast } from 'vue-sonner'
import type { TaskMeta } from '@/types'

const tasks = useTaskStore()
const project = useProjectStore()

/** 任务区可折叠；折叠状态仅本机记住，不写进工程。 */
const collapsed = ref(localStorage.getItem('maploom.tasks.collapsed') === '1')
watch(collapsed, (v) => localStorage.setItem('maploom.tasks.collapsed', v ? '1' : '0'))

const editingId = ref<string | null>(null)
const editingName = ref('')
const inputEl = ref<HTMLInputElement | null>(null)
const pendingDelete = ref<TaskMeta | null>(null)

/** 相对时间每分钟刷新一次，避免列表里的「x 分钟前」长期不更新。 */
const nowMs = ref(Date.now())
let timer: number | undefined
onMounted(() => {
  timer = window.setInterval(() => {
    nowMs.value = Date.now()
  }, 60_000)
})
onBeforeUnmount(() => {
  if (timer) window.clearInterval(timer)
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
  if (editingId.value === t.id || t.id === tasks.currentId) return
  try {
    await tasks.switchTask(t.id)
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
  <section class="flex shrink-0 flex-col border-b bg-card">
    <div class="flex h-9 items-center justify-between px-2">
      <Button variant="ghost" size="default" class="task-section-title"
        :title="collapsed ? '展开任务列表' : '收起任务列表'" @click="collapsed = !collapsed">
        <ChevronRight v-if="collapsed" class="size-3.5 text-muted-foreground" />
        <ChevronDown v-else class="size-3.5 text-muted-foreground" />
        <ListTodo class="size-3.5 text-muted-foreground" />
        <span>任务</span>
        <span class="text-[11px] font-normal tabular-nums text-muted-foreground">{{ tasks.tasks.length }}</span>
      </Button>
      <Button variant="ghost" size="icon" class="size-7" title="新建任务" @click="create">
        <Plus class="size-4" />
      </Button>
    </div>

    <div v-if="!collapsed" class="max-h-[196px] overflow-y-auto px-1.5 pb-1.5">
      <div v-for="t in tasks.tasks" :key="t.id"
        :class="cn('task-item', t.id === tasks.currentId && 'task-item-active')"
        @click="select(t)" @dblclick="startRename(t)">
        <div class="flex min-w-0 flex-1 flex-col">
          <Input v-if="editingId === t.id" :ref="setInputRef" v-model="editingName"
            class="task-inline-input" @click.stop
            @keydown.enter.prevent="commitRename" @keydown.esc.prevent="cancelRename" @blur="commitRename" />
          <template v-else>
            <span class="task-item-name truncate text-[13px] leading-tight">{{ t.name }}</span>
            <span class="truncate text-[10px] leading-tight text-muted-foreground">{{ subtitle(t) }}</span>
          </template>
        </div>
        <span v-if="t.id === tasks.currentId && project.dirty" class="task-dirty-dot"
          title="有改动，稍后自动保存" />
        <DropdownMenu v-if="editingId !== t.id">
          <DropdownMenuTrigger as-child>
            <Button variant="ghost" size="icon" class="task-more-btn" title="任务操作" @click.stop>
              <MoreHorizontal class="size-3.5" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" class="w-36">
            <DropdownMenuItem @select="startRename(t)">
              <Pencil class="size-3.5" /> 重命名
            </DropdownMenuItem>
            <DropdownMenuItem @select="() => { pendingDelete = t }">
              <Trash2 class="size-3.5" /> 删除
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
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
  </section>
</template>
