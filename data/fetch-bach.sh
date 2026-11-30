#!/usr/bin/env sh
# Fetch the 370 Bach chorales (Humdrum **kern) at a pinned commit and verify
# every file. Source: https://github.com/craigsapp/bach-370-chorales
# Licence: CC BY-NC-SA 4.0 (Craig Stuart Sapp). Not vendored: fetched on demand,
# gitignored, used only for local analysis. Do not redistribute in a
# permissively licensed repo.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
commit=$(cat "$here/BACH_COMMIT")
dest="$here/bach-370"
if [ ! -d "$dest/.git" ]; then
  rm -rf "$dest"
  git clone --quiet https://github.com/craigsapp/bach-370-chorales "$dest"
fi
git -C "$dest" fetch --quiet origin "$commit" 2>/dev/null || true
git -C "$dest" -c advice.detachedHead=false checkout --quiet "$commit"
(cd "$dest" && sha256sum -c --quiet "$here/BACH_MANIFEST.sha256")
echo "bach corpus ok: $commit ($(wc -l < "$here/BACH_MANIFEST.sha256") kern files verified)"
