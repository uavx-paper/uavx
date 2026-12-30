#!/usr/bin/env bash
# Regenerates the paper's figures and tables from the recorded data.
#
# Usage: experiments/reproduce.sh [overhead|security-tests|golden-run|all ...]   (default: all)
#   overhead        Table III and the overhead figures (data is in the repository; no download needed)
#   security-tests  the security-test figures (needs: experiments/fetch-data.sh security-tests)
#   golden-run      Table IV, the golden-run differential analysis (needs: experiments/fetch-data.sh golden-run)
#
# The R scripts overwrite their committed PDFs, PNGs and *_measurement.csv files, so `git diff` / `git status` show any difference.
# Each step's console output (e.g. the Table III values) is logged to experiments/.logs/.
# The notebook is executed into golden_run_analysis.reproduced.ipynb next to the committed one, which keeps its original outputs for comparison.
# Needs: Rscript with ggplot2, scales and patchwork; python3 with the packages in experiments/golden-run/analysis/requirements.txt.
# The Containerfile in the repository root provides all of these (podman build).

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
targets=()
for arg in "$@"; do
  case "$arg" in
    all) targets+=(overhead security-tests golden-run) ;;
    overhead|security-tests|golden-run) targets+=("$arg") ;;
    -h|--help) sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "error: unknown target '$arg' (expected overhead, security-tests, golden-run or all)" >&2; exit 2 ;;
  esac
done
[ ${#targets[@]} -eq 0 ] && targets=(overhead security-tests golden-run)

failed=()
summary=()

need_data() {  # need_data <part>: stop early if the downloaded CSVs are missing
  local missing
  missing=$(cd "$here/.." && grep " experiments/$1/" "$here/DATA_MANIFEST.sha256" | awk '{print $2}' | while read -r f; do [ -f "$f" ] || echo "$f"; done)
  if [ -n "$missing" ]; then
    echo "error: the $1 data is missing; run first: experiments/fetch-data.sh $1" >&2
    exit 1
  fi
}

run() {  # run <label> <dir> <command...>: run in <dir>, log to experiments/.logs/, time it
  local label="$1" dir="$2"; shift 2
  local log="$here/.logs/${label//\//_}.log"
  local t0=$SECONDS
  printf '  %-62s ' "$label"
  if (cd "$dir" && "$@") > "$log" 2>&1; then
    printf 'ok   %4ds\n' $((SECONDS - t0))
    summary+=("$label: ok ($((SECONDS - t0)) s)")
  else
    printf 'FAIL %4ds  (see %s)\n' $((SECONDS - t0)) "experiments/${log#$here/}"
    failed+=("$label")
  fi
}

r_scripts() {  # r_scripts <dir>: run every R script in <dir> in natural order (the animation script is skipped)
  local dir="$1" f
  for f in $(cd "$dir" && ls -1 ./*.R | sed 's|^\./||' | sort -V); do
    case "$f" in *_anim.R) continue ;; esac
    run "${dir#$here/}/$f" "$dir" Rscript --vanilla "$f"
  done
}

mkdir -p "$here/.logs"
start=$SECONDS
for t in "${targets[@]}"; do
  case "$t" in
    overhead)
      echo "[overhead] Table III and the overhead figures"
      r_scripts "$here/overhead-measurement/plots"
      ;;
    security-tests)
      need_data security-tests
      echo "[security-tests] security-test figures"
      for d in $(cd "$here" && ls -d security-tests/*/plots security-tests/*/*/plot security-tests/*/*/plots 2>/dev/null | sort); do
        r_scripts "$here/$d"
      done
      ;;
    golden-run)
      need_data golden-run
      echo "[golden-run] Table IV, differential analysis notebook"
      run "golden-run/analysis/golden_run_analysis.ipynb" "$here/golden-run/analysis" \
        python3 -m jupyter nbconvert --to notebook --execute --ExecutePreprocessor.timeout=-1 \
          --output golden_run_analysis.reproduced.ipynb golden_run_analysis.ipynb
      ;;
  esac
done

echo
echo "Finished in $((SECONDS - start)) s: ${#summary[@]} ok, ${#failed[@]} failed."
if [ ${#failed[@]} -gt 0 ]; then
  printf '  failed: %s\n' "${failed[@]}"
  exit 1
fi
echo "Compare with the committed results: git status / git diff (figures, *_measurement.csv) and the notebook tables."
