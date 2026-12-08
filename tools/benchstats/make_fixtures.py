"""Reference values for Benchmark Lab's Mann-Whitney U test (MASTER_PROMPT Step 12, Appendix B).

Computed offline with SciPy and committed as data/bench_fixtures.json; the Rust port
(crates/otx-sessions/src/ab.rs) and the TypeScript port (apps/desktop/src/lib/benchStats.ts) must
both reproduce them. Re-run only to add cases:

    python tools/benchstats/make_fixtures.py > data/bench_fixtures.json

Definitions (the same as the ports):
* U is the statistic of side A: R_A - nA(nA+1)/2, with mid-ranks for ties.
* Up to 20 runs per side the p-value is exact and two-sided: 2 x min(P(U <= u), P(U >= u)), capped at 1.
  Without ties that is scipy.stats.mannwhitneyu(method="exact"); with ties it is the exact
  permutation distribution of U (scipy.stats.permutation_test over every split).
* Above 20 runs per side: the normal approximation with continuity and tie correction
  (scipy.stats.mannwhitneyu(method="asymptotic", use_continuity=True)).
"""

import json
import sys

import numpy as np
import scipy
from scipy import stats


def u_of(a, b):
    ranks = stats.rankdata(np.concatenate([a, b]))
    return float(ranks[: len(a)].sum() - len(a) * (len(a) + 1) / 2)


def p_of(a, b):
    a, b = np.asarray(a, float), np.asarray(b, float)
    ties = len(np.unique(np.concatenate([a, b]))) < len(a) + len(b)
    if len(a) > 20 or len(b) > 20:
        return float(stats.mannwhitneyu(a, b, method="asymptotic", use_continuity=True).pvalue), "asymptotic"
    if not ties:
        return float(stats.mannwhitneyu(a, b, method="exact").pvalue), "exact"
    r = stats.permutation_test(
        (a, b),
        lambda x, y: u_of(x, y),
        permutation_type="independent",
        alternative="two-sided",
        n_resamples=np.inf,
    )
    return float(r.pvalue), "exact-ties"


def case(name, a, b):
    p, method = p_of(a, b)
    return {"name": name, "a": [float(x) for x in a], "b": [float(x) for x in b], "u": u_of(a, b), "p": round(p, 12), "method": method}


rng = np.random.default_rng(20261207)
cases = [
    case("3v3 fully separated: smallest p is 0.100", [1, 2, 3], [4, 5, 6]),
    case("4v4 fully separated: smallest p is 0.029", [1, 2, 3, 4], [5, 6, 7, 8]),
    case("5v5 fully separated: smallest p is 0.008", [10, 11, 12, 13, 14], [20, 21, 22, 23, 24]),
    case("5v5 reversed", [20, 21, 22, 23, 24], [10, 11, 12, 13, 14]),
    case("5v5 interleaved", [1, 3, 5, 7, 9], [2, 4, 6, 8, 10]),
    case("4v6 unequal", [101.2, 99.8, 100.4, 102.0], [104.1, 103.3, 105.0, 102.9, 104.4, 103.8]),
    case("stutter counts with ties", [3, 5, 4, 4, 6], [2, 2, 3, 1, 2]),
    case("all tied", [7, 7, 7, 7], [7, 7, 7, 7]),
    case("mixed ties 6v5", [1, 2, 2, 3, 3, 3], [2, 3, 4, 4, 5]),
]
for n in (4, 5, 7, 10, 15, 20):
    a = rng.normal(144.0, 1.5, n)
    b = rng.normal(145.0, 1.5, n)
    cases.append(case(f"normal {n}v{n}", np.round(a, 3), np.round(b, 3)))
cases.append(case("normal 8v12", np.round(rng.normal(60, 0.4, 8), 3), np.round(rng.normal(60.3, 0.4, 12), 3)))
cases.append(case("integers 10v10 with ties", rng.integers(0, 6, 10), rng.integers(1, 7, 10)))
cases.append(case("25v25 normal approximation", np.round(rng.normal(100, 2, 25), 3), np.round(rng.normal(101, 2, 25), 3)))
cases.append(case("30v22 normal approximation with ties", rng.integers(0, 8, 30), rng.integers(1, 9, 22)))
cases.append(case("15v25 mixed: one side above 20 uses the approximation", np.round(rng.normal(50, 1, 15), 3), np.round(rng.normal(50.8, 1, 25), 3)))

sys.stdout.reconfigure(newline="\n")  # LF on Windows too (the repo stores LF)
json.dump(
    {"generator": "tools/benchstats/make_fixtures.py", "scipy": scipy.__version__, "numpy": np.__version__, "cases": cases},
    sys.stdout,
    indent=1,
)
sys.stdout.write("\n")
