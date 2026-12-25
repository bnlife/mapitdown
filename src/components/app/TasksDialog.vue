<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Pencil, Plus, Trash2 } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Dialog, DialogContent, DialogTitle, DialogDescription } from '@/components/ui/dialog'
import { useTaskStore } from '@/stores/taskStore'
import { useProjectStore } from '@/stores/projectStore'
import { cn } from '@/lib/utils'
import { toast } from 'vue-sonner'
import type { TaskMeta } from '@/types'

/** 任务管理弹窗（从「文件 → 管理任务」打开）：切换、新建、内联重命名、行内确认删除。 */
const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{ (e: 'update:open', v: boolean): void }>()

const tasks = useTaskStore()
const project = useProjectStore()

const isOpen = computed({
  get: () => props.open,
  set: (v: boolean) => emit('update:open', v),
})

const editingId = ref<string | null>(null)
const editingName = ref('')
const inputEl = ref<HTMLInputElement | null>(null)
const pendingDeleteId = ref<string | null>(null)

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

watch(isOpen, (v) => {
  if (!v) {
    cancelRename()
    pendingDeleteId.value = null
  }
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
  pendingDeleteId.value = null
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
  if (editingId.value === t.id || pendingDeleteId.value === t.id) return
  if (t.id === tasks.currentId) {
    isOpen.value = false
    return
  }
  try {
    await tasks.switchTask(t.id)
    isOpen.value = false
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
  cancelRename()
  pendingDeleteId.value = t.id
}

async function confirmDelete(t: TaskMeta): Promise<void> {
  pendingDeleteId.value = null
  try {
    await tasks.deleteTask(t.id)
    toast.success(`已删除任务「${t.name}」`)
  } catch (e) {
    toast.error(`删除失败: ${e}`)
  }
}
</script>

<template>
  <Dialog v-model:open="isOpen">
    <DialogContent class="flex max-h-[70vh] w-[min(92vw,400px)] max-w-[400px] flex-col gap-0 overflow-hidden p-0 sm:rounded-lg">
      <div class="task-dialog-head">
        <div class="flex min-w-0 items-baseline gap-1.5">
          <DialogTitle class="text-sm font-semibold">任务</DialogTitle>
          <DialogDescription class="text-xs tabular-nums text-muted-foreground">
            {{ tasks.tasks.length }} 个
          </DialogDescription>
        </div>
        <Button variant="ghost" size="default" class="task-new-btn" title="新建任务" @click="create">
          <Plus class="size-3.5" /> 新建
        </Button>
      </div>

      <div class="task-dialog-list">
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

          <div v-if="pendingDeleteId === t.id" class="task-row-confirm" @click.stop>
            <span class="text-[11px] text-muted-foreground">删除此任务？</span>
            <Button variant="ghost" size="default" class="task-confirm-btn" @click.stop="pendingDeleteId = null">取消</Button>
            <Button variant="destructive" size="default" class="task-confirm-btn" @click.stop="confirmDelete(t)">删除</Button>
          </div>
          <template v-else>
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
          </template>
        </div>
      </div>
    </DialogContent>
  </Dialog>
</template>
