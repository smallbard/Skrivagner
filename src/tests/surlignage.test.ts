// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest'
import { Editor } from '@tiptap/core'
import StarterKit from '@tiptap/starter-kit'
import { Markdown } from '@tiptap/markdown'
import { afficherFautes, definirNoms, fauteA, Fautes, Mentions, paragraphes, retirerFaute } from '../lib/surlignage'
import type { Faute } from '../lib/types'

function editeur(md: string) {
  return new Editor({
    element: document.createElement('div'),
    extensions: [StarterKit, Markdown, Mentions, Fautes],
    content: md,
    contentType: 'markdown',
  })
}

describe('Mentions', () => {
  it('surligne noms et alias, mots entiers et casse respectée', () => {
    const ed = editeur('Jean Valjean regarda la rose.\n\nValjean et Rose partirent ; Valjeanne non.')
    definirNoms(ed, [
      { nom: 'Jean Valjean', type_fiche: 'personnages', id: 'jv' },
      { nom: 'Valjean', type_fiche: 'personnages', id: 'jv' },
      { nom: 'Rose', type_fiche: 'personnages', id: 'rose' },
    ])
    const marques = [...ed.view.dom.querySelectorAll('.mention')].map((e) => [e.textContent, (e as HTMLElement).dataset.id])
    expect(marques).toEqual([
      ['Jean Valjean', 'jv'],
      ['Valjean', 'jv'],
      ['Rose', 'rose'],
    ])
  })
})

describe('Fautes', () => {
  const faute = (paragraphe: number, debut: number, fin: number): Faute => ({
    paragraphe, debut, fin, genre: 'orthographe', message: 'Mot inconnu', suggestions: ['chat'], regle: null,
  })

  it('souligne au bon endroit, suit la frappe, et ignore un paragraphe modifié', () => {
    const ed = editeur('Un *beau* chatt.\n\nLes chiens dorts.')
    const envoyes = paragraphes(ed.state.doc).map((p) => p.texte)
    expect(envoyes).toEqual(['Un beau chatt.', 'Les chiens dorts.'])
    afficherFautes(ed, envoyes, [faute(0, 8, 13), faute(1, 11, 16)])
    expect([...ed.view.dom.querySelectorAll('.faute')].map((e) => e.textContent)).toEqual(['chatt', 'dorts'])

    // Frappe avant la faute : le soulignement suit.
    ed.commands.insertContentAt(1, 'Oh. ')
    const f = fauteA(ed.state, ed.state.doc.textContent.indexOf('chatt') + 2)
    expect(f && ed.state.doc.textBetween(f.de, f.a)).toBe('chatt')
    retirerFaute(ed, f!.de, f!.a)
    expect(ed.view.dom.querySelectorAll('.faute').length).toBe(1)

    // Résultats arrivés après une modification du paragraphe : ignorés pour celui-ci.
    afficherFautes(ed, envoyes, [faute(0, 8, 13), faute(1, 11, 16)])
    expect([...ed.view.dom.querySelectorAll('.faute')].map((e) => e.textContent)).toEqual(['dorts'])
  })
})
