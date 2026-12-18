#!/bin/bash
n=$1
echo "::group::results $n"
cat "/tmp/tt-results-$n.txt" 2>/dev/null || echo "no results file for $n"
echo "::endgroup::"
for f in "$TT_SAMPLE_DIR"/"$n"-*.txt; do
  [ -f "$f" ] || continue
  echo "::group::sample $f"
  s=$(grep -n '^Call graph:' "$f" | head -1 | cut -d: -f1)
  e=$(grep -n '^Total number in stack' "$f" | head -1 | cut -d: -f1)
  [ -n "$s" ] && [ -n "$e" ] || { head -30 "$f"; echo "::endgroup::"; continue; }
  max=$(sed -n "${s},${e}p" "$f" | awk '/^    [0-9]+ /{ if ($1>m) m=$1 } END{print m+0}')
  minc=$((max / 40))
  [ "$minc" -lt 3 ] && minc=3
  echo "top thread $max samples, showing lines with at least $minc"
  python3 "$(dirname "$0")/ttdem2.py" "$f" "$s" "$e" "$minc" | head -250
  echo "::endgroup::"
done
