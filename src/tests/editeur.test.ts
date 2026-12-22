// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import { Editor } from '@tiptap/core'
import StarterKit from '@tiptap/starter-kit'
import { Markdown } from '@tiptap/markdown'
import { ESPACE_FINE as F, ESPACE_INSECABLE as N, TypographieFrancaise } from '../lib/typographie'

function editeur(contenu = '') {
  return new Editor({
    element: document.createElement('div'),
    extensions: [
      StarterKit.configure({ bulletList: false, orderedList: false, listItem: false, listKeymap: false, code: false, codeBlock: false, link: false }),
      Markdown,
      TypographieFrancaise,
    ],
    content: contenu,
    contentType: 'markdown',
  })
}

/** Simule la frappe, caractère par caractère, en fin de document. */
function taper(ed: Editor, texte: string) {
  for (const c of texte) {
    const { view } = ed
    const pos = view.state.selection.from
    const gere = view.someProp('handleTextInput', (f) => f(view, pos, pos, c, () => view.state.tr))
    if (!gere) view.dispatch(view.state.tr.insertText(c, pos))
  }
}

describe('Markdown', () => {
  it('conserve espaces insécables, tirets et guillemets', () => {
    const md = `—${N}Tu viens${F}? dit-il.\n\n«${N}Oui${N}», répondit-elle${N}: c’est sûr…\n\n***\n\nFin *en italique*.`
    const ed = editeur(md)
    const sortie = ed.getMarkdown()
    expect(sortie).not.toContain('&nbsp;')
    expect(sortie).not.toContain('&#')
    expect(sortie).toContain(`—${N}Tu viens${F}?`)
    expect(sortie).toContain(`«${N}Oui${N}»`)
    expect(sortie).toContain('*en italique*')
    // Relire la sortie redonne le même document.
    expect(editeur(sortie).getJSON()).toEqual(ed.getJSON())
  })
})

describe('Typographie à la frappe', () => {
  it('applique les règles françaises', () => {
    const ed = editeur()
    ed.commands.focus('end')
    taper(ed, `- Tu viens ? dit-il. "Oui", c'est sûr... Quoi?! Il est 10:30: on part!`)
    expect(ed.getText()).toBe(
      `—${N}Tu viens${F}? dit-il. «${N}Oui${N}», c’est sûr… Quoi${F}?! Il est 10:30${N}: on part${F}!`,
    )
  })
})
