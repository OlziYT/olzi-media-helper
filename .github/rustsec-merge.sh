#!/usr/bin/env bash
set -euo pipefail
repo="repos/$GITHUB_REPOSITORY"

check_patch() {
  gh api "$repo/pulls/$PR" | jq -e --arg sha "$HEAD_SHA" --arg base "$GITHUB_SHA" --arg repo "$GITHUB_REPOSITORY" '
    .state == "open" and (.draft | not) and .user.login == "github-actions[bot]" and
    .base.ref == "main" and .base.sha == $base and .head.repo.full_name == $repo and
    .head.sha == $sha and .changed_files == 1' >/dev/null
  test "$(gh api "$repo/pulls/$PR/files" --jq '.[].filename')" = Cargo.lock
}

check_patch
# A PR opened with GITHUB_TOKEN can require permission to start CI.
# Only start verify.yml for our exact same-repository patch. Never approve a PR review.
for attempt in {1..18}; do
  run=$(gh api "$repo/actions/workflows/verify.yml/runs?event=pull_request&head_sha=$HEAD_SHA" \
    | jq -c --arg repo "$GITHUB_REPOSITORY" --arg sha "$HEAD_SHA" '
      .workflow_runs | map(select(.head_repository.full_name == $repo and .head_sha == $sha
        and .actor.login == "github-actions[bot]")) | first // empty')
  [[ -n "$run" ]] && break
  sleep 5
done
test -n "$run" || { echo "::error::Missing Build and verify run for #$PR"; exit 1; }
id=$(jq -er .id <<< "$run")
if [[ $(jq -r .conclusion <<< "$run") == action_required ]]; then
  check_patch
  gh api --method POST "$repo/actions/runs/$id/approve"
fi
gh run watch "$id" --exit-status --interval 20
gh api "$repo/actions/runs/$id/jobs" | jq -e --arg sha "$HEAD_SHA" '
  [.jobs[] | select(.head_sha == $sha and .conclusion == "success") | .name] as $passed |
  (["Audit (ubuntu-24.04)", "Audit (windows-latest)", "Audit (macos-latest)"] - $passed) == []'
check_patch
gh api --method PUT "$repo/pulls/$PR/merge" -f merge_method=squash -f sha="$HEAD_SHA" | jq -e .merged
