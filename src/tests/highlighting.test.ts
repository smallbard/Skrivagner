// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import { Editor } from '@tiptap/core'
import StarterKit from '@tiptap/starter-kit'
import { Markdown } from '@tiptap/markdown'
import { showIssues, setNames, issueAt, Issues, Mentions, paragraphs, removeIssue } from '../lib/highlighting'
import type { Issue } from '../lib/types'

function editor(md: string) {
  return new Editor({
    element: document.createElement('div'),
    extensions: [StarterKit, Markdown, Mentions, Issues],
    content: md,
    contentType: 'markdown',
  })
}

describe('Mentions', () => {
  it('highlights names and aliases, whole words, case-sensitive', () => {
    const ed = editor('Jean Valjean regarda la rose.\n\nValjean et Rose partirent ; Valjeanne non.')
    setNames(ed, [
      { name: 'Jean Valjean', card_type: 'characters', id: 'jv' },
      { name: 'Valjean', card_type: 'characters', id: 'jv' },
      { name: 'Rose', card_type: 'characters', id: 'rose' },
    ])
    const marks = [...ed.view.dom.querySelectorAll('.mention')].map((e) => [e.textContent, (e as HTMLElement).dataset.id])
    expect(marks).toEqual([
      ['Jean Valjean', 'jv'],
      ['Valjean', 'jv'],
      ['Rose', 'rose'],
    ])
  })
})

describe('Issues', () => {
  const issue = (paragraph: number, start: number, end: number): Issue => ({
    paragraph, start, end, kind: 'spelling', message: 'Mot inconnu', suggestions: ['chat'], rule: null,
  })

  it('underlines in the right place, follows typing, and ignores a modified paragraph', () => {
    const ed = editor('Un *beau* chatt.\n\nLes chiens dorts.')
    const sent = paragraphs(ed.state.doc).map((p) => p.text)
    expect(sent).toEqual(['Un beau chatt.', 'Les chiens dorts.'])
    showIssues(ed, sent, [issue(0, 8, 13), issue(1, 11, 16)])
    expect([...ed.view.dom.querySelectorAll('.issue')].map((e) => e.textContent)).toEqual(['chatt', 'dorts'])

    // Frappe avant la faute : le soulignement suit.
    ed.commands.insertContentAt(1, 'Oh. ')
    const f = issueAt(ed.state, ed.state.doc.textContent.indexOf('chatt') + 2)
    expect(f && ed.state.doc.textBetween(f.from, f.to)).toBe('chatt')
    removeIssue(ed, f!.from, f!.to)
    expect(ed.view.dom.querySelectorAll('.issue').length).toBe(1)

    // Résultats arrivés après une modification du paragraphe : ignorés pour celui-ci.
    showIssues(ed, sent, [issue(0, 8, 13), issue(1, 11, 16)])
    expect([...ed.view.dom.querySelectorAll('.issue')].map((e) => e.textContent)).toEqual(['dorts'])
  })
})
