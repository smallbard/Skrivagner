<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog'
  import { join } from '@tauri-apps/api/path'
  import { api } from './api'
  import type { ProjectInfo } from './types'
  import { rememberProject, recentProjects, reportError } from './state.svelte'

  let { onOpen }: { onOpen: (p: ProjectInfo) => void } = $props()

  let title = $state('')
  let author = $state('')
  const recents = recentProjects()

  function folderName(t: string) {
    return t.trim().replace(/[\\/:*?"<>|]/g, '').replace(/\s+/g, ' ') || 'Roman'
  }

  async function create() {
    try {
      const parent = await open({ directory: true, title: 'Où enregistrer le roman ?' })
      if (typeof parent !== 'string') return
      const folder = await join(parent, folderName(title))
      const p = await api.createProject(folder, title, author)
      rememberProject(p)
      onOpen(p)
    } catch (e) {
      reportError(e)
    }
  }

  async function openProject(folder?: string) {
    try {
      if (!folder) {
        const choice = await open({ directory: true, title: 'Ouvrir un roman' })
        if (typeof choice !== 'string') return
        folder = choice
      }
      const p = await api.openProject(folder)
      rememberProject(p)
      onOpen(p)
    } catch (e) {
      reportError(e)
    }
  }
</script>

<main class="home">
  <h1>Skrivagner</h1>
  <p class="motto">L’atelier du romancier</p>

  <div class="columns">
    <form
      class="panel"
      onsubmit={(e) => {
        e.preventDefault()
        create()
      }}
    >
      <h2>Nouveau roman</h2>
      <label>Titre <input bind:value={title} required placeholder="Le titre de votre roman" /></label>
      <label>Auteur <input bind:value={author} placeholder="Votre nom ou pseudonyme" /></label>
      <button class="primary" disabled={!title.trim()}>Créer…</button>
    </form>

    <section class="panel">
      <h2>Reprendre</h2>
      {#if recents.length}
        <ul>
          {#each recents as r (r.folder)}
            <li>
              <button class="link" onclick={() => openProject(r.folder)} title={r.folder}>{r.title}</button>
            </li>
          {/each}
        </ul>
      {/if}
      <button onclick={() => openProject()}>Ouvrir un dossier…</button>
    </section>
  </div>
</main>

<style>
  .home {
    max-width: 760px;
    margin: 12vh auto 0;
    padding: 0 2rem;
    text-align: center;
  }
  h1 {
    font-family: var(--font-text);
    font-size: 3.2rem;
    font-weight: 400;
    margin: 0;
  }
  .motto {
    color: var(--ink-muted);
    font-style: italic;
    font-family: var(--font-text);
    margin-top: 0.3rem;
  }
  .columns {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1.5rem;
    margin-top: 3rem;
    text-align: left;
  }
  .panel {
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 1.5rem;
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
  }
  h2 {
    font-size: 1.05rem;
    margin: 0 0 0.4rem;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.85rem;
    color: var(--ink-muted);
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li .link {
    font-family: var(--font-text);
    font-size: 1.05rem;
    padding: 0.25rem 0;
  }
</style>
