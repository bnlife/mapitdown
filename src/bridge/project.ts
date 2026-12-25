import { invoke } from '@tauri-apps/api/core'
import type { FeatureCollection, MapProject } from '@/types'

export const projectBridge = {
  newProject: () => invoke<MapProject>('new_project'),
  save: (path: string, project: MapProject) =>
    invoke<void>('save_project', { path, project }),
  open: (path: string) => invoke<MapProject>('open_project', { path }),
  exportGeojson: (path: string, collection: FeatureCollection) =>
    invoke<void>('export_geojson', { path, collection }),
  exportPng: (path: string, dataUrl: string) =>
    invoke<void>('export_png', { path, dataUrl }),
}
