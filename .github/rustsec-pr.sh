#!/usr/bin/env bash
set -euo pipefail

git diff --quiet -- Cargo.lock && exit 0
repo="repos/$GITHUB_REPOSITORY"
test "$(gh api "$repo/commits/main" --jq .sha)" = "$GITHUB_SHA"
git add -- Cargo.lock
test "$(git diff --cached --name-only)" = Cargo.lock
tree=$(git write-tree)
branch="security/rustsec-$tree"
title="Patch vulnerable or yanked Cargo dependencies"
gh auth setup-git
if git ls-remote --exit-code origin "refs/heads/$branch" >/dev/null; then
  # Only reuse a commit with the exact tree we just audited and the same base.
  sha=$(gh api "$repo/commits/$branch" | jq -er --arg base "$GITHUB_SHA" --arg tree "$tree" '
    select(.commit.tree.sha == $tree and [.parents[].sha] == [$base]) | .sha')
else
  git -c user.name='github-actions[bot]' \
      -c user.email='41898282+github-actions[bot]@users.noreply.github.com' commit -m "$title"
  sha=$(git rev-parse HEAD)
  git push origin "HEAD:refs/heads/$branch"
fi

pr=$(gh api "$repo/pulls?state=all&base=main&head=$GITHUB_REPOSITORY_OWNER:$branch" --jq '.[0].number // empty')
if [[ -z "$pr" ]]; then
  pr=$(gh api "$repo/pulls" -f base=main -f head="$branch" -f title="$title" \
    -f body="Targeted Cargo.lock patch. [RustSec audit]($GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID). Automatic merge requires all three platform audits." --jq .number)
fi
echo "Security patch [#$pr]($GITHUB_SERVER_URL/$GITHUB_REPOSITORY/pull/$pr)" >> "$GITHUB_STEP_SUMMARY"
echo "pr=$pr" >> "$GITHUB_OUTPUT"
echo "sha=$sha" >> "$GITHUB_OUTPUT"
