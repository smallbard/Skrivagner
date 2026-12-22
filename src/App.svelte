<script lang="ts">
  import { api } from './lib/api'
  import Accueil from './lib/Accueil.svelte'
  import Assistant from './lib/Assistant.svelte'
  import EditeurFiche from './lib/EditeurFiche.svelte'
  import EditeurScene from './lib/EditeurScene.svelte'
  import Navigateur from './lib/Navigateur.svelte'
  import Presences from './lib/Presences.svelte'
  import Reglages from './lib/Reglages.svelte'
  import VueChronologie from './lib/VueChronologie.svelte'
  import VueTableau from './lib/VueTableau.svelte'
  import { save } from '@tauri-apps/plugin-dialog'
  import { etat, formaterNombre, signalerErreur } from './lib/etat.svelte'
  import type { FormatExport, InfosProjet, Vue } from './lib/types'

  let reglagesOuverts = $state(false)
  let menuExport = $state(false)
  let exportEnCours = $state('')

  api.lireReglages().then((r) => {
    etat.reglages = r
  }, signalerErreur)

  const VUES: [Vue, string][] = [
    ['ecriture', 'Écriture'],
    ['tableau', 'Tableau'],
    ['chronologie', 'Chronologie'],
  ]

  const FORMATS: { format: FormatExport; libelle: string; extension: string; filtre: string }[] = [
    { format: 'pdf', libelle: 'PDF (format roman)', extension: 'pdf', filtre: 'PDF' },
    { format: 'epub', libelle: 'EPUB (liseuse)', extension: 'epub', filtre: 'EPUB' },
    { format: 'docx', libelle: 'Word (mise en page roman)', extension: 'docx', filtre: 'Word' },
    { format: 'manuscrit', libelle: 'Manuscrit pour éditeur (Word)', extension: 'docx', filtre: 'Word' },
    { format: 'markdown', libelle: 'Markdown (un seul fichier)', extension: 'md', filtre: 'Markdown' },
  ]

  async function exporter(f: (typeof FORMATS)[number]) {
    menuExport = false
    if (!etat.projet) return
    const suffixe = f.format === 'manuscrit' ? ' - manuscrit' : ''
    const destination = await save({
      title: 'Exporter le roman',
      defaultPath: `${etat.projet.titre}${suffixe}.${f.extension}`,
      filters: [{ name: f.filtre, extensions: [f.extension] }],
    })
    if (!destination) return
    exportEnCours = `Export ${f.libelle}…`
    try {
      await api.exporter(f.format, destination)
      exportEnCours = `Exporté : ${destination}`
      setTimeout(() => (exportEnCours = ''), 5000)
    } catch (e) {
      exportEnCours = ''
      signalerErreur(e)
    }
  }

  async function rafraichir() {
    try {
      const [arbre, fiches, stats] = await Promise.all([
        api.arbre(),
        api.listerFiches(),
        api.statistiquesRoman(),
      ])
      etat.arbre = arbre
      etat.fiches = fiches
      etat.statsRoman = stats
    } catch (e) {
      signalerErreur(e)
    }
  }

  async function ouvert(p: InfosProjet) {
    etat.projet = p
    etat.selection = null
    await rafraichir()
    const premiere = etat.arbre.flatMap((c) => c.scenes)[0]
    if (premiere) etat.selection = { genre: 'scene', id: premiere.id }
  }

  function fermer() {
    etat.selection = null
    etat.vue = 'ecriture'
    etat.projet = null
  }

  const feuillets = (f: number) => f.toLocaleString('fr-FR', { maximumFractionDigits: 1 })
</script>

{#if !etat.projet}
  <Accueil surOuverture={ouvert} />
{:else}
  <div class="atelier">
    <header class="entete">
      <button class="lien" onclick={fermer} title="Revenir à l’accueil">←</button>
      <strong>{etat.projet.titre}</strong>
      {#if etat.projet.auteur}<span class="auteur">{etat.projet.auteur}</span>{/if}
      <nav class="vues">
        {#each VUES as [v, libelle] (v)}
          <button class={{ actif: etat.vue === v }} onclick={() => (etat.vue = v)}>{libelle}</button>
        {/each}
      </nav>
      <div class="menu">
        <button onclick={() => (menuExport = !menuExport)}>Exporter ▾</button>
        {#if menuExport}
          <ul class="deroulant">
            {#each FORMATS as f (f.format)}
              <li><button onclick={() => exporter(f)}>{f.libelle}</button></li>
            {/each}
          </ul>
        {/if}
      </div>
      <button onclick={() => (reglagesOuverts = true)} title="Réglages">Réglages</button>
    </header>

    <aside class="gauche">
      <Navigateur {rafraichir} />
    </aside>

    <main class="centre">
      {#if etat.vue === 'tableau'}
        <VueTableau {rafraichir} />
      {:else if etat.vue === 'chronologie'}
        <VueChronologie />
      {:else if etat.selection?.genre === 'scene'}
        {#key etat.selection.id}
          <EditeurScene id={etat.selection.id} {rafraichir} />
        {/key}
      {:else if etat.selection?.genre === 'fiche'}
        {#key etat.selection.type_fiche + '/' + etat.selection.id}
          <EditeurFiche typeFiche={etat.selection.type_fiche} id={etat.selection.id} {rafraichir} />
        {/key}
      {:else}
        <div class="invitation">
          {#if etat.arbre.length === 0}
            <p>Commencez par créer un chapitre dans la colonne de gauche.</p>
          {:else}
            <p>Choisissez une scène ou une fiche.</p>
          {/if}
        </div>
      {/if}
    </main>

    <aside class="droite">
      <Presences />
      <Assistant />
    </aside>

    <footer class="pied">
      {#if etat.statsScene}
        <span>Scène : {formaterNombre(etat.statsScene.mots)} mots · {formaterNombre(etat.statsScene.signes)} signes · {feuillets(etat.statsScene.feuillets)} feuillets</span>
      {/if}
      {#if exportEnCours}<span>{exportEnCours}</span>{/if}
      {#if etat.statsRoman}
        <span class="total">Roman : {formaterNombre(etat.statsRoman.mots)} mots · {feuillets(etat.statsRoman.feuillets)} feuillets</span>
      {/if}
    </footer>
  </div>
{/if}

{#if reglagesOuverts}
  <Reglages fermer={() => (reglagesOuverts = false)} />
{/if}

{#if etat.erreur}
  <div class="alerte" role="alert">{etat.erreur}</div>
{/if}

<style>
  .atelier {
    display: grid;
    grid-template-columns: 260px 1fr 320px;
    grid-template-rows: auto 1fr auto;
    grid-template-areas:
      'entete entete entete'
      'gauche centre droite'
      'pied pied pied';
    height: 100vh;
  }
  .entete {
    grid-area: entete;
    display: flex;
    align-items: center;
    gap: 0.8rem;
    padding: 0.5rem 1rem;
    border-bottom: 1px solid var(--bordure);
    background: var(--fond-panneau);
  }
  .entete strong {
    font-family: var(--police-texte);
    font-weight: 600;
  }
  .auteur {
    color: var(--encre-pale);
    font-size: 0.85rem;
  }
  .vues {
    margin-left: auto;
    display: flex;
    border: 1px solid var(--bordure);
    border-radius: 6px;
    overflow: hidden;
  }
  .vues button {
    border: none;
    border-radius: 0;
    padding: 0.25rem 0.8rem;
    font-size: 0.85rem;
  }
  .vues button.actif {
    background: var(--selection);
  }
  .entete > button,
  .menu > button {
    font-size: 0.85rem;
    padding: 0.25rem 0.7rem;
  }
  .menu {
    position: relative;
  }
  .deroulant {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 5;
    list-style: none;
    margin: 0;
    padding: 0.3rem;
    background: var(--papier);
    border: 1px solid var(--bordure);
    border-radius: 8px;
    box-shadow: 0 6px 24px rgb(0 0 0 / 0.12);
    min-width: 240px;
  }
  .deroulant button {
    width: 100%;
    text-align: left;
    border: none;
    background: none;
  }
  .deroulant button:hover {
    background: var(--survol);
  }
  .gauche {
    grid-area: gauche;
    min-height: 0;
  }
  .centre {
    grid-area: centre;
    overflow-y: auto;
    background: var(--papier);
  }
  .droite {
    grid-area: droite;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    padding: 1rem;
    border-left: 1px solid var(--bordure);
    background: var(--fond-panneau);
    min-height: 0;
  }
  .pied {
    grid-area: pied;
    display: flex;
    gap: 2rem;
    padding: 0.35rem 1rem;
    font-size: 0.75rem;
    color: var(--encre-pale);
    border-top: 1px solid var(--bordure);
    background: var(--fond-panneau);
  }
  .total {
    margin-left: auto;
  }
  .invitation {
    display: grid;
    place-items: center;
    height: 100%;
    color: var(--encre-pale);
    font-family: var(--police-texte);
    font-style: italic;
  }
  .alerte {
    position: fixed;
    bottom: 2.5rem;
    left: 50%;
    transform: translateX(-50%);
    background: var(--erreur);
    color: white;
    padding: 0.6rem 1.2rem;
    border-radius: 8px;
    max-width: 70vw;
    font-size: 0.85rem;
  }
</style>
