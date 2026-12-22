#!/usr/bin/env bash
# Compile Skrivagner en mode release et remplace l'application lancée depuis le dock
# (~/.local/bin/skrivagner, référencée par ~/.local/share/applications).
# Usage : scripts/install-dock.sh
set -euo pipefail

cd "$(dirname "$0")/.."

dest="$HOME/.local/bin/skrivagner"

# Compilation de l'interface puis du binaire, sans fabriquer de paquets (.deb, AppImage…).
npm run tauri build -- --no-bundle

# Garde la version précédente à côté, au cas où.
if [[ -f "$dest" ]]; then
  cp "$dest" "$dest.previous"
fi

# `install` remplace le fichier au lieu de l'écraser : fonctionne même si l'application est ouverte.
mkdir -p "$(dirname "$dest")"
install -m755 target/release/skrivagner "$dest"

echo "Application du dock mise à jour ($(git log -1 --format='%h %s'))."
if pgrep -x skrivagner >/dev/null; then
  echo "Skrivagner est encore ouvert : fermez-le puis relancez-le depuis le dock."
fi
