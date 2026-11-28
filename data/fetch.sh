#!/usr/bin/env sh
# Fetch the Fux oracle at a pinned commit and verify every **kern file.
# Source: https://github.com/MarkGotham/species (code MIT; kern files CC0 1.0,
# per corpus.json and each file's !!!YEC line). Not vendored; fetched on demand.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
commit=$(cat "$here/ORACLE_COMMIT")
dest="$here/species"
if [ ! -d "$dest/.git" ]; then
  rm -rf "$dest"
  git clone --quiet https://github.com/MarkGotham/species "$dest"
fi
git -C "$dest" fetch --quiet origin "$commit" 2>/dev/null || true
git -C "$dest" -c advice.detachedHead=false checkout --quiet "$commit"
(cd "$dest" && sha256sum -c --quiet "$here/MANIFEST.sha256")
echo "oracle ok: $commit ($(wc -l < "$here/MANIFEST.sha256") kern files verified)"
