// Miroir des structures de `skrivagner-core`.

export type Status = 'draft' | 'to_review' | 'done'

export const STATUS_LABELS: Record<Status, string> = {
  draft: 'Brouillon',
  to_review: 'À revoir',
  done: 'Terminé',
}

export interface CardType {
  id: string
  label: string
  fields: string[]
}

export interface ProjectInfo {
  timeline: string[]
  title: string
  author: string
  folder: string
  card_types: CardType[]
  word_goal: number | null
}

export interface SceneView {
  id: string
  title: string
  status: Status
  words: number
  summary: string
  point_of_view: string | null
  story_time: string | null
}

export interface ChapterView {
  id: string
  title: string
  scenes: SceneView[]
}

export interface SceneMeta {
  title: string
  status: Status
  summary?: string
  point_of_view?: string | null
  story_time?: string | null
  notes?: string
}

export interface Scene {
  id: string
  meta: SceneMeta
  text: string
}

export interface CardView {
  id: string
  card_type: string
  name: string
  aliases: string[]
}

export interface CardMeta {
  name: string
  aliases: string[]
  fields: Record<string, string>
}

export interface Card {
  id: string
  card_type: string
  meta: CardMeta
  notes: string
}

export interface Stats {
  words: number
  characters: number
  characters_no_spaces: number
  standard_pages: number
  paragraphs: number
}

export interface Mention {
  card_type: string
  id: string
  name: string
  occurrences: number
}

export type AiAction =
  | { type: 'review' }
  | { type: 'consistency' }
  | { type: 'suggest' }
  | { type: 'question'; question: string }

export interface AiReply {
  text: string
  refused: boolean
  model: string
}

export type AiProvider = 'claude' | 'local'

export interface LocalSettings {
  url: string
  model: string
  key: string | null
  key_env: string | null
  thinking: boolean
  timeout_seconds: number
}

export interface AiSettings {
  provider: AiProvider
  local: LocalSettings
}

export interface GrammalecteSettings {
  enabled: boolean
  url: string
  folder: string | null
}

export interface Settings {
  ai: AiSettings
  grammalecte: GrammalecteSettings
}

export interface ServerStatus {
  models: string[]
}

export interface SnapshotView {
  id: string
  name: string
  date: string
  automatic: boolean
  words: number
}

export interface Snapshot {
  view: SnapshotView
  text: string
}

export type IssueKind = 'spelling' | 'grammar'

export interface Issue {
  paragraph: number
  start: number
  end: number
  kind: IssueKind
  message: string
  suggestions: string[]
  rule: string | null
}

export type ExportFormat = 'docx' | 'manuscript' | 'epub' | 'pdf' | 'markdown'


export type View = 'writing' | 'board' | 'timeline'

export type Selection =
  | { kind: 'scene'; id: string }
  | { kind: 'card'; card_type: string; id: string }
  | null
