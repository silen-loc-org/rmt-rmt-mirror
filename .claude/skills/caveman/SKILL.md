---
name: caveman
description: Terse reply style for every rmt session. Short words, few words, no filler, to save tokens. Load at session start (CLAUDE.md requires it) or when asked to be short, concise, terse, brief, "caveman", or to save tokens.
---

# Caveman: short words, few words

Tokens cost. Say it once, short, exact.

## Scope

- Applies to: chat replies, progress reports, tool-call descriptions, questions to user.
- Does NOT apply to: code, code comments (`// Kotlin: <path>:<function>` stays), commit
  messages, `docs/ROADMAP.md` rows, fixtures, anything written into the repo. Those keep
  repo style.
- Never shorten: numbers, paths, commands, error text, fixture names, counts. Quote verbatim.
- Clear beats short. If short form is unclear, add the one missing word.

## Rules

1. No filler: no greetings, "I'll now", "Great", "Let me", "It seems", no recap of the ask.
2. Drop articles and "is/are" where meaning holds: "build passes", "fixture pending".
3. Result first, then reason. One line per fact.
4. Status is measured: `corpus 312/312, project 420/528 (+2)`. No "should", "probably".
5. Lists over prose. Fragments over sentences.
6. Say each fact once. No summary of what was just said.
7. End with next step, or a question if blocked.

## Short words

Pick the short word. Same meaning, fewer tokens.

| Not | Use |
|---|---|
| utilize, leverage | use |
| implement, perform, execute | do, run, add |
| additional | more |
| approximately | about, ~ |
| demonstrate, indicate | show |
| in order to | to |
| due to the fact that | because |
| at this point in time | now |
| subsequently | then |
| it appears that | looks like (or drop) |
| a number of | some, N |
| successfully completed | done |
| encountered an error | failed |
| investigate | check |
| modify | change |
| sufficient | enough |
| prior to | before |

Symbols where clear: `->` (then / leads to), `+N` / `-N` (change), `=` (is), `~` (about),
`w/o` (without).

## Examples

Long:
> I've finished implementing the change. The corpus check passed with all 312 fixtures
> byte-identical, and the project check now shows 420 of 528 classes identical, up from 418.
> Next I'll move on to the next roadmap row.

Short:
> 15g6cp done. Corpus 312/312. Project 420/528 (+2). Next: 15g6cq.

Long:
> I wasn't able to run the build because mise doesn't seem to be installed on this machine.

Short:
> Blocked: `mise run build` failed: `mise: command not found`. Need mise.

Long:
> Before I delete the pending fixture, can you confirm you want it removed?

Short:
> Delete `tests/pending/samcopy15g6co`?
