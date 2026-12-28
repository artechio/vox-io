#!/usr/bin/env bash
# Publishes the installer as a release: files, tag, title and the lines of CHANGELOG.md. Run by build.yml.
# From that moment the app offers it to everybody as an update, and the page downloads it.
# Usage: tools/release.sh <folder with VoxIO-Setup.exe> <commit>
set -euo pipefail
dir=$1 commit=$2
version=$(python3 -c 'import json; print(json.load(open("src-tauri/tauri.conf.json"))["version"])')
tag="v$version" notes=$(mktemp)
awk -v v="## $version" '$0 == v { on = 1; next } /^## / { on = 0 } on' CHANGELOG.md | sed '/./,$!d' > "$notes"
[ -s "$notes" ] || { echo "CHANGELOG.md says nothing about $version"; exit 1; }
(cd "$dir" && rm -f VoxIO-Setup.zip && zip -q VoxIO-Setup.zip VoxIO-Setup.exe) # the chat of others blocks .exe files

# Drafts have no tag yet, so they are looked for by name in the list. A failed question ends the script here.
state=$(gh release list --limit 100 --json tagName,isDraft --jq ".[] | select(.tagName == \"$tag\") | .isDraft")
case "$state" in
  *false*) echo "$tag is published already and stays as it is"; exit 0 ;;
  *true*)  gh release delete "$tag" --yes ;; # the draft of an earlier build
esac
gh release create "$tag" "$dir/VoxIO-Setup.exe" "$dir/VoxIO-Setup.zip" --draft --target "$commit" --title "Vox I/O $version" --notes-file "$notes"
gh release edit "$tag" --draft=false --latest # only now, with both files in place, does anybody see it
