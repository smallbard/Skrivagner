<script lang="ts">
  // Définitions (Wiktionnaire hors ligne) et synonymes (thésaurus de Grammalecte)
  // du mot cherché ou sélectionné dans la scène.
  import { untrack } from 'svelte'
  import { api, debounce } from './api'
  import { singleWord } from './dictionary'
  import { appState, refreshDictionaryStatus } from './state.svelte'
  import type { DictionaryEntry, Synonyms } from './types'

  let { active, openSettings }: { active: boolean; openSettings: () => void } = $props()

  let query = $state('')
  /** Mot dont on affiche les résultats. */
  let word = $state('')
  let definitions = $state<DictionaryEntry[] | null>(null)
  let definitionsError = $state('')
  let definitionsLoading = $state(false)
  let synonyms = $state<Synonyms | null>(null)
  let synonymsError = $state('')
  let synonymsLoading = $state(false)
  let hint = $state('')
  // Numéros de requête : une réponse arrivée après une recherche plus récente est ignorée.
  let definitionsRequest = 0
  let synonymsRequest = 0

  if (!appState.dictionary) refreshDictionaryStatus()

  async function loadDefinitions(w: string) {
    const request = ++definitionsRequest
    definitionsLoading = true
    definitionsError = ''
    try {
      const result = await api.define(w)
      if (request === definitionsRequest) definitions = result
    } catch (e) {
      if (request === definitionsRequest) {
        definitions = null
        definitionsError = String(e)
      }
    } finally {
      if (request === definitionsRequest) definitionsLoading = false
    }
  }

  async function loadSynonyms(w: string) {
    const request = ++synonymsRequest
    synonymsLoading = true
    synonymsError = ''
    try {
      const result = await api.synonyms(w)
      if (request === synonymsRequest) synonyms = result
    } catch (e) {
      if (request === synonymsRequest) {
        synonyms = null
        synonymsError = String(e)
      }
    } finally {
      if (request === synonymsRequest) synonymsLoading = false
    }
  }

  // Une recherche ne repart que si le mot change (ou l'installation du dictionnaire).
  $effect(() => {
    const w = word
    const installed = appState.dictionary?.installed ?? false
    untrack(() => {
      if (!w) return
      if (installed) loadDefinitions(w)
      else {
        definitionsRequest++
        definitions = null
        definitionsLoading = false
      }
    })
  })

  // … et pour les synonymes, si le dossier de Grammalecte change dans les Réglages.
  $effect(() => {
    const w = word
    void appState.settings?.grammalecte.folder
    untrack(() => {
      if (w) loadSynonyms(w)
    })
  })

  const followSelection = debounce((w: string) => {
    query = w
    word = w
    hint = ''
  }, 250)

  // Suit la sélection de l'éditeur quand elle est un seul mot.
  $effect(() => {
    if (!active) return
    const w = singleWord(appState.scene?.selection ?? '')
    if (w) followSelection(w)
  })

  function submit(e: SubmitEvent) {
    e.preventDefault()
    const w = query.trim()
    if (!w) return
    hint = ''
    if (w !== word) {
      word = w
    } else {
      // Même mot : on relance volontairement (après une erreur, par exemple).
      if (appState.dictionary?.installed) loadDefinitions(w)
      loadSynonyms(w)
    }
  }

  function replace(synonym: string) {
    hint = ''
    if (!appState.replaceSelection?.(word, synonym)) {
      hint = `Sélectionnez « ${word} » dans le texte pour le remplacer.`
    }
  }

  const sameWord = (a: string, b: string) => a.toLocaleLowerCase('fr') === b.toLocaleLowerCase('fr')

  /** Affiche « Forme de … » avant la première entrée de chaque lemme suivi. */
  function startsLemma(list: DictionaryEntry[], i: number) {
    const e = list[i]
    if (e.lemma_of === null) return false
    const prev = list[i - 1]
    return !prev || prev.lemma_of !== e.lemma_of || prev.word !== e.word
  }
</script>

<section class="dictionary">
  <h2>Dictionnaire</h2>
  <form onsubmit={submit}>
    <input type="search" bind:value={query} placeholder="Chercher un mot…" aria-label="Mot à chercher" />
  </form>

  <div class="results">
    {#if !word}
      <p class="empty">Sélectionnez un mot dans le texte, ou tapez-le ci-dessus puis Entrée.</p>
    {:else}
      <h3>Synonymes</h3>
      {#if synonymsError}
        <p class="error">{synonymsError}</p>
        {#if !appState.settings?.grammalecte.folder}
          <button onclick={openSettings}>Ouvrir les Réglages</button>
        {/if}
      {:else if synonymsLoading && !synonyms}
        <p class="empty">Recherche…</p>
      {:else if synonyms && synonyms.groups.length === 0}
        <p class="empty">Aucun synonyme connu pour « {word} ».</p>
      {:else if synonyms}
        {#each synonyms.groups as group, i (i)}
          <div class="group">
            <p class="category">
              {group.category}{#if !sameWord(group.lemma, word)}<span class="of"> — {group.lemma}</span>{/if}
            </p>
            <ul>
              {#each group.words as synonym, k (k)}
                <li>
                  <button class="synonym" title="Remplacer « {word} » par « {synonym} »" onclick={() => replace(synonym)}>
                    {synonym}
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        {/each}
        {#if hint}<p class="hint">{hint}</p>{/if}
      {/if}

      <h3>Définitions</h3>
      {#if appState.dictionary && !appState.dictionary.installed}
        <p class="empty">Le Wiktionnaire n’est pas installé sur cet ordinateur.</p>
        <button onclick={openSettings}>Installer depuis les Réglages</button>
      {:else if definitionsError}
        <p class="error">{definitionsError}</p>
      {:else if definitionsLoading && !definitions}
        <p class="empty">Recherche…</p>
      {:else if definitions && definitions.length === 0}
        <p class="empty">Aucune définition pour « {word} ».</p>
      {:else if definitions}
        {#each definitions as entry, i (i)}
          {#if startsLemma(definitions, i)}
            <p class="lemma">Forme de <strong>{entry.word}</strong></p>
          {/if}
          <article class="entry">
            <header>
              <strong class="word">{entry.word}</strong>
              <span class="pos">{entry.pos_title}</span>
              {#if entry.gender}<span class="gender">{entry.gender}</span>{/if}
              {#if entry.ipa}<span class="ipa">{entry.ipa}</span>{/if}
            </header>
            <ol>
              {#each entry.senses as sense, j (j)}
                <li>
                  {#each sense.tags as tag, k (k)}<span class="tag">{tag}</span>{/each}
                  {sense.glosses.join(' ; ')}
                  {#each sense.examples as example, k (k)}
                    <p class="example">
                      <em>{example.text}</em>
                      {#if example.source}<span class="source">— {example.source}</span>{/if}
                    </p>
                  {/each}
                </li>
              {/each}
            </ol>
            {#if entry.etymology}
              <details>
                <summary>Étymologie</summary>
                <p>{entry.etymology}</p>
              </details>
            {/if}
          </article>
        {/each}
      {/if}
    {/if}
  </div>

  <p class="license">Synonymes : Grammalecte · Définitions : Wiktionnaire (CC BY-SA), extraction kaikki.org</p>
</section>

<style>
  .dictionary {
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
  h3 {
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--ink-muted);
    margin: 1rem 0 0.4rem;
  }
  form input {
    width: 100%;
  }
  .results {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }
  .empty,
  .hint {
    font-size: 0.75rem;
    color: var(--ink-muted);
  }
  .error {
    font-size: 0.8rem;
    color: var(--error);
  }
  .lemma {
    font-size: 0.8rem;
    color: var(--accent);
    margin: 0.8rem 0 0.2rem;
  }
  .entry {
    font-size: 0.85rem;
    line-height: 1.45;
    margin-bottom: 0.8rem;
  }
  .entry header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.4rem;
  }
  .word {
    font-family: var(--font-text);
    font-size: 1rem;
  }
  .pos,
  .gender,
  .ipa {
    font-size: 0.75rem;
    color: var(--ink-muted);
  }
  .gender {
    font-style: italic;
  }
  ol {
    margin: 0.3rem 0;
    padding-left: 1.3rem;
  }
  li {
    margin-bottom: 0.3rem;
  }
  .tag {
    display: inline-block;
    font-size: 0.65rem;
    padding: 0 0.35rem;
    margin-right: 0.25rem;
    border: 1px solid var(--border);
    border-radius: 4px;
    color: var(--ink-muted);
    background: var(--paper);
  }
  .example {
    margin: 0.15rem 0 0;
    font-family: var(--font-text);
  }
  .source {
    font-size: 0.75rem;
    color: var(--ink-muted);
    margin-left: 0.3rem;
  }
  details {
    font-size: 0.8rem;
    color: var(--ink-muted);
  }
  summary {
    cursor: pointer;
  }
  .category {
    font-size: 0.8rem;
    font-weight: 600;
    margin: 0.5rem 0 0.3rem;
  }
  .of {
    font-weight: 400;
    color: var(--ink-muted);
  }
  .group ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .group li {
    margin: 0;
  }
  .synonym {
    font-size: 0.8rem;
    padding: 0.1rem 0.5rem;
  }
  .license {
    font-size: 0.65rem;
    color: var(--ink-muted);
    margin: 0.6rem 0 0;
  }
</style>
