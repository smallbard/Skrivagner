<script lang="ts">
  import { onDestroy } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import { marked } from 'marked'
  import DOMPurify from 'dompurify'
  import { api } from './api'
  import { etat } from './etat.svelte'
  import type { ActionIa } from './types'

  interface Echange {
    requete: number
    demande: string
    reponse: string
    modele?: string
    enCours: boolean
    erreur?: string
  }

  let echanges = $state<Echange[]>([])
  let question = $state('')
  let compteur = 0
  let fil: HTMLDivElement

  const arret = listen<{ requete: number; texte: string }>('ia-fragment', (e) => {
    const ech = echanges.find((x) => x.requete === e.payload.requete)
    if (ech) {
      ech.reponse += e.payload.texte
      defiler()
    }
  })
  onDestroy(() => arret.then((f) => f()))

  function defiler() {
    queueMicrotask(() => fil?.scrollTo({ top: fil.scrollHeight }))
  }

  const enCours = $derived(echanges.some((e) => e.enCours))

  async function demander(action: ActionIa, libelle: string) {
    const scene = etat.scene
    if (!scene || enCours) return
    const selection = scene.selection.trim() || null
    const ech: Echange = {
      requete: ++compteur,
      demande: selection ? `${libelle} (sur la sélection)` : libelle,
      reponse: '',
      enCours: true,
    }
    echanges.push(ech)
    const courant = echanges[echanges.length - 1]
    defiler()
    try {
      const r = await api.demanderIa(ech.requete, action, scene.titre, scene.texte, selection)
      courant.reponse = r.refus
        ? 'L’assistant n’a pas pu répondre à cette demande.'
        : r.texte
      courant.modele = r.modele
    } catch (e) {
      courant.erreur = String(e)
    } finally {
      courant.enCours = false
      defiler()
    }
  }

  function poser() {
    const q = question.trim()
    if (!q) return
    question = ''
    demander({ type: 'question', question: q }, q)
  }

  const rendre = (md: string) => DOMPurify.sanitize(marked.parse(md, { async: false }))
</script>

<section class="assistant">
  <h2>
    Assistant
    <span class="moteur">{etat.reglages?.ia.fournisseur === 'local' ? 'modèle local' : 'Claude'}</span>
  </h2>
  {#if !etat.scene}
    <p class="vide">Ouvrez une scène pour solliciter l’assistant.</p>
  {:else}
    <div class="boutons">
      <button disabled={enCours} onclick={() => demander({ type: 'relire' }, 'Relecture')}>Relire</button>
      <button disabled={enCours} onclick={() => demander({ type: 'coherence' }, 'Cohérence avec les fiches')}>Cohérence</button>
      <button disabled={enCours} onclick={() => demander({ type: 'suggerer' }, 'Pistes pour la suite')}>Pistes</button>
    </div>
    <p class="aide">
      {etat.scene.selection.trim() ? 'La demande portera sur le passage sélectionné.' : 'La demande portera sur toute la scène.'}
    </p>
  {/if}

  <div class="fil" bind:this={fil}>
    {#each echanges as e (e.requete)}
      <div class="demande">{e.demande}</div>
      <div class="reponse">
        {#if e.erreur}
          <p class="erreur">{e.erreur}</p>
        {:else if e.reponse}
          <!-- Réponse convertie en HTML puis nettoyée par DOMPurify. -->
          {@html rendre(e.reponse)}
          {#if e.modele}<p class="modele">{e.modele}</p>{/if}
        {:else if e.enCours}
          <p class="vide">L’assistant lit la scène…{etat.reglages?.ia.fournisseur === 'local' ? ' (un modèle local peut prendre un moment)' : ''}</p>
        {/if}
      </div>
    {/each}
  </div>

  {#if etat.scene}
    <form
      onsubmit={(e) => {
        e.preventDefault()
        poser()
      }}
    >
      <textarea
        rows="2"
        bind:value={question}
        placeholder="Une question sur cette scène…"
        onkeydown={(e) => {
          if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault()
            poser()
          }
        }}
      ></textarea>
      <button class="principal" disabled={enCours || !question.trim()}>Envoyer</button>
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
    color: var(--encre-pale);
    margin: 0 0 0.6rem;
  }
  .boutons {
    display: flex;
    gap: 0.4rem;
  }
  .boutons button {
    flex: 1;
  }
  .aide,
  .vide {
    font-size: 0.75rem;
    color: var(--encre-pale);
  }
  .fil {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }
  .demande {
    font-weight: 600;
    font-size: 0.8rem;
    margin-top: 1rem;
    color: var(--accent);
  }
  .reponse {
    font-size: 0.9rem;
    line-height: 1.5;
  }
  .reponse :global(blockquote) {
    margin: 0.4rem 0;
    padding-left: 0.7rem;
    border-left: 2px solid var(--bordure);
    color: var(--encre-pale);
  }
  .reponse :global(ul),
  .reponse :global(ol) {
    padding-left: 1.2rem;
  }
  .moteur {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
    margin-left: 0.4rem;
  }
  .modele {
    font-size: 0.7rem;
    color: var(--encre-pale);
    text-align: right;
    margin: 0;
  }
  .erreur {
    color: var(--erreur);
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
