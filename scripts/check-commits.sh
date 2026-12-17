#!/usr/bin/env bash
# Checks the commit rules in AGENTS.md for a range of commits:
#
#   bash scripts/check-commits.sh origin/main..HEAD
#
# With PR_TITLE set it checks that title too, because a squash merge makes the
# title the commit subject.
set -euo pipefail

range="${1:?usage: check-commits.sh <range, such as origin/main..HEAD>}"

subject='^(feat|fix|chore|docs|test|refactor|perf|build|ci|revert)(\([a-z0-9-]+\))?!?: [^ ]'
# A co-author trailer naming an AI tool, or a "Generated with" line.
attribution='^co-authored-by:.*(claude|anthropic|openai|chatgpt|gpt-|codex|copilot|gemini|cursor|devin|aider)|^[^a-z]*generated with '

failed=0
fail() {
  echo "error: $1" >&2
  failed=1
}

check_subject() {
  [[ "$2" =~ $subject ]] || fail "$1 is not a conventional commit, such as \`fix: handle empty input\`: $2"
}

if [[ -n "${PR_TITLE:-}" ]]; then
  check_subject "the pull request title" "$PR_TITLE"
fi

for commit in $(git rev-list --no-merges "$range"); do
  short="${commit:0:7}"
  check_subject "$short" "$(git log -1 --format=%s "$commit")"
  if git log -1 --format=%B "$commit" | grep -qiE "$attribution"; then
    fail "$short carries AI attribution; remove its Co-Authored-By or \"Generated with\" line"
  fi
done

exit "$failed"
