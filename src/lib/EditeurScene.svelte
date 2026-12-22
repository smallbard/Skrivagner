<script lang="ts">
  import { onDestroy } from 'svelte'
  import type { Editor } from '@tiptap/core'
  import { api, differer } from './api'
  import Bulle, { type ContenuBulle } from './Bulle.svelte'
  import Editeur from './Editeur.svelte'
  import Instantanes from './Instantanes.svelte'
  import { etat, signalerErreur } from './etat.svelte'
  import {
    afficherFautes,
    definirNoms,
    fauteA,
    paragraphes,
    retirerFaute,
    type NomRepere,
  } from './surlignage'
  import { LIBELLES_STATUT, type Fiche, type Scene, type Statut } from './types'

  let { id, rafraichir }: { id: string; rafraichir: () => Promise<void> } = $props()

  let scene = $state<Scene | null>(null)
  let version = $state(0) // force la recréation de l'éditeur quand le texte est remplacé
  let detailsOuverts = $state(false)
  let versionsOuvertes = $state(false)
  let enregistre = $state(true)
  let editeur: Editor | undefined
  let instantanePris = false

  async function charger() {
    try {
      scene = await api.lireScene(id)
      etat.scene = { id, titre: scene.meta.titre, texte: scene.texte, selection: '' }
      calculer(scene.texte)
    } catch (e) {
      signalerErreur(e)
    }
  }
  charger()

  const calculer = differer(async (texte: string) => {
    etat.statsScene = await api.statistiques(texte)
  }, 300)

  const enregistrer = differer(async () => {
    if (!scene) return
    try {
      await api.ecrireScene($state.snapshot(scene))
      enregistre = true
      await rafraichir()
    } catch (e) {
      signalerErreur(e)
    }
  }, 800)

  async function modifie() {
    // Première modification de la séance : on garde le texte tel qu'il était.
    if (!instantanePris) {
      instantanePris = true
      await api.instantaneAutomatique(id).catch(() => {})
    }
    enregistre = false
    enregistrer()
  }

  function texteChange(markdown: string) {
    if (!scene) return
    scene.texte = markdown
    if (etat.scene) etat.scene.texte = markdown
    calculer(markdown)
    modifie()
    verifier()
  }

  async function corrigerTypographie() {
    if (!scene) return
    enregistrer.maintenant()
    await api.creerInstantane(id, 'Avant correction typographique').catch(() => {})
    scene.texte = await api.corrigerTypographie(scene.texte)
    version++
    texteChange(scene.texte)
  }

  async function apresRestauration() {
    versionsOuvertes = false
    instantanePris = true
    await charger()
    version++
    await rafraichir()
  }

  // -- Surlignage des noms --------------------------------------------------

  const noms = $derived<NomRepere[]>(
    etat.fiches.flatMap((f) =>
      [f.nom, ...f.alias].map((nom) => ({ nom, type_fiche: f.type_fiche, id: f.id })),
    ),
  )

  $effect(() => {
    const n = noms
    if (editeur) definirNoms(editeur, n)
  })

  function pret(e: Editor) {
    editeur = e
    definirNoms(e, noms)
    verifier.maintenant()
  }

  // -- Grammalecte ------------------------------------------------------------

  const verifier = differer(async () => {
    if (!editeur || !etat.reglages?.grammalecte.actif) return
    const envoyes = paragraphes(editeur.state.doc).map((p) => p.texte)
    try {
      const fautes = await api.verifierGrammaire(envoyes)
      if (editeur) afficherFautes(editeur, envoyes, fautes)
    } catch (e) {
      signalerErreur(e)
    }
  }, 1500)

  // -- Infobulle --------------------------------------------------------------

  let bulle = $state<{ x: number; y: number; contenu: ContenuBulle; de?: number; a?: number; fiche?: { type: string; id: string } } | null>(null)
  let minuteurFermeture: ReturnType<typeof setTimeout> | undefined
  const cacheFiches = new Map<string, Fiche>()

  function positionSous(el: Element) {
    const r = el.getBoundingClientRect()
    return { x: Math.min(r.left, window.innerWidth - 320), y: r.bottom + 6 }
  }

  async function survol(e: MouseEvent) {
    const cible = (e.target as HTMLElement).closest('.mention') as HTMLElement | null
    if (!cible) return
    clearTimeout(minuteurFermeture)
    const type = cible.dataset.type!
    const fid = cible.dataset.id!
    if (bulle?.fiche?.id === fid && bulle.fiche.type === type) return
    const cle = `${type}/${fid}`
    bulle = { ...positionSous(cible), contenu: { genre: 'fiche', fiche: cacheFiches.get(cle) ?? null }, fiche: { type, id: fid } }
    if (!cacheFiches.has(cle)) {
      try {
        const f = await api.lireFiche(type, fid)
        cacheFiches.set(cle, f)
        if (bulle?.fiche?.id === fid) bulle.contenu = { genre: 'fiche', fiche: f }
      } catch {
        bulle = null
      }
    }
  }

  function quitter(e: MouseEvent) {
    if ((e.target as HTMLElement).closest('.mention') && bulle?.contenu.genre === 'fiche') {
      minuteurFermeture = setTimeout(() => (bulle = null), 300)
    }
  }

  function clic(e: MouseEvent) {
    const cible = e.target as HTMLElement
    const mention = cible.closest('.mention') as HTMLElement | null
    if (mention && (e.ctrlKey || e.metaKey)) {
      e.preventDefault()
      ouvrirFiche(mention.dataset.type!, mention.dataset.id!)
      return
    }
    const faute = cible.closest('.faute')
    if (faute && editeur) {
      const pos = editeur.view.posAtDOM(faute, 0)
      const f = fauteA(editeur.state, pos)
      if (f) {
        bulle = { ...positionSous(faute), contenu: { genre: 'faute', faute: f.faute }, de: f.de, a: f.a }
        return
      }
    }
    if (bulle?.contenu.genre === 'faute') bulle = null
  }

  function ouvrirFiche(type: string, fid: string) {
    bulle = null
    etat.selection = { genre: 'fiche', type_fiche: type, id: fid }
  }

  function appliquer(suggestion: string) {
    if (!editeur || bulle?.de === undefined || bulle.a === undefined) return
    const { de, a } = bulle
    retirerFaute(editeur, de, a)
    editeur.chain().focus().insertContentAt({ from: de, to: a }, suggestion).run()
    bulle = null
  }

  function ignorer() {
    if (editeur && bulle?.de !== undefined && bulle.a !== undefined) retirerFaute(editeur, bulle.de, bulle.a)
    bulle = null
  }

  onDestroy(() => {
    if (!enregistre) enregistrer.maintenant()
    etat.scene = null
    etat.statsScene = null
  })
</script>

{#if scene}
  <div class={["scene", { "avec-versions": versionsOuvertes }]}>
    <article class="feuille">
      <header>
        <input
          class="titre"
          bind:value={scene.meta.titre}
          oninput={() => {
            if (etat.scene && scene) etat.scene.titre = scene.meta.titre
            modifie()
          }}
        />
        <div class="barre">
          <select bind:value={scene.meta.statut} onchange={modifie}>
            {#each Object.entries(LIBELLES_STATUT) as [valeur, libelle] (valeur)}
              <option value={valeur as Statut}>{libelle}</option>
            {/each}
          </select>
          <button class="lien" onclick={() => (detailsOuverts = !detailsOuverts)}>
            {detailsOuverts ? 'Masquer' : 'Résumé, point de vue, notes'}
          </button>
          <button class="lien" onclick={corrigerTypographie} title="Applique les règles typographiques françaises à toute la scène (un instantané est pris avant)">
            Corriger la typographie
          </button>
          <button class="lien" onclick={() => { enregistrer.maintenant(); versionsOuvertes = !versionsOuvertes }}>Versions</button>
          <span class="etat-enregistrement">{enregistre ? 'Enregistré' : 'Modifications…'}</span>
        </div>
        {#if detailsOuverts}
          <div class="details">
            <label>Résumé <textarea rows="2" bind:value={scene.meta.resume} oninput={modifie}></textarea></label>
            <div class="ligne">
              <label>Point de vue
                <select bind:value={scene.meta.point_de_vue} onchange={modifie}>
                  <option value={null}>—</option>
                  {#each etat.fiches.filter((f) => f.type_fiche === 'personnages') as p (p.id)}
                    <option value={p.id}>{p.nom}</option>
                  {/each}
                </select>
              </label>
              <label>Moment de l’histoire <input bind:value={scene.meta.moment} oninput={modifie} placeholder="ex. printemps 1832" /></label>
            </div>
            <label>Notes <textarea rows="3" bind:value={scene.meta.notes} oninput={modifie}></textarea></label>
          </div>
        {/if}
      </header>

      <!-- Les interactions clavier restent celles de l'éditeur ; la souris ajoute l'aperçu des fiches. -->
      <div class="zone-texte" role="presentation" onmouseover={survol} onmouseout={quitter} onclick={clic} onfocus={() => {}} onblur={() => {}}>
        {#key version}
          <Editeur
            contenu={scene.texte}
            surChangement={texteChange}
            surSelection={(t) => etat.scene && (etat.scene.selection = t)}
            surPret={pret}
            texteVide="Il était une fois…"
            classe="texte-roman"
          />
        {/key}
      </div>
    </article>

    {#if versionsOuvertes}
      <Instantanes scene={id} texteActuel={scene.texte} restaure={apresRestauration} fermer={() => (versionsOuvertes = false)} />
    {/if}
  </div>

  {#if bulle}
    <Bulle
      x={bulle.x}
      y={bulle.y}
      contenu={bulle.contenu}
      surEntree={() => clearTimeout(minuteurFermeture)}
      surSortie={() => bulle?.contenu.genre === 'fiche' && (bulle = null)}
      ouvrirFiche={() => bulle?.fiche && ouvrirFiche(bulle.fiche.type, bulle.fiche.id)}
      {appliquer}
      {ignorer}
    />
  {/if}
{/if}

<style>
  .scene {
    display: grid;
    grid-template-columns: 1fr;
    min-height: 100%;
  }
  .scene.avec-versions {
    grid-template-columns: 1fr 340px;
    height: 100%;
  }
  .avec-versions .feuille {
    overflow-y: auto;
  }
  .feuille {
    width: 100%;
    max-width: 42rem;
    margin: 0 auto;
    padding: 2.5rem 2rem 30vh;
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
  .barre {
    display: flex;
    align-items: center;
    gap: 1rem;
    margin: 0.6rem 0 1.8rem;
    font-size: 0.85rem;
    flex-wrap: wrap;
  }
  .etat-enregistrement {
    margin-left: auto;
    color: var(--encre-pale);
  }
  .details {
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
    margin-bottom: 2rem;
    padding: 1rem;
    background: var(--fond-panneau);
    border-radius: 8px;
  }
  .details label {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.8rem;
    color: var(--encre-pale);
    flex: 1;
  }
  .ligne {
    display: flex;
    gap: 1rem;
  }
  .zone-texte :global(.mention) {
    border-bottom: 1px dotted var(--accent);
    cursor: help;
  }
  .zone-texte :global(.faute) {
    text-decoration-line: underline;
    text-decoration-style: wavy;
    text-decoration-thickness: 1px;
    text-underline-offset: 3px;
    cursor: pointer;
  }
  .zone-texte :global(.faute-orthographe) {
    text-decoration-color: var(--erreur);
  }
  .zone-texte :global(.faute-grammaire) {
    text-decoration-color: #3a6fc4;
  }
</style>
