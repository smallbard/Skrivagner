// État partagé entre les panneaux.

import { listen } from '@tauri-apps/api/event'
import { api } from './api'
import type {
  CardView,
  ChapterView,
  DictionaryProgress,
  DictionaryStatus,
  ProjectInfo,
  Selection,
  Settings,
  Stats,
  View,
} from './types'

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
  /**
   * Remplace dans la scène ouverte le mot sélectionné `expected` par `replacement` ;
   * enregistrée par l'éditeur de scène. Renvoie `false` si la sélection a changé.
   */
  replaceSelection: null as ((expected: string, replacement: string) => boolean) | null,
  /** État du Wiktionnaire hors ligne (`null` tant qu'il n'a pas été demandé). */
  dictionary: null as DictionaryStatus | null,
  /** Progression de l'installation en cours du Wiktionnaire. */
  dictionaryProgress: null as DictionaryProgress | null,
  dictionaryInstalling: false,
})

export async function refreshDictionaryStatus() {
  try {
    appState.dictionary = await api.dictionaryStatus()
  } catch (e) {
    reportError(e)
  }
}

/**
 * Télécharge et importe le Wiktionnaire. L'état vit ici, hors des composants, pour
 * survivre à la fermeture des Réglages pendant ce long travail.
 */
export async function installDictionary() {
  if (appState.dictionaryInstalling) return
  appState.dictionaryInstalling = true
  appState.dictionaryProgress = null
  const unlisten = await listen<DictionaryProgress>('dictionary-progress', (e) => {
    appState.dictionaryProgress = e.payload
  })
  try {
    appState.dictionary = await api.installDictionary()
  } catch (e) {
    reportError(e)
  } finally {
    unlisten()
    appState.dictionaryInstalling = false
    appState.dictionaryProgress = null
  }
}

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
