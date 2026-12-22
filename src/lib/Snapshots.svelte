<script lang="ts">
  // Versions d'une scène : liste, comparaison avec le texte actuel, restauration.
  import { ask } from '@tauri-apps/plugin-dialog'
  import { diffWords } from 'diff'
  import { api } from './api'
  import { reportError } from './state.svelte'
  import type { Snapshot, SnapshotView } from './types'

  interface Props {
    scene: string
    currentText: string
    /** Appelé après une restauration, pour recharger la scène. */
    onRestore: () => void
    close: () => void
  }
  let { scene, currentText, onRestore, close }: Props = $props()

  let list = $state<SnapshotView[]>([])
  let chosen = $state<Snapshot | null>(null)
  let name = $state('')

  async function load() {
    try {
      list = await api.listSnapshots(scene)
    } catch (e) {
      reportError(e)
    }
  }
  load()

  async function create() {
    try {
      await api.createSnapshot(scene, name)
      name = ''
      await load()
    } catch (e) {
      reportError(e)
    }
  }

  async function show(v: SnapshotView) {
    try {
      chosen = await api.readSnapshot(scene, v.id)
    } catch (e) {
      reportError(e)
    }
  }

  async function restore() {
    if (!chosen) return
    const ok = await ask(
      `Remplacer le texte actuel par « ${chosen.view.name} » ? Le texte actuel sera conservé dans un nouvel instantané.`,
      { title: 'Restaurer', kind: 'warning' },
    )
    if (!ok) return
    try {
      await api.restoreSnapshot(scene, chosen.view.id)
      onRestore()
    } catch (e) {
      reportError(e)
    }
  }

  async function remove(v: SnapshotView) {
    if (!(await ask(`Supprimer définitivement l’instantané « ${v.name} » ?`, { kind: 'warning' }))) return
    try {
      await api.deleteSnapshot(scene, v.id)
      if (chosen?.view.id === v.id) chosen = null
      await load()
    } catch (e) {
      reportError(e)
    }
  }

  const date = (d: string) =>
    new Date(d).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

  // Différences : de l'instantané (ancien) vers le texte actuel (nouveau).
  const differences = $derived(chosen ? diffWords(chosen.text.trim(), currentText.trim()) : [])
</script>

<aside class="snapshots">
  <header>
    <h3>Versions de la scène</h3>
    <button class="icon" onclick={close} title="Fermer">×</button>
  </header>
  <form
    onsubmit={(e) => {
      e.preventDefault()
      create()
    }}
  >
    <input bind:value={name} placeholder="Nom (ex. avant réécriture)" />
    <button>Prendre un instantané</button>
  </form>
  <div class="body">
    <ul>
      {#each list as v (v.id)}
        <li class={{ chosen: chosen?.view.id === v.id }}>
          <button class="entry" onclick={() => show(v)}>
            <span class="name">{v.name}</span>
            <span class="date">{date(v.date)} · {v.words} mots</span>
          </button>
          <button class="icon" title="Supprimer" onclick={() => remove(v)}>×</button>
        </li>
      {:else}
        <li class="empty">Aucun instantané. Une sauvegarde automatique est prise quand vous reprenez une scène.</li>
      {/each}
    </ul>
    {#if chosen}
      <div class="preview">
        <p class="legend">
          <span class="removed">supprimé depuis</span> · <span class="added">ajouté depuis</span>
        </p>
        <div class="text">
          {#each differences as d, i (i)}
            {#if d.added}<ins>{d.value}</ins>{:else if d.removed}<del>{d.value}</del>{:else}{d.value}{/if}
          {/each}
        </div>
        <button class="primary" onclick={restore}>Restaurer cette version</button>
      </div>
    {/if}
  </div>
</aside>

<style>
  .snapshots {
    display: flex;
    flex-direction: column;
    height: 100%;
    border-left: 1px solid var(--border);
    background: var(--bg-panel);
    padding: 1rem;
    gap: 0.6rem;
    min-height: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
  }
  h3 {
    margin: 0;
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--ink-muted);
  }
  form {
    display: flex;
    gap: 0.4rem;
  }
  form input {
    flex: 1;
    min-width: 0;
  }
  .body {
    overflow-y: auto;
    min-height: 0;
    flex: 1;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    border-radius: 6px;
  }
  li:hover {
    background: var(--hover);
  }
  li.chosen {
    background: var(--selection);
  }
  .entry {
    flex: 1;
    text-align: left;
    border: none;
    background: none;
    display: flex;
    flex-direction: column;
    padding: 0.35rem 0.5rem;
  }
  .date,
  .empty,
  .legend {
    font-size: 0.75rem;
    color: var(--ink-muted);
  }
  .preview {
    margin-top: 1rem;
  }
  .text {
    font-family: var(--font-text);
    font-size: 0.9rem;
    line-height: 1.5;
    white-space: pre-wrap;
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 0.7rem;
    margin-bottom: 0.6rem;
  }
  ins,
  .added {
    background: color-mix(in srgb, var(--status-done) 30%, transparent);
    text-decoration: none;
  }
  del,
  .removed {
    background: color-mix(in srgb, var(--error) 25%, transparent);
  }
</style>
