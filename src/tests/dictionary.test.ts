// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import { Editor } from '@tiptap/core'
import StarterKit from '@tiptap/starter-kit'
import { Markdown } from '@tiptap/markdown'
import { TextSelection } from '@tiptap/pm/state'
import { formatBytes, matchCase, replaceSelectedWord, singleWord } from '../lib/dictionary'

describe('singleWord', () => {
  it('reconnaît un mot seul, aux espaces près', () => {
    expect(singleWord('maison')).toBe('maison')
    expect(singleWord('  Été ')).toBe('Été')
    expect(singleWord('aujourd’hui')).toBe('aujourd’hui')
    expect(singleWord("aujourd'hui")).toBe("aujourd'hui")
    expect(singleWord('peut-être')).toBe('peut-être')
  })

  it('ignore les sélections vides ou plus longues qu’un mot', () => {
    expect(singleWord('')).toBeNull()
    expect(singleWord('   ')).toBeNull()
    expect(singleWord('la maison')).toBeNull()
    expect(singleWord('maison.')).toBeNull()
    expect(singleWord('deux\nlignes')).toBeNull()
    expect(singleWord('1832')).toBeNull()
    expect(singleWord('-tiret')).toBeNull()
    expect(singleWord('x'.repeat(80))).toBeNull()
  })
})

describe('matchCase', () => {
  it('reprend la majuscule initiale', () => {
    expect(matchCase('Maison', 'demeure')).toBe('Demeure')
    expect(matchCase('Été', 'émoi')).toBe('Émoi')
  })

  it('laisse le synonyme tel quel sinon', () => {
    expect(matchCase('maison', 'demeure')).toBe('demeure')
    expect(matchCase('maison', 'Paris')).toBe('Paris')
    expect(matchCase('Maison', '')).toBe('')
  })
})

describe('formatBytes', () => {
  it('écrit les tailles en français', () => {
    expect(formatBytes(512)).toBe('512\u00a0octets')
    expect(formatBytes(720 * 1024 * 1024)).toBe('720\u00a0Mo')
    expect(formatBytes(1.5 * 1024 ** 3)).toBe('1,5\u00a0Go')
  })
})

function editor(content: string) {
  return new Editor({
    element: document.createElement('div'),
    extensions: [StarterKit.configure({ link: false }), Markdown],
    content,
    contentType: 'markdown',
  })
}

/** Sélectionne la n-ième occurrence (à partir de 0) de `text` dans le document. */
function select(ed: Editor, text: string, nth = 0) {
  let found = -1
  let count = 0
  ed.state.doc.descendants((node, pos) => {
    if (found >= 0 || !node.isText) return
    let i = node.text!.indexOf(text)
    while (i >= 0) {
      if (count++ === nth) {
        found = pos + i
        return false
      }
      i = node.text!.indexOf(text, i + 1)
    }
  })
  if (found < 0) throw new Error(`« ${text} » introuvable`)
  ed.view.dispatch(ed.state.tr.setSelection(TextSelection.create(ed.state.doc, found, found + text.length)))
}

describe('replaceSelectedWord', () => {
  it('remplace le mot sélectionné et garde le reste du texte', () => {
    const ed = editor('La maison est *grande*.\n\nUne autre maison.')
    select(ed, 'maison')
    expect(replaceSelectedWord(ed, 'maison', 'demeure')).toBe(true)
    expect(ed.getMarkdown()).toBe('La demeure est *grande*.\n\nUne autre maison.')
  })

  it('reprend la majuscule et garde la mise en forme', () => {
    const ed = editor('*Maison* close.')
    select(ed, 'Maison')
    expect(replaceSelectedWord(ed, 'Maison', 'demeure')).toBe(true)
    expect(ed.getMarkdown()).toBe('*Demeure* close.')
  })

  it('ne remplace pas les espaces sélectionnés avec le mot', () => {
    const ed = editor('La maison est grande.')
    select(ed, 'maison ')
    expect(replaceSelectedWord(ed, 'maison', 'demeure')).toBe(true)
    expect(ed.getMarkdown()).toBe('La demeure est grande.')
  })

  it('ne fait rien si la sélection a changé', () => {
    const ed = editor('La maison est grande.')
    select(ed, 'grande')
    expect(replaceSelectedWord(ed, 'maison', 'demeure')).toBe(false)
    select(ed, 'maison est')
    expect(replaceSelectedWord(ed, 'maison', 'demeure')).toBe(false)
    expect(ed.getMarkdown()).toBe('La maison est grande.')
  })

  it('s’annule d’un coup', () => {
    const ed = editor('La maison est grande.')
    select(ed, 'maison')
    replaceSelectedWord(ed, 'maison', 'demeure')
    ed.commands.undo()
    expect(ed.getMarkdown()).toBe('La maison est grande.')
  })
})
