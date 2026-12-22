// Appels au backend Rust. Tauri convertit les noms d'arguments camelCase en snake_case.

import { invoke } from '@tauri-apps/api/core'
import type {
  AiAction,
  AiReply,
  Card,
  CardType,
  CardView,
  ChapterView,
  DictionaryEntry,
  DictionaryStatus,
  ExportFormat,
  Issue,
  LocalSettings,
  Mention,
  ProjectInfo,
  Scene,
  ServerStatus,
  Settings,
  Snapshot,
  SnapshotView,
  Stats,
  Synonyms,
} from './types'

export const api = {
  createProject: (folder: string, title: string, author: string) =>
    invoke<ProjectInfo>('create_project', { folder, title, author }),
  openProject: (folder: string) => invoke<ProjectInfo>('open_project', { folder }),
  projectInfo: () => invoke<ProjectInfo>('project_info'),

  tree: () => invoke<ChapterView[]>('tree'),
  addChapter: (title: string) => invoke<string>('add_chapter', { title }),
  renameChapter: (id: string, title: string) => invoke<void>('rename_chapter', { id, title }),
  deleteChapter: (id: string) => invoke<void>('delete_chapter', { id }),
  moveChapter: (id: string, index: number) => invoke<void>('move_chapter', { id, index }),
  addScene: (chapter: string, title: string) => invoke<string>('add_scene', { chapter, title }),
  readScene: (id: string) => invoke<Scene>('read_scene', { id }),
  writeScene: (scene: Scene) => invoke<void>('write_scene', { scene }),
  moveScene: (id: string, chapter: string, index: number) =>
    invoke<void>('move_scene', { id, chapter, index }),
  deleteScene: (id: string) => invoke<void>('delete_scene', { id }),
  setTimeline: (items: string[]) => invoke<void>('set_timeline', { items }),

  createSnapshot: (scene: string, name: string) =>
    invoke<SnapshotView>('create_snapshot', { scene, name }),
  autoSnapshot: (scene: string) => invoke<SnapshotView | null>('auto_snapshot', { scene }),
  listSnapshots: (scene: string) => invoke<SnapshotView[]>('list_snapshots', { scene }),
  readSnapshot: (scene: string, id: string) => invoke<Snapshot>('read_snapshot', { scene, id }),
  restoreSnapshot: (scene: string, id: string) =>
    invoke<void>('restore_snapshot', { scene, id }),
  deleteSnapshot: (scene: string, id: string) => invoke<void>('delete_snapshot', { scene, id }),

  readSettings: () => invoke<Settings>('read_settings'),
  writeSettings: (settings: Settings) => invoke<void>('write_settings', { settings }),
  probeLocalAi: (local: LocalSettings) => invoke<ServerStatus>('probe_local_ai', { local }),
  probeGrammalecte: (url: string) => invoke<void>('probe_grammalecte', { url }),
  checkGrammar: (paragraphs: string[]) => invoke<Issue[]>('check_grammar', { paragraphs }),
  exportNovel: (format: ExportFormat, destination: string) =>
    invoke<void>('export_novel', { format, destination }),

  listCards: () => invoke<CardView[]>('list_cards'),
  createCard: (cardType: string, name: string) => invoke<Card>('create_card', { cardType, name }),
  readCard: (cardType: string, id: string) => invoke<Card>('read_card', { cardType, id }),
  writeCard: (card: Card) => invoke<void>('write_card', { card }),
  deleteCard: (cardType: string, id: string) => invoke<void>('delete_card', { cardType, id }),
  addCardType: (label: string, fields: string[]) =>
    invoke<CardType>('add_card_type', { label, fields }),

  stats: (text: string) => invoke<Stats>('stats', { text }),
  novelStats: () => invoke<Stats>('novel_stats'),
  fixTypography: (text: string) => invoke<string>('fix_typography', { text }),
  mentions: (text: string) => invoke<Mention[]>('mentions', { text }),

  askAi: (
    request: number,
    action: AiAction,
    sceneTitle: string,
    sceneText: string,
    selection: string | null,
  ) => invoke<AiReply>('ask_ai', { request, action, sceneTitle, sceneText, selection }),

  synonyms: (word: string) => invoke<Synonyms>('synonyms', { word }),
  define: (word: string) => invoke<DictionaryEntry[]>('define', { word }),
  dictionaryStatus: () => invoke<DictionaryStatus>('dictionary_status'),
  installDictionary: () => invoke<DictionaryStatus>('install_dictionary'),
  removeDictionary: () => invoke<void>('remove_dictionary'),
}

/** Retarde un appel jusqu'à ce que les appels cessent pendant `ms` millisecondes. */
export function debounce<A extends unknown[]>(fn: (...a: A) => void, ms: number) {
  let timer: ReturnType<typeof setTimeout> | undefined
  const d = (...a: A) => {
    clearTimeout(timer)
    timer = setTimeout(() => fn(...a), ms)
  }
  d.now = (...a: A) => {
    clearTimeout(timer)
    fn(...a)
  }
  return d
}
