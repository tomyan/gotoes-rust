#!/usr/bin/env python3
# The noise figures of 2026-12-18-latency.md ("Noise"), for one results file:
#   python3 docs/measurements/2026-12-18-latency-noise.py RESULTS.jsonl
"""Noise between rounds, as H3's report gives it, for one results file."""
import json
import statistics
import sys
from collections import defaultdict

rows = defaultdict(list)
for line in open(sys.argv[1]):
    r = json.loads(line)
    if "error" in r:
        continue
    rows[(r["store"], r["transport"], r["case"], r["harness"])].append(r)

for store in ["memory", "postgres"]:
    spreads, ratios, maxratios = [], [], []
    for key, runs in rows.items():
        if key[0] != store or len(runs) < 2:
            continue
        med = [x["median_ns"] for x in runs]
        if min(med) > 0:
            spreads.append((max(med) - min(med)) / statistics.median(med))
        p99 = [x["p99_ns"] for x in runs]
        if min(p99) > 0:
            ratios.append(max(p99) / min(p99))
        mx = [x["max_ns"] for x in runs]
        maxratios.append(max(mx) / min(mx))
    q = statistics.quantiles(spreads, n=4)
    print(f"{store}: rows {len(spreads)}; median spread {statistics.median(spreads):.0%} "
          f"(quartiles {q[0]:.0%}, {q[2]:.0%}; largest {max(spreads):.0%}); "
          f"p99 max/min within 1.5 in {sum(r <= 1.5 for r in ratios)} of {len(ratios)}, largest {max(ratios):.2f}; "
          f"max max/min from {min(maxratios):.2f} to {max(maxratios):.2f}")
