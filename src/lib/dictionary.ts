// Logique pure du panneau « Dictionnaire » : reconnaissance d'un mot sélectionné
// et remplacement par un synonyme dans l'éditeur.

import type { Editor } from '@tiptap/core'

/** Un mot : lettres, éventuellement liées par des apostrophes ou des traits d'union. */
const WORD = /^\p{L}[\p{L}\p{M}]*(?:['’-]\p{L}[\p{L}\p{M}]*)*$/u

/**
 * Le mot sélectionné, débarrassé des espaces qui l'entourent, ou `null` si la
 * sélection est vide ou plus longue qu'un seul mot.
 */
export function singleWord(selection: string): string | null {
  const word = selection.trim()
  if (!word || word.length > 60) return null
  return WORD.test(word) ? word : null
}

const isUpper = (c: string) => c !== c.toLowerCase() && c === c.toUpperCase()

/** Reprend la majuscule initiale du mot remplacé dans le mot de remplacement. */
export function matchCase(original: string, replacement: string): string {
  const first = [...original][0]
  if (!first || !replacement || !isUpper(first)) return replacement
  const [head, ...rest] = [...replacement]
  return head.toUpperCase() + rest.join('')
}

/**
 * Remplace le mot sélectionné dans l'éditeur, s'il est toujours `expected`
 * (aux espaces près autour de la sélection). Le remplacement est une seule
 * transaction, annulable, qui garde la mise en forme et le reste du texte.
 * Renvoie `false` sans rien modifier si la sélection a changé.
 */
export function replaceSelectedWord(editor: Editor, expected: string, replacement: string): boolean {
  const { from, to, empty } = editor.state.selection
  if (empty || !replacement) return false
  const text = editor.state.doc.textBetween(from, to, '\n')
  if (text.trim() !== expected || singleWord(text) === null) return false
  // Ne remplace que le mot, sans les espaces sélectionnés avec lui.
  const start = from + (text.length - text.trimStart().length)
  const end = to - (text.length - text.trimEnd().length)
  if (editor.state.doc.textBetween(start, end, '\n') !== expected) return false
  const word = matchCase(expected, replacement)
  return editor
    .chain()
    .focus()
    .command(({ tr }) => {
      tr.insertText(word, start, end)
      return true
    })
    .run()
}

const FR = 'fr-FR'

/** Taille lisible : « 1,2 Go », « 340 Mo ». */
export function formatBytes(n: number): string {
  const units = ['octets', 'Ko', 'Mo', 'Go']
  let value = n
  let i = 0
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024
    i++
  }
  const digits = i >= 2 && value < 10 ? 1 : 0
  return `${value.toLocaleString(FR, { maximumFractionDigits: digits })}\u00a0${units[i]}`
}

/** Date d'installation affichée en français ; la valeur brute si elle n'est pas lisible. */
export function formatDate(iso: string): string {
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  return d.toLocaleDateString(FR, { day: 'numeric', month: 'long', year: 'numeric' })
}
