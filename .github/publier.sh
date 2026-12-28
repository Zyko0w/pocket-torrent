#!/usr/bin/env bash
# Publication de la version courante dans les « Releases » du dépôt, en trois temps :
#   publier.sh verifier         : faut-il publier ? (rien si la version existe ou si la clé manque)
#   publier.sh signer DOSSIER   : signe l'installateur ; seule étape qui voit la clé
#   publier.sh publier DOSSIER  : envoie les fichiers signés
set -euo pipefail
version=$(sed -n 's/^ *"version": "\([^"]*\)".*/\1/p' src-tauri/tauri.conf.json | head -1)
tag="v$version"
exe="sortie/PocketTorrent_${version}_x64-setup.exe"
apk="sortie/PocketTorrent_$version.apk"

case "$1" in
verifier)
  if gh release view "$tag" >/dev/null 2>&1; then echo "$tag est déjà publiée."
  elif [ "${KEY:-}" != true ]; then echo "::warning::Version $version non publiée : clé de signature absente (voir docs/publier.md)."
  else echo "publier=true" >> "$GITHUB_OUTPUT"; fi ;;

signer)
  mkdir -p sortie
  # Android : seulement si sa clé existe (scripts/cles-android.ps1 de Pocket Launcher).
  if [ -n "${KEYSTORE:-}" ]; then
    tools=$(find "${ANDROID_HOME:-$ANDROID_SDK_ROOT}/build-tools" -name apksigner | sort -V | tail -1)
    keys=$(mktemp); trap 'rm -f "$keys"' EXIT
    base64 -d <<< "$KEYSTORE" > "$keys"
    "$tools" sign --ks "$keys" --ks-key-alias pockettorrent --ks-pass env:KEYSTORE_PASSWORD --out "$apk" "$(find "$2" -name '*.apk' | head -1)"
    rm -f "$apk.idsig"
    # Une autre clé bloquerait la mise à jour de tous les téléphones.
    [ -n "${ANDROID_CERT:-}" ] || { echo "Variable ANDROID_CERT absente." >&2; exit 1; }
    "$tools" verify --print-certs "$apk" | grep -q "SHA-256 digest: $ANDROID_CERT" || { echo "L'APK ne porte pas la clé attendue." >&2; exit 1; }
  fi
  cp "$(find "$2" -name '*-setup.exe' | head -1)" "$exe"
  # La version entre dans la signature : l'application refuse une ancienne version annoncée comme neuve.
  node_modules/.bin/tauri signer sign --app-version "$version" "$PWD/$exe" >/dev/null
  base64 -d < "$exe.sig" | grep -aqP "\tversion:\Q$version\E(\t|$)" || { echo "La version manque dans la signature." >&2; exit 1; }
  # Identifiant de la clé, au même endroit dans la signature et dans la clé publique de l'application.
  id() { base64 -d | sed -n 2p | base64 -d | od -An -tx1 -j2 -N8; }
  pubkey=$(jq -r .plugins.updater.pubkey src-tauri/tauri.conf.json)
  [ "$(id < "$exe.sig")" = "$(id <<< "$pubkey")" ] || { echo "La clé ne correspond pas à celle de tauri.conf.json." >&2; exit 1; } ;;

publier)
  notes=$(awk -v v="## $version" '$0 == v {on=1; next} /^## / {on=0} on' NOUVEAUTES.md | sed '/./,$!d')
  [ -n "$notes" ] || { echo "Ajoutez une section « ## $version » dans NOUVEAUTES.md." >&2; exit 1; }
  url="https://github.com/$GITHUB_REPOSITORY/releases/download/$tag"
  jq -n --arg v "$version" --arg n "$notes" --arg d "$(date -u +%FT%TZ)" --arg u "$url" \
    --arg s "$(cat "$exe.sig")" --arg h "$([ ! -f "$apk" ] || sha256sum "$apk" | cut -d' ' -f1)" '{
      version: $v, notes: $n, pub_date: $d,
      platforms: {"windows-x86_64": {signature: $s, url: "\($u)/PocketTorrent_\($v)_x64-setup.exe"}}
    } + (if $h == "" then {} else {android: {url: "\($u)/PocketTorrent_\($v).apk", sha256: $h}} end)' > sortie/latest.json
  gh release create "$tag" --target "$GITHUB_SHA" --title "Pocket Torrent $version" --notes "$notes" sortie/* ;;
esac
