// Décorations de l'éditeur : noms des éléments du roman, et fautes signalées par Grammalecte.

import { Extension } from '@tiptap/core'
import type { Node as PMNode } from '@tiptap/pm/model'
import { Plugin, PluginKey, type EditorState } from '@tiptap/pm/state'
import { Decoration, DecorationSet } from '@tiptap/pm/view'
import type { Issue } from './types'

// ---------------------------------------------------------------------------
// Mentions
// ---------------------------------------------------------------------------

export interface TrackedName {
  name: string
  card_type: string
  id: string
}

declare module '@tiptap/core' {
  interface Storage {
    mentions: { names: TrackedName[] }
  }
}

const mentionsKey = new PluginKey<DecorationSet>('mentions')

function escapeRegExp(s: string) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

/** Expression qui trouve les noms (les plus longs d'abord), sur des mots entiers, casse respectée. */
export function namesPattern(names: TrackedName[]): RegExp | null {
  const valid = names.filter((n) => n.name.trim())
  if (!valid.length) return null
  const patterns = [...new Set(valid.map((n) => n.name.trim()))]
    .sort((a, b) => b.length - a.length)
    .map(escapeRegExp)
  return new RegExp(`(?<![\\p{L}\\p{N}-])(?:${patterns.join('|')})(?![\\p{L}\\p{N}-])`, 'gu')
}

function mentionDecorations(doc: PMNode, names: TrackedName[]): DecorationSet {
  const re = namesPattern(names)
  if (!re) return DecorationSet.empty
  const byName = new Map(names.map((n) => [n.name.trim(), n]))
  const decos: Decoration[] = []
  doc.descendants((node, pos) => {
    if (!node.isText || !node.text) return
    for (const m of node.text.matchAll(re)) {
      const n = byName.get(m[0])
      if (!n) continue
      decos.push(
        Decoration.inline(pos + m.index!, pos + m.index! + m[0].length, {
          class: 'mention',
          'data-type': n.card_type,
          'data-id': n.id,
        }),
      )
    }
  })
  return DecorationSet.create(doc, decos)
}

export const Mentions = Extension.create<object, { names: TrackedName[] }>({
  name: 'mentions',
  addStorage() {
    return { names: [] }
  },
  addProseMirrorPlugins() {
    const storage = this.storage
    return [
      new Plugin({
        key: mentionsKey,
        state: {
          init: (_, { doc }) => mentionDecorations(doc, storage.names),
          apply: (tr, old) =>
            tr.docChanged || tr.getMeta(mentionsKey)
              ? mentionDecorations(tr.doc, storage.names)
              : old,
        },
        props: { decorations: (state) => mentionsKey.getState(state) },
      }),
    ]
  },
})

/** Remplace la liste des noms et redessine. */
export function setNames(editor: import('@tiptap/core').Editor, names: TrackedName[]) {
  editor.storage.mentions.names = names
  editor.view.dispatch(editor.state.tr.setMeta(mentionsKey, true))
}

// ---------------------------------------------------------------------------
// Fautes (Grammalecte)
// ---------------------------------------------------------------------------

const issuesKey = new PluginKey<DecorationSet>('issues')

/** Paragraphes du document, avec leur position ; chaque nœud feuille compte pour un caractère. */
export function paragraphs(doc: PMNode): { pos: number; text: string }[] {
  const list: { pos: number; text: string }[] = []
  doc.descendants((node, pos) => {
    if (node.isTextblock) {
      list.push({ pos, text: node.textBetween(0, node.content.size, undefined, ' ') })
      return false
    }
  })
  return list
}

export const Issues = Extension.create({
  name: 'issues',
  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: issuesKey,
        state: {
          init: () => DecorationSet.empty,
          apply(tr, old) {
            const next = tr.getMeta(issuesKey) as DecorationSet | undefined
            if (next) return next
            // Les soulignements suivent le texte ; ceux dont le passage est modifié disparaissent.
            return old.map(tr.mapping, tr.doc, {
              onRemove: () => {},
            })
          },
        },
        props: { decorations: (state) => issuesKey.getState(state) },
      }),
    ]
  },
})

/**
 * Affiche les fautes renvoyées pour `sent` (les paragraphes tels qu'ils étaient lors de
 * la demande). Un paragraphe modifié entre-temps est ignoré : il sera revérifié.
 */
export function showIssues(
  editor: import('@tiptap/core').Editor,
  sent: string[],
  issues: Issue[],
) {
  const state: EditorState = editor.state
  const current = paragraphs(state.doc)
  const decos: Decoration[] = []
  issues.forEach((issue) => {
    const p = current[issue.paragraph]
    if (!p || p.text !== sent[issue.paragraph] || issue.end <= issue.start) return
    decos.push(
      Decoration.inline(
        p.pos + 1 + issue.start,
        p.pos + 1 + issue.end,
        { class: `issue issue-${issue.kind}` },
        { issue },
      ),
    )
  })
  editor.view.dispatch(state.tr.setMeta(issuesKey, DecorationSet.create(state.doc, decos)))
}

/** La faute soulignée à la position `pos`, avec ses bornes actuelles. */
export function issueAt(state: EditorState, pos: number) {
  const set = issuesKey.getState(state)
  const d = set?.find(pos, pos)[0]
  return d ? { issue: d.spec.issue as Issue, from: d.from, to: d.to } : null
}

/** Retire le soulignement d'une faute (ignorée ou corrigée). */
export function removeIssue(editor: import('@tiptap/core').Editor, from: number, to: number) {
  const set = issuesKey.getState(editor.state)
  if (!set) return
  const remaining = set.remove(set.find(from, to))
  editor.view.dispatch(editor.state.tr.setMeta(issuesKey, remaining))
}
