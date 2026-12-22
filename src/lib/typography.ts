// Typographie française pendant la frappe. Mêmes règles que `typography.rs`,
// appliquées caractère par caractère.

import { Extension } from '@tiptap/core'
import { Plugin, PluginKey } from '@tiptap/pm/state'

export const THIN_SPACE = '\u202F'
export const NO_BREAK_SPACE = '\u00A0'

const SPACES = new Set([' ', THIN_SPACE, NO_BREAK_SPACE, '\t'])
const OPENERS = new Set(['(', '[', '—', '–', '-', '\'', '’'])

export const FrenchTypography = Extension.create({
  name: 'frenchTypography',

  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: new PluginKey('frenchTypography'),
        props: {
          handleTextInput(view, from, to, text) {
            if (text.length !== 1) return false
            const { state } = view
            const $from = state.doc.resolve(from)
            // Pas de typographie dans le code.
            if ($from.parent.type.spec.code) return false
            const textBefore = $from.parent.textBetween(0, $from.parentOffset, undefined, '\ufffc')
            const previous = textBefore.at(-1)
            const marks = state.storedMarks ?? $from.marks()

            const replace = (start: number, content: string) => {
              const tr = state.tr.replaceWith(start, to, state.schema.text(content, marks))
              view.dispatch(tr.scrollIntoView())
              return true
            }
            // Retire les espaces ordinaires juste avant le curseur.
            const startWithoutSpaces = () => {
              let n = 0
              while (n < textBefore.length && textBefore.at(-1 - n) === ' ') n++
              return from - n
            }

            switch (text) {
              case '\'':
                return replace(from, '’')

              case '.':
                if (textBefore.endsWith('..')) return replace(from - 2, '…')
                return false

              case '?':
              case '!':
              case ';': {
                if (previous === undefined) return false
                if ('?!;…'.includes(previous) || previous === THIN_SPACE) return false
                return replace(startWithoutSpaces(), THIN_SPACE + text)
              }

              case ':': {
                if (previous === undefined || previous === NO_BREAK_SPACE) return false
                // « 10:30 » : pas d'espace entre deux chiffres.
                if (/\d/.test(previous)) return false
                return replace(startWithoutSpaces(), NO_BREAK_SPACE + ':')
              }

              case '"': {
                const opening =
                  previous === undefined || SPACES.has(previous) || OPENERS.has(previous)
                if (opening) return replace(from, '«' + NO_BREAK_SPACE)
                return replace(startWithoutSpaces(), NO_BREAK_SPACE + '»')
              }

              case ' ': {
                // Après « et son espace insécable, on ignore l'espace tapée.
                if (textBefore.endsWith('«' + NO_BREAK_SPACE)) return true
                // Tiret de dialogue en début de paragraphe.
                if (['-', '--', '–', '—'].includes(textBefore)) {
                  return replace(from - textBefore.length, '—' + NO_BREAK_SPACE)
                }
                // « 10: » suivi d'une espace : ce n'était pas une heure, le deux-points est une ponctuation.
                if (/\d:$/.test(textBefore)) {
                  return replace(from - 1, NO_BREAK_SPACE + ': ')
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
