#!/usr/bin/env bash
# Push the current phase*/ branch, wait for its CI run and report the tests.
# Exit code: that of `gh run watch --exit-status` (2: branch not allowed).
set -euo pipefail

branch="$(git symbolic-ref --quiet --short HEAD || true)"
case $branch in
    phase*/?*) ;;
    *) echo "ci_test.sh: only phase*/** branches, not '${branch:-detached HEAD}'" >&2; exit 2 ;;
esac
sha="$(git rev-parse HEAD)"
git push origin "refs/heads/$branch:refs/heads/$branch"

run=""
for _ in $(seq "${CI_TEST_ATTEMPTS:-30}"); do
    run="$(gh run list --workflow ci.yml --branch "$branch" --commit "$sha" --event push \
        --limit 1 --json databaseId --jq '.[0].databaseId // empty')"
    [ -z "$run" ] || break
    sleep "${CI_TEST_DELAY:-5}"
done
[ -n "$run" ] || { echo "ci_test.sh: no CI run for $branch at $sha" >&2; exit 1; }

status=0
gh run watch "$run" --exit-status || status=$?

logs="$(mktemp -d)"
if gh run download "$run" --name ci-logs --dir "$logs" && [ -f "$logs/test.log" ]; then
    echo "== tests =="
    grep -E 'picked=[0-9]+' "$logs/test.log" || echo "no test summary in test.log"
else
    echo "== tests: no test.log in this run =="
fi
if [ "$status" -ne 0 ]; then
    echo "== failures =="
    grep -HniE 'fail|error|panic|refused' "$logs"/*.log 2>/dev/null |
        grep -vE 'failed=0 ' | head -60 || true
    gh run view "$run" --log-failed | tail -40 || true
fi
echo "run $run, exit $status, logs in $logs"
exit "$status"
