#!/bin/bash
# The same run as run_examples.bat, for Linux: used by the network chat to test the sequence of commands.
#   run_examples.sh PONTIAC SPOTS_FOLDER TURNS_FOLDER [JOBS] [ONLY_FIRST_N]
P=$1; SPOTS=$2; T=$3; JOBS=${4:-}; FIRST=${5:-100000}
mkdir -p "$T"; N=0
for S in $(head -n "$FIRST" "$SPOTS/order.txt"); do
  N=$((N+1))
  [ -e "$T/$S/labels.done" ] && continue
  if [ ! -e "$T/$S.result.json" ]; then
    rm -rf "$T/$S"
    if "$P" solve "$SPOTS/$S.json" -o "$T/$S.tmp.json" --export-turns "$T/$S" --export-steps --export-keep 100 --export-seed $N > "$T/$S.out.json" 2> "$T/$S.log"; then
      mv "$T/$S.tmp.json" "$T/$S.result.json"; echo "$(date) solved $S" >> "$T/progress.txt"
    else echo "$(date) FAILED $S" >> "$T/progress.txt"; continue; fi
  fi
  if "$P" label-turns "$T/$S" ${JOBS:+--jobs $JOBS} ${LIMIT:+--limit $LIMIT} > "$T/$S.labels.json" 2>> "$T/$S.label.log"; then
    echo done > "$T/$S/labels.done"; echo "$(date) labelled $S" >> "$T/progress.txt"
  else echo "$(date) LABELS FAILED $S" >> "$T/progress.txt"; fi
done
for S in $(cat "$SPOTS/held.txt"); do
  [ -e "$T/$S/labels.done" ] || continue
  [ -e "$T/${S}_b/labels.done" ] && continue
  rm -rf "$T/${S}_b"
  "$P" copy-turns "$T/$S" "$T/${S}_b" --kinds all --count 3 > "$T/${S}_b.copy.json" 2>&1 || { echo "$(date) COPY FAILED $S" >> "$T/progress.txt"; continue; }
  if "$P" label-turns "$T/${S}_b" --accuracy 0.1 --max-steps 6000 ${JOBS:+--jobs $JOBS} > "$T/${S}_b.labels.json" 2>> "$T/${S}_b.label.log"; then
    echo done > "$T/${S}_b/labels.done"; echo "$(date) second labels $S" >> "$T/progress.txt"
  else echo "$(date) SECOND LABELS FAILED $S" >> "$T/progress.txt"; fi
done
