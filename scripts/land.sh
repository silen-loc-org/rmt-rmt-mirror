#!/usr/bin/env bash
# Lands the current branch on `main` when several agents work at once, each in its own worktree:
# under a lock shared by every worktree, it rebases the branch onto the local `main`, runs
# `mise run gate` on the result, and fast-forwards `main` (in the worktree that has it checked
# out, or the ref itself when none has). Only one agent lands at a time, so `main` always passes
# the gate, and a rebase onto another agent's change is checked before it reaches `main`.
#
# usage: scripts/land.sh            rebase, gate, fast-forward main
#        scripts/land.sh --no-gate  the same without the gate (a change to docs only)
#
# On a rebase conflict the rebase is aborted and the branch is left as it was: rebase by hand
# (`git rebase main`, fix, `git rebase --continue`), then run this script again.
set -uo pipefail

gate=1
case ${1:-} in
  --no-gate) gate=0 ;;
  '') ;;
  *)
    sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
    ;;
esac

branch=$(git rev-parse --abbrev-ref HEAD)
if [[ $branch == main || $branch == HEAD ]]; then
  echo "land: run this on a work branch, not on $branch" >&2
  exit 2
fi
if [[ -n $(git status --porcelain --untracked-files=no) ]]; then
  echo "land: commit or drop the changes to tracked files first" >&2
  exit 2
fi

common=$(git rev-parse --path-format=absolute --git-common-dir)
lock="$common/rmt-land.lock"
waited=0
until mkdir "$lock" 2> /dev/null; do
  holder=$(cat "$lock/pid" 2> /dev/null || true)
  if [[ -n $holder ]] && ! kill -0 "$holder" 2> /dev/null; then
    echo "land: removing the stale lock of process $holder"
    rm -rf "$lock"
    continue
  fi
  if ((waited % 30 == 0)); then
    echo "land: waiting for $(cat "$lock/owner" 2> /dev/null || echo 'another agent') to finish landing"
  fi
  if ((waited >= 1800)); then
    echo "land: gave up after 30 minutes; remove $lock if its owner is gone" >&2
    exit 1
  fi
  sleep 1
  waited=$((waited + 1))
done
echo $$ > "$lock/pid"
echo "$branch ($(git rev-parse --show-toplevel))" > "$lock/owner"
trap 'rm -rf "$lock"' EXIT

before=$(git rev-parse HEAD)
if ! git rebase --quiet main; then
  git rebase --abort
  echo "land: $branch does not rebase cleanly onto main; run 'git rebase main', resolve, and land again" >&2
  exit 1
fi
if [[ $(git rev-parse HEAD) != "$before" ]]; then
  echo "land: rebased $branch onto main ($(git rev-parse --short main))"
fi

if ((gate)); then
  if ! mise run gate > "${TMPDIR:-/tmp}/rmt-land-gate.$$.log" 2>&1; then
    tail -n 40 "${TMPDIR:-/tmp}/rmt-land-gate.$$.log"
    echo "land: the gate failed on the rebased branch (log: ${TMPDIR:-/tmp}/rmt-land-gate.$$.log); main is unchanged" >&2
    exit 1
  fi
  grep -E 'corpus-fast:|classes:' "${TMPDIR:-/tmp}/rmt-land-gate.$$.log" | sed 's/^\[[a-z-]*\] *//'
  rm -f "${TMPDIR:-/tmp}/rmt-land-gate.$$.log"
fi

# The worktree that has `main` checked out, if any.
main_tree=$(git worktree list --porcelain | awk '/^worktree /{ tree = substr($0, 10) } /^branch refs\/heads\/main$/{ print tree }')
old_main=$(git rev-parse main)
if [[ -n $main_tree ]]; then
  if [[ -n $(git -C "$main_tree" status --porcelain --untracked-files=no) ]]; then
    echo "land: $main_tree (main) has uncommitted changes; main is unchanged" >&2
    exit 1
  fi
  git -C "$main_tree" merge --quiet --ff-only "$branch" || exit 1
else
  git update-ref refs/heads/main "$(git rev-parse HEAD)" "$old_main" || exit 1
fi
echo "land: main $(git rev-parse --short "$old_main") -> $(git rev-parse --short main) ($(git rev-list --count "$old_main..main") commits from $branch)"
