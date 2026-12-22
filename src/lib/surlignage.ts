// Décorations de l'éditeur : noms des éléments du roman, et fautes signalées par Grammalecte.

import { Extension } from '@tiptap/core'
import type { Node as NoeudPM } from '@tiptap/pm/model'
import { Plugin, PluginKey, type EditorState } from '@tiptap/pm/state'
import { Decoration, DecorationSet } from '@tiptap/pm/view'
import type { Faute } from './types'

// ---------------------------------------------------------------------------
// Mentions
// ---------------------------------------------------------------------------

export interface NomRepere {
  nom: string
  type_fiche: string
  id: string
}

declare module '@tiptap/core' {
  interface Storage {
    mentions: { noms: NomRepere[] }
  }
}

const cleMentions = new PluginKey<DecorationSet>('mentions')

function echapper(s: string) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

/** Expression qui trouve les noms (les plus longs d'abord), sur des mots entiers, casse respectée. */
export function expressionNoms(noms: NomRepere[]): RegExp | null {
  const valides = noms.filter((n) => n.nom.trim())
  if (!valides.length) return null
  const motifs = [...new Set(valides.map((n) => n.nom.trim()))]
    .sort((a, b) => b.length - a.length)
    .map(echapper)
  return new RegExp(`(?<![\\p{L}\\p{N}-])(?:${motifs.join('|')})(?![\\p{L}\\p{N}-])`, 'gu')
}

function decorationsMentions(doc: NoeudPM, noms: NomRepere[]): DecorationSet {
  const re = expressionNoms(noms)
  if (!re) return DecorationSet.empty
  const parNom = new Map(noms.map((n) => [n.nom.trim(), n]))
  const decos: Decoration[] = []
  doc.descendants((noeud, pos) => {
    if (!noeud.isText || !noeud.text) return
    for (const m of noeud.text.matchAll(re)) {
      const n = parNom.get(m[0])
      if (!n) continue
      decos.push(
        Decoration.inline(pos + m.index!, pos + m.index! + m[0].length, {
          class: 'mention',
          'data-type': n.type_fiche,
          'data-id': n.id,
        }),
      )
    }
  })
  return DecorationSet.create(doc, decos)
}

export const Mentions = Extension.create<object, { noms: NomRepere[] }>({
  name: 'mentions',
  addStorage() {
    return { noms: [] }
  },
  addProseMirrorPlugins() {
    const stockage = this.storage
    return [
      new Plugin({
        key: cleMentions,
        state: {
          init: (_, { doc }) => decorationsMentions(doc, stockage.noms),
          apply: (tr, ancien) =>
            tr.docChanged || tr.getMeta(cleMentions)
              ? decorationsMentions(tr.doc, stockage.noms)
              : ancien,
        },
        props: { decorations: (state) => cleMentions.getState(state) },
      }),
    ]
  },
})

/** Remplace la liste des noms et redessine. */
export function definirNoms(editeur: import('@tiptap/core').Editor, noms: NomRepere[]) {
  editeur.storage.mentions.noms = noms
  editeur.view.dispatch(editeur.state.tr.setMeta(cleMentions, true))
}

// ---------------------------------------------------------------------------
// Fautes (Grammalecte)
// ---------------------------------------------------------------------------

const cleFautes = new PluginKey<DecorationSet>('fautes')

/** Paragraphes du document, avec leur position ; chaque nœud feuille compte pour un caractère. */
export function paragraphes(doc: NoeudPM): { pos: number; texte: string }[] {
  const liste: { pos: number; texte: string }[] = []
  doc.descendants((noeud, pos) => {
    if (noeud.isTextblock) {
      liste.push({ pos, texte: noeud.textBetween(0, noeud.content.size, undefined, ' ') })
      return false
    }
  })
  return liste
}

export const Fautes = Extension.create({
  name: 'fautes',
  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: cleFautes,
        state: {
          init: () => DecorationSet.empty,
          apply(tr, ancien) {
            const nouveau = tr.getMeta(cleFautes) as DecorationSet | undefined
            if (nouveau) return nouveau
            // Les soulignements suivent le texte ; ceux dont le passage est modifié disparaissent.
            return ancien.map(tr.mapping, tr.doc, {
              onRemove: () => {},
            })
          },
        },
        props: { decorations: (state) => cleFautes.getState(state) },
      }),
    ]
  },
})

/**
 * Affiche les fautes renvoyées pour `envoyes` (les paragraphes tels qu'ils étaient lors de
 * la demande). Un paragraphe modifié entre-temps est ignoré : il sera revérifié.
 */
export function afficherFautes(
  editeur: import('@tiptap/core').Editor,
  envoyes: string[],
  fautes: Faute[],
) {
  const state: EditorState = editeur.state
  const actuels = paragraphes(state.doc)
  const decos: Decoration[] = []
  fautes.forEach((f) => {
    const p = actuels[f.paragraphe]
    if (!p || p.texte !== envoyes[f.paragraphe] || f.fin <= f.debut) return
    decos.push(
      Decoration.inline(
        p.pos + 1 + f.debut,
        p.pos + 1 + f.fin,
        { class: `faute faute-${f.genre}` },
        { faute: f },
      ),
    )
  })
  editeur.view.dispatch(state.tr.setMeta(cleFautes, DecorationSet.create(state.doc, decos)))
}

/** La faute soulignée à la position `pos`, avec ses bornes actuelles. */
export function fauteA(state: EditorState, pos: number) {
  const set = cleFautes.getState(state)
  const d = set?.find(pos, pos)[0]
  return d ? { faute: d.spec.faute as Faute, de: d.from, a: d.to } : null
}

/** Retire le soulignement d'une faute (ignorée ou corrigée). */
export function retirerFaute(editeur: import('@tiptap/core').Editor, de: number, a: number) {
  const set = cleFautes.getState(editeur.state)
  if (!set) return
  const restant = set.remove(set.find(de, a))
  editeur.view.dispatch(editeur.state.tr.setMeta(cleFautes, restant))
}
