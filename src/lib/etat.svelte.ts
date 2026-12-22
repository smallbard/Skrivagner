// État partagé entre les panneaux.

import type { InfosProjet, Reglages, Selection, Statistiques, Vue, VueChapitre, VueFiche } from './types'

export const etat = $state({
  projet: null as InfosProjet | null,
  arbre: [] as VueChapitre[],
  fiches: [] as VueFiche[],
  selection: null as Selection,
  vue: 'ecriture' as Vue,
  reglages: null as Reglages | null,
  /** Scène en cours d'écriture, pour l'assistant et les mentions. */
  scene: null as { id: string; titre: string; texte: string; selection: string } | null,
  statsScene: null as Statistiques | null,
  statsRoman: null as Statistiques | null,
  erreur: '' as string,
})

export function signalerErreur(e: unknown) {
  etat.erreur = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
  setTimeout(() => (etat.erreur = ''), 6000)
}

const CLE_RECENTS = 'skrivagner.recents'

export function projetsRecents(): { titre: string; dossier: string }[] {
  try {
    return JSON.parse(localStorage.getItem(CLE_RECENTS) ?? '[]')
  } catch {
    return []
  }
}

export function memoriserProjet(p: InfosProjet) {
  const liste = projetsRecents().filter((r) => r.dossier !== p.dossier)
  liste.unshift({ titre: p.titre, dossier: p.dossier })
  localStorage.setItem(CLE_RECENTS, JSON.stringify(liste.slice(0, 8)))
}

export function libelleType(id: string) {
  return etat.projet?.types_fiches.find((t) => t.id === id)?.libelle ?? id
}

export function formaterNombre(n: number) {
  return n.toLocaleString('fr-FR')
}
