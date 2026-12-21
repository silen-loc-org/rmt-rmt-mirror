#!/usr/bin/env bash
# Roadmap row claims, so that several agents (one worktree each) do not take the same open row.
# A claim is a directory in the git common directory, which every worktree of the repository
# shares: `mkdir` is atomic, so two agents that claim the same row at once cannot both win. A
# claim whose worktree no longer exists is stale and may be taken.
#
# usage: scripts/claim.sh <row>             claim a row (such as 15r35g) for this worktree
#        scripts/claim.sh --release <row>   release a row this worktree claimed
#        scripts/claim.sh --list            list the claims
#        scripts/claim.sh --open            list the open roadmap rows that nobody has claimed
set -uo pipefail

root=$(git rev-parse --show-toplevel)
claims="$(git rev-parse --path-format=absolute --git-common-dir)/rmt-claims"
mkdir -p "$claims"
branch=$(git rev-parse --abbrev-ref HEAD)

owner_of() { sed -n 's/^worktree //p' "$claims/$1/owner" 2> /dev/null; }

stale() {
  local worktree
  worktree=$(owner_of "$1")
  [[ -z $worktree || ! -d $worktree ]]
}

case ${1:-} in
  --list)
    for dir in "$claims"/*/; do
      [[ -d $dir ]] || continue
      row=$(basename "$dir")
      echo "$row $(tr '\n' ' ' < "$dir/owner")$(stale "$row" && echo '(stale)')"
    done
    ;;
  --open)
    # Rows of docs/ROADMAP.md (the steps and the 15v group rows) whose status cell starts with none
    # of `done`, `split` or `merged`, minus the claimed ones. A group's member rows are in
    # docs/rows/15v.md; claim the group, or a member row by name.
    grep '^| [0-9]' "$root/docs/ROADMAP.md" \
      | awk -F'|' '{ gsub(/\\\|/, "/"); sub(/\|[ \t]*$/, ""); n = split($0, cell, "|"); status = cell[n]; gsub(/^ +/, "", status); if (status !~ /^(done|split|merged)/) { row = cell[2]; gsub(/ /, "", row); print row "\t" substr(status, 1, 60) } }' \
      | while IFS=$'\t' read -r row status; do
        if [[ -d $claims/$row ]] && ! stale "$row"; then continue; fi
        printf '%-10s %s\n' "$row" "$status"
      done
    ;;
  --release)
    row=${2:?usage: scripts/claim.sh --release <row>}
    if [[ ! -d $claims/$row ]]; then
      echo "claim: $row is not claimed" >&2
      exit 1
    fi
    if [[ $(owner_of "$row") != "$root" ]] && ! stale "$row"; then
      echo "claim: $row is claimed by $(owner_of "$row"), not this worktree" >&2
      exit 1
    fi
    rm -rf "${claims:?}/$row"
    echo "claim: released $row"
    ;;
  -* | '')
    sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
    ;;
  *)
    row=$1
    if ! grep -q "^| $row |" "$root/docs/ROADMAP.md" "$root"/docs/rows/*.md; then
      echo "claim: no roadmap row $row (add the row first)" >&2
      exit 1
    fi
    if [[ -d $claims/$row ]] && stale "$row"; then
      rm -rf "${claims:?}/$row"
    fi
    if ! mkdir "$claims/$row" 2> /dev/null; then
      if [[ $(owner_of "$row") == "$root" ]]; then
        echo "claim: $row is already claimed by this worktree"
        exit 0
      fi
      echo "claim: $row is taken: $(tr '\n' ' ' < "$claims/$row/owner")" >&2
      exit 1
    fi
    printf 'worktree %s\nbranch %s\nsince %s\n' "$root" "$branch" "$(date -u +%Y-%m-%dT%H:%MZ)" > "$claims/$row/owner"
    echo "claim: $row claimed for $branch"
    ;;
esac
