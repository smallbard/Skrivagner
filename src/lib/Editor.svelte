<script lang="ts">
  // Éditeur de texte riche, lu et écrit en Markdown.
  import { onDestroy, onMount } from 'svelte'
  import { Editor } from '@tiptap/core'
  import StarterKit from '@tiptap/starter-kit'
  import { Markdown } from '@tiptap/markdown'
  import Placeholder from '@tiptap/extension-placeholder'
  import { FrenchTypography } from './typography'
  import { Issues, Mentions } from './highlighting'

  interface Props {
    content: string
    onChange: (markdown: string) => void
    onSelect?: (text: string) => void
    placeholder?: string
    extraClass?: string
    /** Appelé une fois l'éditeur créé. */
    onReady?: (editor: Editor) => void
  }
  let {
    content,
    onChange,
    onSelect,
    placeholder = 'Écrivez ici…',
    extraClass = '',
    onReady,
  }: Props = $props()

  let element: HTMLDivElement
  let editor: Editor | undefined

  onMount(() => {
    editor = new Editor({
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
        Placeholder.configure({ placeholder }),
        FrenchTypography,
        Mentions,
        Issues,
      ],
      content,
      contentType: 'markdown',
      editorProps: {
        attributes: { class: `prose ${extraClass}`, spellcheck: 'true', lang: 'fr' },
      },
      onUpdate: ({ editor }) => onChange(editor.getMarkdown()),
      onSelectionUpdate: ({ editor }) => {
        const { from, to } = editor.state.selection
        onSelect?.(editor.state.doc.textBetween(from, to, '\n'))
      },
    })
    onReady?.(editor)
  })

  onDestroy(() => editor?.destroy())

  export function focus() {
    editor?.commands.focus()
  }
</script>

<div class="editor" bind:this={element}></div>

<style>
  .editor {
    height: 100%;
  }
  .editor :global(.tiptap) {
    outline: none;
    min-height: 100%;
  }
  .editor :global(.tiptap p.is-editor-empty:first-child::before) {
    content: attr(data-placeholder);
    color: var(--ink-muted);
    font-style: italic;
    float: left;
    height: 0;
    pointer-events: none;
  }
</style>
