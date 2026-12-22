<script lang="ts">
  import { onDestroy } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import { marked } from 'marked'
  import DOMPurify from 'dompurify'
  import { api } from './api'
  import { appState } from './state.svelte'
  import type { AiAction } from './types'

  interface Exchange {
    request: number
    prompt: string
    reply: string
    model?: string
    pending: boolean
    error?: string
  }

  let exchanges = $state<Exchange[]>([])
  let question = $state('')
  let counter = 0
  let thread: HTMLDivElement

  const unlisten = listen<{ request: number; text: string }>('ai-chunk', (e) => {
    const ex = exchanges.find((x) => x.request === e.payload.request)
    if (ex) {
      ex.reply += e.payload.text
      scrollDown()
    }
  })
  onDestroy(() => unlisten.then((f) => f()))

  function scrollDown() {
    queueMicrotask(() => thread?.scrollTo({ top: thread.scrollHeight }))
  }

  const busy = $derived(exchanges.some((e) => e.pending))

  async function ask(action: AiAction, label: string) {
    const scene = appState.scene
    if (!scene || busy) return
    const selection = scene.selection.trim() || null
    const ex: Exchange = {
      request: ++counter,
      prompt: selection ? `${label} (sur la sélection)` : label,
      reply: '',
      pending: true,
    }
    exchanges.push(ex)
    const current = exchanges[exchanges.length - 1]
    scrollDown()
    try {
      const r = await api.askAi(ex.request, action, scene.title, scene.text, selection)
      current.reply = r.refused
        ? 'L’assistant n’a pas pu répondre à cette demande.'
        : r.text
      current.model = r.model
    } catch (e) {
      current.error = String(e)
    } finally {
      current.pending = false
      scrollDown()
    }
  }

  function submitQuestion() {
    const q = question.trim()
    if (!q) return
    question = ''
    ask({ type: 'question', question: q }, q)
  }

  const render = (md: string) => DOMPurify.sanitize(marked.parse(md, { async: false }))
</script>

<section class="assistant">
  <h2>
    Assistant
    <span class="engine">{appState.settings?.ai.provider === 'local' ? 'modèle local' : 'Claude'}</span>
  </h2>
  {#if !appState.scene}
    <p class="empty">Ouvrez une scène pour solliciter l’assistant.</p>
  {:else}
    <div class="buttons">
      <button disabled={busy} onclick={() => ask({ type: 'review' }, 'Relecture')}>Relire</button>
      <button disabled={busy} onclick={() => ask({ type: 'consistency' }, 'Cohérence avec les fiches')}>Cohérence</button>
      <button disabled={busy} onclick={() => ask({ type: 'suggest' }, 'Pistes pour la suite')}>Pistes</button>
    </div>
    <p class="help">
      {appState.scene.selection.trim() ? 'La demande portera sur le passage sélectionné.' : 'La demande portera sur toute la scène.'}
    </p>
  {/if}

  <div class="thread" bind:this={thread}>
    {#each exchanges as e (e.request)}
      <div class="prompt">{e.prompt}</div>
      <div class="reply">
        {#if e.error}
          <p class="error">{e.error}</p>
        {:else if e.reply}
          <!-- Réponse convertie en HTML puis nettoyée par DOMPurify. -->
          {@html render(e.reply)}
          {#if e.model}<p class="model">{e.model}</p>{/if}
        {:else if e.pending}
          <p class="empty">L’assistant lit la scène…{appState.settings?.ai.provider === 'local' ? ' (un modèle local peut prendre un moment)' : ''}</p>
        {/if}
      </div>
    {/each}
  </div>

  {#if appState.scene}
    <form
      onsubmit={(e) => {
        e.preventDefault()
        submitQuestion()
      }}
    >
      <textarea
        rows="2"
        bind:value={question}
        placeholder="Une question sur cette scène…"
        onkeydown={(e) => {
          if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault()
            submitQuestion()
          }
        }}
      ></textarea>
      <button class="primary" disabled={busy || !question.trim()}>Envoyer</button>
    </form>
  {/if}
</section>

<style>
  .assistant {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
  }
  h2 {
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--ink-muted);
    margin: 0 0 0.6rem;
  }
  .buttons {
    display: flex;
    gap: 0.4rem;
  }
  .buttons button {
    flex: 1;
  }
  .help,
  .empty {
    font-size: 0.75rem;
    color: var(--ink-muted);
  }
  .thread {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }
  .prompt {
    font-weight: 600;
    font-size: 0.8rem;
    margin-top: 1rem;
    color: var(--accent);
  }
  .reply {
    font-size: 0.9rem;
    line-height: 1.5;
  }
  .reply :global(blockquote) {
    margin: 0.4rem 0;
    padding-left: 0.7rem;
    border-left: 2px solid var(--border);
    color: var(--ink-muted);
  }
  .reply :global(ul),
  .reply :global(ol) {
    padding-left: 1.2rem;
  }
  .engine {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
    margin-left: 0.4rem;
  }
  .model {
    font-size: 0.7rem;
    color: var(--ink-muted);
    text-align: right;
    margin: 0;
  }
  .error {
    color: var(--error);
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    margin-top: 0.6rem;
  }
  textarea {
    resize: none;
  }
</style>
