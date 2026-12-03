# rmt instructions for Claude

Read `AGENTS.md` and `docs/ROADMAP.md` first; they hold the working rules and the plan.

## Always use the fast checks

- Check the corpus with the fast path only: `scripts/corpus-fast.sh` (`mise run corpus-fast`). It
  compares rmt's output with the committed kotlinc baselines in `expected/` and takes seconds.
- Measure the project with the fast path only: `FAST=1 scripts/project-status.sh
  tests/projects/http4k-core` (`mise run project-fast`). kotlinc's output is cached, so only rmt runs.
- Do not run the slow gates (`mise run corpus`, the full `mise run project`) unless the user asks.
  Run kotlinc only to create the baseline of a new fixture, once.
