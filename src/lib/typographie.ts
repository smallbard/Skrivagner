// Typographie française pendant la frappe. Mêmes règles que `typographie.rs`,
// appliquées caractère par caractère.

import { Extension } from '@tiptap/core'
import { Plugin, PluginKey } from '@tiptap/pm/state'

export const ESPACE_FINE = '\u202F'
export const ESPACE_INSECABLE = '\u00A0'

const ESPACES = new Set([' ', ESPACE_FINE, ESPACE_INSECABLE, '\t'])
const OUVRANTS = new Set(['(', '[', '—', '–', '-', '\'', '’'])

export const TypographieFrancaise = Extension.create({
  name: 'typographieFrancaise',

  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: new PluginKey('typographieFrancaise'),
        props: {
          handleTextInput(view, from, to, text) {
            if (text.length !== 1) return false
            const { state } = view
            const $from = state.doc.resolve(from)
            // Pas de typographie dans le code.
            if ($from.parent.type.spec.code) return false
            const avantTexte = $from.parent.textBetween(0, $from.parentOffset, undefined, '\ufffc')
            const precedent = avantTexte.at(-1)
            const marks = state.storedMarks ?? $from.marks()

            const remplacer = (debut: number, contenu: string) => {
              const tr = state.tr.replaceWith(debut, to, state.schema.text(contenu, marks))
              view.dispatch(tr.scrollIntoView())
              return true
            }
            // Retire les espaces ordinaires juste avant le curseur.
            const debutSansEspaces = () => {
              let n = 0
              while (n < avantTexte.length && avantTexte.at(-1 - n) === ' ') n++
              return from - n
            }

            switch (text) {
              case '\'':
                return remplacer(from, '’')

              case '.':
                if (avantTexte.endsWith('..')) return remplacer(from - 2, '…')
                return false

              case '?':
              case '!':
              case ';': {
                if (precedent === undefined) return false
                if ('?!;…'.includes(precedent) || precedent === ESPACE_FINE) return false
                return remplacer(debutSansEspaces(), ESPACE_FINE + text)
              }

              case ':': {
                if (precedent === undefined || precedent === ESPACE_INSECABLE) return false
                // « 10:30 » : pas d'espace entre deux chiffres.
                if (/\d/.test(precedent)) return false
                return remplacer(debutSansEspaces(), ESPACE_INSECABLE + ':')
              }

              case '"': {
                const ouvrant =
                  precedent === undefined || ESPACES.has(precedent) || OUVRANTS.has(precedent)
                if (ouvrant) return remplacer(from, '«' + ESPACE_INSECABLE)
                return remplacer(debutSansEspaces(), ESPACE_INSECABLE + '»')
              }

              case ' ': {
                // Après « et son espace insécable, on ignore l'espace tapée.
                if (avantTexte.endsWith('«' + ESPACE_INSECABLE)) return true
                // Tiret de dialogue en début de paragraphe.
                if (['-', '--', '–', '—'].includes(avantTexte)) {
                  return remplacer(from - avantTexte.length, '—' + ESPACE_INSECABLE)
                }
                // « 10: » suivi d'une espace : ce n'était pas une heure, le deux-points est une ponctuation.
                if (/\d:$/.test(avantTexte)) {
                  return remplacer(from - 1, ESPACE_INSECABLE + ': ')
                }
                return false
              }
            }
            return false
          },
        },
      }),
    ]
  },
})
