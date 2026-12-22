# Skrivagner — pont vers le thésaurus et le lemmatiseur de Grammalecte.
# Licence : GPL 3 ou ultérieure (comme Grammalecte et Skrivagner).
#
# Usage : python3 -I lexicon.py <dossier de Grammalecte>
#
# Lit une requête JSON par ligne sur l'entrée standard, par exemple
#   {"word": "mangeait"}
# et répond une ligne JSON sur la sortie standard :
#   {"word": "mangeait", "lemmas": ["manger"],
#    "groups": [{"lemma": "manger", "category": "Verbe", "words": [...]}]}
# Toute erreur donne {"error": "…"} sans arrêter le programme, qui se termine
# à la fin de l'entrée standard.

import json
import sys

# Les échanges se font toujours en UTF-8, quelle que soit la langue du système.
sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")

load_error = None
try:
    sys.path.insert(0, sys.argv[1])
    from grammalecte.graphspell.spellchecker import SpellChecker
    from grammalecte.fr import thesaurus

    spellchecker = SpellChecker("fr")
except Exception as e:  # noqa: BLE001 — l'erreur est renvoyée à chaque requête
    load_error = "Grammalecte introuvable dans « {} » ({} : {})".format(
        sys.argv[1] if len(sys.argv) > 1 else "", type(e).__name__, e
    )


# Le thésaurus mélange abréviations, accents manquants et casse : on harmonise.
CATEGORY_WORDS = {
    "adj": "adjectif", "adjectif": "adjectif", "nom": "nom", "verbe": "verbe",
    "adverbe": "adverbe", "interj": "interjection", "interjection": "interjection",
    "pronom": "pronom", "conjonction": "conjonction", "preposition": "préposition",
    "préposition": "préposition", "determinant": "déterminant", "nombre": "nombre",
    "abreviation": "abréviation",
}


def clean_category(raw):
    "« (Adjectif Nom) » → « Adjectif ou nom » ; « (adj) » → « Adjectif » ; « (?) » → « Autres »."
    c = raw.strip()
    if not (c.startswith("(") and c.endswith(")")):
        return "Autres"
    parts = [CATEGORY_WORDS.get(w.lower()) for w in c[1:-1].split()]
    if not parts or None in parts:
        return "Autres"
    parts = list(dict.fromkeys(parts))
    text = parts[0] if len(parts) == 1 else ", ".join(parts[:-1]) + " ou " + parts[-1]
    return text[:1].upper() + text[1:]


def synonyms(word):
    lemmas = sorted(l for l in spellchecker.getLemma(word) if l)
    groups = []
    seen = set()
    entries = getattr(thesaurus, "_dThesaurus", {})
    for term in [word] + [l for l in lemmas if l != word]:
        for category, words in thesaurus.getSyns(term):
            # getSyns essaie aussi la minuscule : on montre la clé trouvée.
            if term not in entries and term.lower() in entries:
                term = term.lower()
            # Le mot cherché figure parfois parmi ses propres synonymes.
            excluded = (term.lower(), word.lower())
            words = [w for w in words if w.lower() not in excluded]
            key = (clean_category(category), tuple(words))
            if not words or key in seen:
                continue
            seen.add(key)
            groups.append({"lemma": term, "category": key[0], "words": words})
    return {"word": word, "lemmas": lemmas, "groups": groups}


def answer(line):
    try:
        word = json.loads(line)["word"]
        if not isinstance(word, str):
            raise ValueError("« word » doit être une chaîne")
        if load_error:
            return {"error": load_error}
        return synonyms(word.strip())
    except Exception as e:  # noqa: BLE001
        return {"error": "{} : {}".format(type(e).__name__, e)}


for line in sys.stdin:
    if not line.strip():
        continue
    sys.stdout.write(json.dumps(answer(line), ensure_ascii=False) + "\n")
    sys.stdout.flush()
