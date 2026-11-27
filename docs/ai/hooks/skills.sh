#!/bin/sh
# At a session's start, a resume and after the context was compacted:
# skills aren't carried over (only their names are listed), so the rules
# for Omnix and Dailix must be loaded again before any code (the user,
# 2026-11-27: a night's work went on without them).
cat <<'MSG'
Before changing Omnix or Dailix code, load the skills (they are not carried over a resume or a compaction): `code-rules` for the repo you work in (Omnix: omnix-360-studio/.claude/skills/code-rules; Dailix: dailix:code-rules), and `roadmap` before moving a card. Heavy runs on this machine: `low`, `guard`, `build_low` from omnix-360-studio/.analysis/shots/studio.sh (memory gentle-on-the-machine).
MSG
