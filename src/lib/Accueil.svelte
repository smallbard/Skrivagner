<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog'
  import { join } from '@tauri-apps/api/path'
  import { api } from './api'
  import type { InfosProjet } from './types'
  import { memoriserProjet, projetsRecents, signalerErreur } from './etat.svelte'

  let { surOuverture }: { surOuverture: (p: InfosProjet) => void } = $props()

  let titre = $state('')
  let auteur = $state('')
  const recents = projetsRecents()

  function nomDeDossier(t: string) {
    return t.trim().replace(/[\\/:*?"<>|]/g, '').replace(/\s+/g, ' ') || 'Roman'
  }

  async function creer() {
    try {
      const parent = await open({ directory: true, title: 'Où enregistrer le roman ?' })
      if (typeof parent !== 'string') return
      const dossier = await join(parent, nomDeDossier(titre))
      const p = await api.creerProjet(dossier, titre, auteur)
      memoriserProjet(p)
      surOuverture(p)
    } catch (e) {
      signalerErreur(e)
    }
  }

  async function ouvrir(dossier?: string) {
    try {
      if (!dossier) {
        const choix = await open({ directory: true, title: 'Ouvrir un roman' })
        if (typeof choix !== 'string') return
        dossier = choix
      }
      const p = await api.ouvrirProjet(dossier)
      memoriserProjet(p)
      surOuverture(p)
    } catch (e) {
      signalerErreur(e)
    }
  }
</script>

<main class="accueil">
  <h1>Skrivagner</h1>
  <p class="devise">L’atelier du romancier</p>

  <div class="colonnes">
    <form
      class="carte"
      onsubmit={(e) => {
        e.preventDefault()
        creer()
      }}
    >
      <h2>Nouveau roman</h2>
      <label>Titre <input bind:value={titre} required placeholder="Le titre de votre roman" /></label>
      <label>Auteur <input bind:value={auteur} placeholder="Votre nom ou pseudonyme" /></label>
      <button class="principal" disabled={!titre.trim()}>Créer…</button>
    </form>

    <section class="carte">
      <h2>Reprendre</h2>
      {#if recents.length}
        <ul>
          {#each recents as r (r.dossier)}
            <li>
              <button class="lien" onclick={() => ouvrir(r.dossier)} title={r.dossier}>{r.titre}</button>
            </li>
          {/each}
        </ul>
      {/if}
      <button onclick={() => ouvrir()}>Ouvrir un dossier…</button>
    </section>
  </div>
</main>

<style>
  .accueil {
    max-width: 760px;
    margin: 12vh auto 0;
    padding: 0 2rem;
    text-align: center;
  }
  h1 {
    font-family: var(--police-texte);
    font-size: 3.2rem;
    font-weight: 400;
    margin: 0;
  }
  .devise {
    color: var(--encre-pale);
    font-style: italic;
    font-family: var(--police-texte);
    margin-top: 0.3rem;
  }
  .colonnes {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1.5rem;
    margin-top: 3rem;
    text-align: left;
  }
  .carte {
    background: var(--papier);
    border: 1px solid var(--bordure);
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
    color: var(--encre-pale);
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  li .lien {
    font-family: var(--police-texte);
    font-size: 1.05rem;
    padding: 0.25rem 0;
  }
</style>
