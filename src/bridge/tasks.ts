import { invoke } from '@tauri-apps/api/core'
import type { MapProject, TaskList, TaskMeta } from '@/types'

export const tasksBridge = {
  list: () => invoke<TaskList>('list_tasks'),
  load: (id: string) => invoke<MapProject>('load_task', { id }),
  save: (id: string, project: MapProject) => invoke<TaskMeta>('save_task', { id, project }),
  create: (name?: string, project?: MapProject) =>
    invoke<TaskMeta>('create_task', { name: name ?? null, project: project ?? null }),
  rename: (id: string, name: string) => invoke<TaskMeta>('rename_task', { id, name }),
  remove: (id: string) => invoke<TaskList>('delete_task', { id }),
  setLast: (id: string) => invoke<void>('set_last_task', { id }),
}
