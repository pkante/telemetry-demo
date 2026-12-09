#!/usr/bin/env bash
# Runs every merge check locally, in the same order as CI. Exit code is non-zero if any fails.
set -uo pipefail
cd "$(dirname "$0")/.."

results=()
run() {
  local name="$1"; shift
  echo "==> $name"
  if "$@"; then results+=("| $name | PASS |"); else results+=("| $name | FAIL |"); failed=1; fi
}
failed=0

run "Build"            bash -c "cd new-jobs && cargo build --workspace --locked"
run "Coding standards" bash -c "cd new-jobs && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings"
run "Tests"            bash -c "cd new-jobs && cargo test --workspace --locked"
run "Job inventory"    python3 checks/job_inventory.py
run "Results match"    python3 checks/compare_results.py
run "Privacy"          python3 checks/privacy_scan.py
run "Cost & performance" python3 checks/cost_performance.py
run "Protected files"  python3 checks/protected_paths.py "${BASE_REF:-origin/main}"

echo
echo "| Check | Result |"
echo "|---|---|"
printf '%s\n' "${results[@]}"
exit $failed
