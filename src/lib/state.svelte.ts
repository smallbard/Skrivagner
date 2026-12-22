// État partagé entre les panneaux.

import type { CardView, ChapterView, ProjectInfo, Selection, Settings, Stats, View } from './types'

export const appState = $state({
  project: null as ProjectInfo | null,
  tree: [] as ChapterView[],
  cards: [] as CardView[],
  selection: null as Selection,
  view: 'writing' as View,
  settings: null as Settings | null,
  /** Scène en cours d'écriture, pour l'assistant et les mentions. */
  scene: null as { id: string; title: string; text: string; selection: string } | null,
  sceneStats: null as Stats | null,
  novelStats: null as Stats | null,
  error: '' as string,
})

export function reportError(e: unknown) {
  appState.error = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  setTimeout(() => (appState.error = ''), 6000)
}

const RECENTS_KEY = 'skrivagner.recentProjects'

export function recentProjects(): { title: string; folder: string }[] {
  try {
    return JSON.parse(localStorage.getItem(RECENTS_KEY) ?? '[]')
  } catch {
    return []
  }
}

export function rememberProject(p: ProjectInfo) {
  const list = recentProjects().filter((r) => r.folder !== p.folder)
  list.unshift({ title: p.title, folder: p.folder })
  localStorage.setItem(RECENTS_KEY, JSON.stringify(list.slice(0, 8)))
}

export function typeLabel(id: string) {
  return appState.project?.card_types.find((t) => t.id === id)?.label ?? id
}

export function formatNumber(n: number) {
  return n.toLocaleString('fr-FR')
}
