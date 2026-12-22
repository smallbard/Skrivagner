<script lang="ts">
  import { onDestroy } from 'svelte'
  import { api, differer } from './api'
  import Editeur from './Editeur.svelte'
  import { libelleType, signalerErreur } from './etat.svelte'
  import type { Fiche } from './types'

  let { typeFiche, id, rafraichir }: { typeFiche: string; id: string; rafraichir: () => Promise<void> } =
    $props()

  let fiche = $state<Fiche | null>(null)
  let alias = $state('')
  let nouveauChamp = $state('')
  let enregistre = $state(true)

  async function charger() {
    try {
      fiche = await api.lireFiche(typeFiche, id)
      alias = fiche.meta.alias.join(', ')
    } catch (e) {
      signalerErreur(e)
    }
  }
  charger()

  const enregistrer = differer(async () => {
    if (!fiche) return
    fiche.meta.alias = alias
      .split(',')
      .map((a) => a.trim())
      .filter(Boolean)
    try {
      await api.ecrireFiche($state.snapshot(fiche))
      enregistre = true
      await rafraichir()
    } catch (e) {
      signalerErreur(e)
    }
  }, 800)

  function modifie() {
    enregistre = false
    enregistrer()
  }

  function ajouterChamp() {
    const nom = nouveauChamp.trim()
    if (!fiche || !nom || nom in fiche.meta.champs) return
    fiche.meta.champs[nom] = ''
    nouveauChamp = ''
    modifie()
  }

  function retirerChamp(nom: string) {
    if (!fiche) return
    delete fiche.meta.champs[nom]
    modifie()
  }

  function ajusterHauteur(el: HTMLTextAreaElement) {
    const ajuster = () => {
      el.style.height = 'auto'
      el.style.height = el.scrollHeight + 'px'
    }
    ajuster()
    el.addEventListener('input', ajuster)
    return () => el.removeEventListener('input', ajuster)
  }

  onDestroy(() => {
    if (!enregistre) enregistrer.maintenant()
  })
</script>

{#if fiche}
  <article class="fiche">
    <p class="categorie">{libelleType(fiche.type_fiche)}</p>
    <input class="titre" bind:value={fiche.meta.nom} oninput={modifie} />
    <label class="alias">
      Aussi appelé
      <input bind:value={alias} oninput={modifie} placeholder="Surnoms, titres, diminutifs… séparés par des virgules" />
    </label>
    <p class="aide">Le nom et ces alias servent à repérer l’élément dans le texte.</p>

    <dl>
      {#each Object.keys(fiche.meta.champs) as nom (nom)}
        <div class="champ">
          <dt>
            {nom}
            <button class="icone" title="Retirer ce champ" onclick={() => retirerChamp(nom)}>×</button>
          </dt>
          <dd><textarea rows="1" {@attach ajusterHauteur} bind:value={fiche.meta.champs[nom]} oninput={modifie}></textarea></dd>
        </div>
      {/each}
    </dl>
    <form
      class="nouveau-champ"
      onsubmit={(e) => {
        e.preventDefault()
        ajouterChamp()
      }}
    >
      <input bind:value={nouveauChamp} placeholder="Ajouter un champ…" />
    </form>

    <h3>Notes</h3>
    <div class="notes">
      <Editeur
        contenu={fiche.notes}
        surChangement={(md) => {
          if (fiche) fiche.notes = md
          modifie()
        }}
        texteVide="Tout ce que vous savez de cet élément…"
      />
    </div>
    <p class="etat-enregistrement">{enregistre ? 'Enregistré' : 'Modifications…'}</p>
  </article>
{/if}

<style>
  .fiche {
    max-width: 42rem;
    margin: 0 auto;
    padding: 2.5rem 2rem 20vh;
  }
  .categorie {
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.75rem;
    color: var(--accent);
    margin: 0;
  }
  .titre {
    width: 100%;
    font-family: var(--police-texte);
    font-size: 1.9rem;
    border: none;
    background: none;
    padding: 0;
    outline: none;
  }
  .alias {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin-top: 0.8rem;
    font-size: 0.85rem;
    color: var(--encre-pale);
  }
  .alias input {
    flex: 1;
  }
  .aide {
    font-size: 0.75rem;
    color: var(--encre-pale);
    margin: 0.3rem 0 1.5rem;
  }
  dl {
    margin: 0;
  }
  .champ {
    display: grid;
    grid-template-columns: 9rem 1fr;
    gap: 1rem;
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--bordure);
  }
  dt {
    font-size: 0.85rem;
    color: var(--encre-pale);
    padding-top: 0.4rem;
    display: flex;
    justify-content: space-between;
  }
  dt .icone {
    visibility: hidden;
  }
  .champ:hover dt .icone {
    visibility: visible;
  }
  dd {
    margin: 0;
  }
  dd textarea {
    width: 100%;
    border: none;
    background: none;
    resize: none;
    font-family: var(--police-texte);
    font-size: 1rem;
    overflow: hidden;
  }
  .nouveau-champ input {
    margin-top: 0.6rem;
    border-style: dashed;
    width: 9rem;
  }
  h3 {
    margin: 2rem 0 0.6rem;
    font-size: 0.85rem;
    color: var(--encre-pale);
    font-weight: 600;
  }
  .notes {
    font-family: var(--police-texte);
    min-height: 8rem;
  }
  .etat-enregistrement {
    font-size: 0.75rem;
    color: var(--encre-pale);
    text-align: right;
  }
</style>
