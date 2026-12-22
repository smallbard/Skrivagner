<script lang="ts">
  // Infobulle de l'éditeur : aperçu d'une fiche, ou faute avec ses suggestions.
  import { typeLabel } from './state.svelte'
  import type { Card, Issue } from './types'

  export type TooltipContent =
    | { kind: 'card'; card: Card | null }
    | { kind: 'issue'; issue: Issue }

  interface Props {
    x: number
    y: number
    content: TooltipContent
    onEnter?: () => void
    onLeave?: () => void
    openCard?: () => void
    apply?: (suggestion: string) => void
    ignore?: () => void
  }
  let { x, y, content, onEnter, onLeave, openCard, apply, ignore }: Props = $props()

  const fields = (f: Card) =>
    Object.entries(f.meta.fields)
      .filter(([, v]) => v.trim())
      .slice(0, 4)
</script>

<div
  class="tooltip"
  style:left="{x}px"
  style:top="{y}px"
  role="tooltip"
  onmouseenter={onEnter}
  onmouseleave={onLeave}
>
  {#if content.kind === 'card'}
    {#if content.card}
      <p class="category">{typeLabel(content.card.card_type)}</p>
      <p class="name">{content.card.meta.name}</p>
      {#if content.card.meta.aliases.length}<p class="aliases">aussi : {content.card.meta.aliases.join(', ')}</p>{/if}
      <dl>
        {#each fields(content.card) as [key, value] (key)}
          <dt>{key}</dt>
          <dd>{value.length > 160 ? value.slice(0, 160) + '…' : value}</dd>
        {/each}
      </dl>
      {#if content.card.notes.trim() && fields(content.card).length === 0}
        <p class="notes">{content.card.notes.trim().slice(0, 220)}{content.card.notes.trim().length > 220 ? '…' : ''}</p>
      {/if}
      <button class="link" onclick={openCard}>Ouvrir la fiche</button>
      <span class="hint">ou Ctrl+clic sur le nom</span>
    {:else}
      <p class="hint">Chargement…</p>
    {/if}
  {:else}
    <p class="category">{content.issue.kind === 'spelling' ? 'Orthographe' : 'Grammaire'}</p>
    <p class="message">{content.issue.message}</p>
    {#if content.issue.suggestions.length}
      <div class="suggestions">
        {#each content.issue.suggestions.slice(0, 6) as s (s)}
          <button onclick={() => apply?.(s)}>{s}</button>
        {/each}
      </div>
    {/if}
    <button class="link" onclick={ignore}>Ignorer</button>
  {/if}
</div>

<style>
  .tooltip {
    position: fixed;
    z-index: 20;
    width: 300px;
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 24px rgb(0 0 0 / 0.15);
    padding: 0.7rem 0.9rem;
    font-size: 0.85rem;
  }
  p {
    margin: 0 0 0.3rem;
  }
  .category {
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.65rem;
    color: var(--accent);
  }
  .name {
    font-family: var(--font-text);
    font-size: 1.1rem;
  }
  .aliases,
  .hint,
  .notes {
    color: var(--ink-muted);
    font-size: 0.75rem;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.15rem 0.6rem;
    margin: 0.4rem 0;
  }
  dt {
    color: var(--ink-muted);
  }
  dd {
    margin: 0;
  }
  .suggestions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin: 0.4rem 0;
  }
  .suggestions button {
    padding: 0.15rem 0.5rem;
  }
  .hint {
    margin-left: 0.5rem;
  }
</style>
