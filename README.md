# Skrivagner

Éditeur de bureau pour écrire un roman en français :

- le récit en chapitres et scènes, avec un **tableau de liège** et une **chronologie**
  (ordre de l'histoire, distinct de l'ordre de lecture, retours en arrière repérés) ;
- des fiches (personnages, lieux, objets, catégories libres…), dont les noms et alias sont
  **surlignés dans le texte**, avec un aperçu de la fiche au survol ;
- la typographie française à la frappe, et le correcteur **Grammalecte** ;
- un **dictionnaire** hors ligne (définitions du Wiktionnaire) et des **synonymes** (thésaurus de
  Grammalecte), qui suivent le mot sélectionné ; un clic sur un synonyme remplace le mot ;
- des **instantanés** de chaque scène (automatiques et nommés), comparables et restaurables ;
- des **exports** PDF (format roman), EPUB, Word, manuscrit aux normes des éditeurs, Markdown ;
- un assistant IA (Claude, ou un **modèle local** compatible OpenAI) qui relit, vérifie la
  cohérence avec les fiches et propose des pistes, sans écrire à la place de l'auteur.

## Un roman sur le disque

Un roman est un dossier de fichiers Markdown, lisibles et modifiables sans Skrivagner,
et faciles à versionner avec git :

```text
MonRoman/
  skrivagner.yaml             titre, auteur, plan (chapitres → scènes), catégories de fiches (format 2)
  scenes/<scene>.md           une scène par fichier : en-tête YAML (title, status, summary…) + texte
  cards/<catégorie>/<x>.md    une fiche par fichier : name, aliases, champs libres + notes
  snapshots/<scene>/*.md      versions datées des scènes
  trash/                      ce qui a été supprimé (rien n'est effacé définitivement)
```

## Architecture

| Dossier                  | Rôle |
|--------------------------|------|
| `crates/skrivagner-core` | Cœur en Rust, sans Tauri : stockage, typographie, statistiques, mentions, assistant IA |
| `src-tauri`              | Application Tauri 2 : expose le cœur à l'interface (`src-tauri/src/lib.rs`) |
| `src`                    | Interface Svelte 5 + TypeScript, éditeur TipTap (Markdown) |

## Prérequis (Linux)

```sh
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev \
  libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Rust ≥ 1.94 et Node ≥ 20. Puis `npm install`.

## Lancer

```sh
npm run tauri dev      # application en mode développement
npm run tauri build    # paquets d'installation
```

## Assistant IA

Au choix, dans les Réglages :

- **Claude** (`claude-opus-5-5`, crate officielle `anthropic`) : identifiants par
  `ant auth login` (connexion par navigateur à la Claude Console) ou `ANTHROPIC_API_KEY`.
- **Modèle local**, par une API compatible OpenAI (`/v1/chat/completions`) : Unsloth Studio
  (`unsloth studio --api-only -H 127.0.0.1 -p 8888`, adresse par défaut), vLLM, llama.cpp,
  Ollama… Clé facultative, saisie dans les réglages ou lue dans une variable d'environnement.
  La réflexion des modèles Qwen est désactivée par défaut (`enable_thinking`), et un bloc
  `<think>` éventuel est retiré de la réponse.

Les appels partent du backend Rust : les clés ne sont jamais exposées à l'interface.
Les réglages sont dans `~/.config/app.skrivagner.editeur/settings.json` (lisible par vous seul).

Essai en ligne de commande : `cargo run -p skrivagner-core --example try_ai -- local`
(clé dans `SKRIVAGNER_KEY`).

## Grammalecte

Grammalecte (grammalecte.net, GPL 3) n'est pas fourni avec Skrivagner. Téléchargez
« Grammalecte pour Python » (Python 3 requis), puis dans les Réglages : activez le correcteur
et indiquez son dossier (Skrivagner lance alors le serveur), ou lancez-le vous-même :
`python3 grammalecte-server.py -ht 127.0.0.1 -p 8080`.

Installation conseillée : extraire l'archive dans `~/.local/share/grammalecte`. Le serveur
lancé par Skrivagner utilise deux processus d'analyse et s'arrête avec l'application ; si un
serveur écoute déjà sur le port réglé, Skrivagner s'en sert au lieu d'en lancer un autre.

## Dictionnaire et synonymes

- **Synonymes** : le thésaurus de Grammalecte, interrogé par un petit script Python fourni avec
  Skrivagner (`crates/skrivagner-core/src/lexicon.py`). Il suffit que le dossier de Grammalecte
  soit indiqué dans les Réglages, même si la correction est désactivée. La recherche passe par la
  forme de base : « mangeait » donne les synonymes de « manger ».
- **Définitions** : l'extraction du Wiktionnaire français publiée par kaikki.org
  (https://kaikki.org/frwiktionary/, mise à jour chaque semaine). Dans les Réglages, « Télécharger
  le Wiktionnaire » récupère le fichier (≈ 720 Mo), garde les entrées françaises et les range dans
  une base SQLite locale (`~/.local/share/app.skrivagner.editeur/wiktionnaire.sqlite`). Ensuite,
  tout fonctionne hors ligne. Les données du Wiktionnaire sont sous licence CC BY-SA et GFDL.

## Tests

```sh
cargo test -p skrivagner-core   # cœur Rust
npm test                        # éditeur : Markdown, typographie, surlignage, fautes
SKRIVAGNER_GRAMMALECTE_URL=http://127.0.0.1:8080 \
  cargo test -p skrivagner-core grammalecte -- --ignored   # contre un vrai serveur
SKRIVAGNER_GRAMMALECTE_DIR=~/.local/share/grammalecte \
  cargo test -p skrivagner-core launch -- --ignored        # lancement et arrêt complet
SKRIVAGNER_GRAMMALECTE_DIR=~/.local/share/grammalecte \
  cargo test -p skrivagner-core real_grammalecte -- --ignored   # synonymes réels
cargo test -p skrivagner-core install_real -- --ignored   # installation complète du Wiktionnaire
npm run check                   # types Svelte/TypeScript
```

## Licence

Skrivagner est un logiciel libre, distribué sous la licence publique générale GNU, version 3
ou (à votre choix) toute version ultérieure (GPL-3.0-or-later). Voir le fichier [LICENSE](LICENSE).
