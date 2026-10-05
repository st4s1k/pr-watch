#!/bin/bash
# restart-on-rebase-stop.sh: waits for the runner to stop on a rebase ("main moved under <sha>" or "<sha> does not
# rebase onto the fixed item before"), rebases that commit with rebase-resolve.sh (docs pictures only), and starts
# the runner again shipping it first. Any other stop, or a conflict that is not a docs picture: says so and ends.
T=$(cd "$(dirname "$0")" && pwd); W=$(dirname "$T"); LOG="$T/queue.log"; n=$(wc -l < "$LOG")
CL=(-c "core.attributesFile=$T/changelog.attributes" -c "merge.changelog.driver=$T/changelog-merge.py %O %A %B" -c merge.keepmain.driver=true)
say() { echo "$(date '+%Y-%m-%d %H:%M') $*" >> "$LOG"; }
while true; do
  line=$(tail -n +$((n + 1)) "$LOG" | grep -E 'stopping|stopped|the queue is empty' | head -1)
  [ -n "$line" ] && break
  sleep 30
done
sha=$(echo "$line" | grep -o -E '[0-9a-f]{7}' | head -1)
case "$line" in
  *"main moved under"*) onto=origin/main; from="$sha^" ;;
  *"does not rebase onto the fixed item before"*) onto=$(cat "$T/.shipped"); from=$(git -C "$W/pr-watch" rev-parse "$sha^") ;;
  *) exit 0 ;;
esac
while tmux has-session -t pr-watch-queue 2>/dev/null; do sleep 5; done
D="$W/pr-watch-dev"; git -C "$D" fetch -q
git -C "$D" stash -q -u 2>/dev/null
git -C "$D" checkout -q --detach "$sha" && { git -C "$D" "${CL[@]}" rebase -q --onto "$onto" "$from" >/dev/null 2>&1 || "$T/rebase-resolve.sh" "$D"; } \
  || { git -C "$D" rebase --abort 2>/dev/null; say "guard: ${sha} still does not rebase (not only docs pictures): left for a person"; exit 1; }
new=$(git -C "$D" rev-parse HEAD)
say "guard: ${sha} rebased as ${new:0:7} (docs pictures kept from main); starting the runner again"
"$T/run-queue.sh" start "$new" >/dev/null
