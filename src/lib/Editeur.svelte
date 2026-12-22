<script lang="ts">
  // Éditeur de texte riche, lu et écrit en Markdown.
  import { onDestroy, onMount } from 'svelte'
  import { Editor } from '@tiptap/core'
  import StarterKit from '@tiptap/starter-kit'
  import { Markdown } from '@tiptap/markdown'
  import Placeholder from '@tiptap/extension-placeholder'
  import { TypographieFrancaise } from './typographie'
  import { Fautes, Mentions } from './surlignage'

  interface Props {
    contenu: string
    surChangement: (markdown: string) => void
    surSelection?: (texte: string) => void
    texteVide?: string
    classe?: string
    /** Appelé une fois l'éditeur créé. */
    surPret?: (editeur: Editor) => void
  }
  let {
    contenu,
    surChangement,
    surSelection,
    texteVide = 'Écrivez ici…',
    classe = '',
    surPret,
  }: Props = $props()

  let element: HTMLDivElement
  let editeur: Editor | undefined

  onMount(() => {
    editeur = new Editor({
      element,
      extensions: [
        StarterKit.configure({
          // Un roman n'a pas de listes ni de code : « - » en début de ligne est un dialogue.
          bulletList: false,
          orderedList: false,
          listItem: false,
          listKeymap: false,
          code: false,
          codeBlock: false,
          link: false,
          heading: { levels: [2, 3] },
        }),
        Markdown,
        Placeholder.configure({ placeholder: texteVide }),
        TypographieFrancaise,
        Mentions,
        Fautes,
      ],
      content: contenu,
      contentType: 'markdown',
      editorProps: {
        attributes: { class: `prose ${classe}`, spellcheck: 'true', lang: 'fr' },
      },
      onUpdate: ({ editor }) => surChangement(editor.getMarkdown()),
      onSelectionUpdate: ({ editor }) => {
        const { from, to } = editor.state.selection
        surSelection?.(editor.state.doc.textBetween(from, to, '\n'))
      },
    })
    surPret?.(editeur)
  })

  onDestroy(() => editeur?.destroy())

  export function focus() {
    editeur?.commands.focus()
  }
</script>

<div class="editeur" bind:this={element}></div>

<style>
  .editeur {
    height: 100%;
  }
  .editeur :global(.tiptap) {
    outline: none;
    min-height: 100%;
  }
  .editeur :global(.tiptap p.is-editor-empty:first-child::before) {
    content: attr(data-placeholder);
    color: var(--encre-pale);
    font-style: italic;
    float: left;
    height: 0;
    pointer-events: none;
  }
</style>
