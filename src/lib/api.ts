// Appels au backend Rust. Tauri convertit les noms d'arguments camelCase en snake_case.

import { invoke } from '@tauri-apps/api/core'
import type {
  ActionIa,
  Faute,
  Fiche,
  FormatExport,
  Reglages,
  ReglagesLocal,
  VueInstantane,
  InfosProjet,
  Mention,
  ReponseIa,
  Scene,
  Statistiques,
  TypeFiche,
  VueChapitre,
  VueFiche,
} from './types'

export const api = {
  creerProjet: (dossier: string, titre: string, auteur: string) =>
    invoke<InfosProjet>('creer_projet', { dossier, titre, auteur }),
  ouvrirProjet: (dossier: string) => invoke<InfosProjet>('ouvrir_projet', { dossier }),
  infosProjet: () => invoke<InfosProjet>('infos_projet'),

  arbre: () => invoke<VueChapitre[]>('arbre'),
  ajouterChapitre: (titre: string) => invoke<string>('ajouter_chapitre', { titre }),
  renommerChapitre: (id: string, titre: string) => invoke<void>('renommer_chapitre', { id, titre }),
  supprimerChapitre: (id: string) => invoke<void>('supprimer_chapitre', { id }),
  deplacerChapitre: (id: string, index: number) => invoke<void>('deplacer_chapitre', { id, index }),
  ajouterScene: (chapitre: string, titre: string) =>
    invoke<string>('ajouter_scene', { chapitre, titre }),
  lireScene: (id: string) => invoke<Scene>('lire_scene', { id }),
  ecrireScene: (scene: Scene) => invoke<void>('ecrire_scene', { scene }),
  deplacerScene: (id: string, chapitre: string, index: number) =>
    invoke<void>('deplacer_scene', { id, chapitre, index }),
  supprimerScene: (id: string) => invoke<void>('supprimer_scene', { id }),
  definirChronologie: (elements: string[]) => invoke<void>('definir_chronologie', { elements }),

  creerInstantane: (scene: string, nom: string) =>
    invoke<VueInstantane>('creer_instantane', { scene, nom }),
  instantaneAutomatique: (scene: string) =>
    invoke<VueInstantane | null>('instantane_automatique', { scene }),
  listerInstantanes: (scene: string) => invoke<VueInstantane[]>('lister_instantanes', { scene }),
  lireInstantane: (scene: string, id: string) =>
    invoke<{ vue: VueInstantane; texte: string }>('lire_instantane', { scene, id }),
  restaurerInstantane: (scene: string, id: string) =>
    invoke<void>('restaurer_instantane', { scene, id }),
  supprimerInstantane: (scene: string, id: string) =>
    invoke<void>('supprimer_instantane', { scene, id }),

  lireReglages: () => invoke<Reglages>('lire_reglages'),
  ecrireReglages: (reglages: Reglages) => invoke<void>('ecrire_reglages', { reglages }),
  sonderIaLocale: (local: ReglagesLocal) =>
    invoke<{ modeles: string[] }>('sonder_ia_locale', { local }),
  sonderGrammalecte: (url: string) => invoke<void>('sonder_grammalecte', { url }),
  verifierGrammaire: (paragraphes: string[]) =>
    invoke<Faute[]>('verifier_grammaire', { paragraphes }),
  exporter: (format: FormatExport, destination: string) =>
    invoke<void>('exporter', { format, destination }),

  listerFiches: () => invoke<VueFiche[]>('lister_fiches'),
  creerFiche: (typeFiche: string, nom: string) => invoke<Fiche>('creer_fiche', { typeFiche, nom }),
  lireFiche: (typeFiche: string, id: string) => invoke<Fiche>('lire_fiche', { typeFiche, id }),
  ecrireFiche: (fiche: Fiche) => invoke<void>('ecrire_fiche', { fiche }),
  supprimerFiche: (typeFiche: string, id: string) =>
    invoke<void>('supprimer_fiche', { typeFiche, id }),
  ajouterTypeFiche: (libelle: string, champs: string[]) =>
    invoke<TypeFiche>('ajouter_type_fiche', { libelle, champs }),

  statistiques: (texte: string) => invoke<Statistiques>('statistiques', { texte }),
  statistiquesRoman: () => invoke<Statistiques>('statistiques_roman'),
  corrigerTypographie: (texte: string) => invoke<string>('corriger_typographie', { texte }),
  mentions: (texte: string) => invoke<Mention[]>('mentions', { texte }),

  demanderIa: (
    requete: number,
    action: ActionIa,
    titreScene: string,
    texteScene: string,
    selection: string | null,
  ) =>
    invoke<ReponseIa>('demander_ia', { requete, action, titreScene, texteScene, selection }),
}

/** Retarde un appel jusqu'à ce que les appels cessent pendant `ms` millisecondes. */
export function differer<A extends unknown[]>(fn: (...a: A) => void, ms: number) {
  let minuteur: ReturnType<typeof setTimeout> | undefined
  const d = (...a: A) => {
    clearTimeout(minuteur)
    minuteur = setTimeout(() => fn(...a), ms)
  }
  d.maintenant = (...a: A) => {
    clearTimeout(minuteur)
    fn(...a)
  }
  return d
}
