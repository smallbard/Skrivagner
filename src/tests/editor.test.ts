// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import { Editor } from '@tiptap/core'
import StarterKit from '@tiptap/starter-kit'
import { Markdown } from '@tiptap/markdown'
import { THIN_SPACE as F, NO_BREAK_SPACE as N, FrenchTypography } from '../lib/typography'

function editor(content = '') {
  return new Editor({
    element: document.createElement('div'),
    extensions: [
      StarterKit.configure({ bulletList: false, orderedList: false, listItem: false, listKeymap: false, code: false, codeBlock: false, link: false }),
      Markdown,
      FrenchTypography,
    ],
    content,
    contentType: 'markdown',
  })
}

/** Simule la frappe, caractère par caractère, en fin de document. */
function type(ed: Editor, text: string) {
  for (const c of text) {
    const { view } = ed
    const pos = view.state.selection.from
    const handled = view.someProp('handleTextInput', (f) => f(view, pos, pos, c, () => view.state.tr))
    if (!handled) view.dispatch(view.state.tr.insertText(c, pos))
  }
}

describe('Markdown', () => {
  it('keeps no-break spaces, dashes and quotes', () => {
    const md = `—${N}Tu viens${F}? dit-il.\n\n«${N}Oui${N}», répondit-elle${N}: c’est sûr…\n\n***\n\nFin *en italique*.`
    const ed = editor(md)
    const output = ed.getMarkdown()
    expect(output).not.toContain('&nbsp;')
    expect(output).not.toContain('&#')
    expect(output).toContain(`—${N}Tu viens${F}?`)
    expect(output).toContain(`«${N}Oui${N}»`)
    expect(output).toContain('*en italique*')
    // Relire la sortie redonne le même document.
    expect(editor(output).getJSON()).toEqual(ed.getJSON())
  })
})

describe('Typography while typing', () => {
  it('applies French rules', () => {
    const ed = editor()
    ed.commands.focus('end')
    type(ed, `- Tu viens ? dit-il. "Oui", c'est sûr... Quoi?! Il est 10:30: on part!`)
    expect(ed.getText()).toBe(
      `—${N}Tu viens${F}? dit-il. «${N}Oui${N}», c’est sûr… Quoi${F}?! Il est 10:30${N}: on part${F}!`,
    )
  })
})
