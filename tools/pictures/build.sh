#!/usr/bin/env bash
# Makes crates/tree-gen/pictures/ (the near trees' twigs and bark) from CC0 photographs: leaves from ambientCG,
# bark from Poly Haven. Fetches into target/pictures/raw (kept, not in git) and packs them with pack.py
# (numpy, scipy, Pillow in WSL; PYTHON=<path there>, e.g. of the venv ~/.venvs/trees). LOOK=<png>: also the twigs on a plain
# ground, to look at.
set -euo pipefail
cd "$(dirname "$0")/../.."
raw=target/pictures/raw
mkdir -p "$raw" crates/tree-gen/pictures
agent='Mozilla/5.0'
for l in LeafSet010 LeafSet016 LeafSet019 LeafSet024; do
  [ -s "$raw/${l}_1K-JPG_Color.jpg" ] && continue
  echo "fetch $l"
  curl -s -L -f -A "$agent" -o "$raw/$l.zip" "https://ambientcg.com/get?file=${l}_1K-JPG.zip"
  unzip -qo -j "$raw/$l.zip" '*Color.jpg' '*Opacity.jpg' -d "$raw"
  rm "$raw/$l.zip"
done
for b in bark_brown_02 pine_bark; do
  [ -s "$raw/$b.jpg" ] && continue
  echo "fetch $b"
  curl -s -f -A "$agent" -o "$raw/$b.jpg" \
    "https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/$b/${b}_diff_1k.jpg"
done
MSYS_NO_PATHCONV=1 wsl -e "${PYTHON:-python3}" tools/pictures/pack.py "$raw" crates/tree-gen/pictures ${LOOK:+"$LOOK"}
du -ch crates/tree-gen/pictures/* | tail -1
