// Miroir des structures de `skrivagner-core`.

export type Statut = 'brouillon' | 'a_revoir' | 'termine'

export const LIBELLES_STATUT: Record<Statut, string> = {
  brouillon: 'Brouillon',
  a_revoir: 'À revoir',
  termine: 'Terminé',
}

export interface TypeFiche {
  id: string
  libelle: string
  champs: string[]
}

export interface InfosProjet {
  chronologie: string[]
  titre: string
  auteur: string
  dossier: string
  types_fiches: TypeFiche[]
  objectif_mots: number | null
}

export interface VueScene {
  id: string
  titre: string
  statut: Statut
  mots: number
  resume: string
  point_de_vue: string | null
  moment: string | null
}

export interface VueChapitre {
  id: string
  titre: string
  scenes: VueScene[]
}

export interface MetaScene {
  titre: string
  statut: Statut
  resume?: string
  point_de_vue?: string | null
  moment?: string | null
  notes?: string
}

export interface Scene {
  id: string
  meta: MetaScene
  texte: string
}

export interface VueFiche {
  id: string
  type_fiche: string
  nom: string
  alias: string[]
}

export interface MetaFiche {
  nom: string
  alias: string[]
  champs: Record<string, string>
}

export interface Fiche {
  id: string
  type_fiche: string
  meta: MetaFiche
  notes: string
}

export interface Statistiques {
  mots: number
  signes: number
  signes_sans_espaces: number
  feuillets: number
  paragraphes: number
}

export interface Mention {
  type_fiche: string
  id: string
  nom: string
  occurrences: number
}

export type ActionIa =
  | { type: 'relire' }
  | { type: 'coherence' }
  | { type: 'suggerer' }
  | { type: 'question'; question: string }

export interface ReponseIa {
  texte: string
  refus: boolean
  modele: string
}

export interface ReglagesLocal {
  url: string
  modele: string
  cle: string | null
  cle_env: string | null
  reflexion: boolean
  delai_secondes: number
}

export interface Reglages {
  ia: { fournisseur: 'claude' | 'local'; local: ReglagesLocal }
  grammalecte: { actif: boolean; url: string; dossier: string | null }
}

export interface VueInstantane {
  id: string
  nom: string
  date: string
  automatique: boolean
  mots: number
}

export interface Faute {
  paragraphe: number
  debut: number
  fin: number
  genre: 'orthographe' | 'grammaire'
  message: string
  suggestions: string[]
  regle: string | null
}

export type FormatExport = 'docx' | 'manuscrit' | 'epub' | 'pdf' | 'markdown'


export type Vue = 'ecriture' | 'tableau' | 'chronologie'

export type Selection =
  | { genre: 'scene'; id: string }
  | { genre: 'fiche'; type_fiche: string; id: string }
  | null
