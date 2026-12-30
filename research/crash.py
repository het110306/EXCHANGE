"""Deep-book study. Rederives every outcome from the recorded rows, then bootstraps.
Run from anywhere, Python 3.9+. Optional arguments: INPUT OUTPUT_DIRECTORY."""
import csv, gzip, json, math, random, statistics as st, sys
from pathlib import Path

if not __debug__:
    raise RuntimeError('Run without -O so checks cannot be disabled')
root = Path(__file__).parent
source = Path(sys.argv[1]) if len(sys.argv) > 1 else root/'crash.jsonl.gz'
target = Path(sys.argv[2]) if len(sys.argv) > 2 else root
cases = ['neither', 'selling', 'withdrawal', 'both']


def derive(rows, shock=200):
    """rows[0] is the last baseline turn. Independent of terminal/research.ts."""
    ref = rows[0]['books'][0]
    def fall(part):
        peak, worst, seen = ref, 0, False
        for r in part:
            for price, *_ in r['fills']:
                peak = max(peak, price)
                worst = max(worst, 100*(peak-price)/peak)
                seen = True
        return worst if seen else None
    during = rows[1:1+shock]
    asked, got = (sum(r['forced'][i] for r in during) for i in (0, 1))
    trades = [(f[0], rows[i]['edge']) for i, r in enumerate(during) for f in r['fills']]
    low = min(trades, key=lambda t: t[0]) if trades else (None, None)
    return dict(drawdown=fall(rows[1:]), shockDrawdown=fall(during),
                shockBid=sum(r['books'][1] for r in during)/shock, requested=asked, filled=got,
                unfilled=100*(1-got/asked) if asked else None,
                noBid=sum(r['books'][1] == 0 for r in during), lowest=low[0], edge=low[1],
                reached=any(p <= e for p, e in trades), reference=ref)


table, commits = {c: [] for c in cases}, set()
with gzip.open(source, 'rt') as f:
    for line in f:
        run = json.loads(line)
        commits.add(run['commit'])
        assert len(set(run['baseline_sha256'])) == 1 and len(run['baseline_sha256']) == 4
        for c in cases:
            assert len(run['cases'][c]['rows']) == 801
            mine, theirs = derive(run['cases'][c]['rows']), run['cases'][c]['outcomes']
            for k, v in mine.items():
                same = math.isclose(v, theirs[k], abs_tol=1e-9) if isinstance(v, float) and theirs[k] is not None else v == theirs[k]
                assert same, (run['seed'], c, k, v, theirs[k])
            table[c].append(dict(seed=run['seed'], case=c, **mine, recovery=theirs['recovery'],
                                 recoveryStatus=theirs['recoveryStatus']))
        for k in ('requested',):
            assert table['selling'][-1][k] == table['both'][-1][k]
assert len(commits) == 1
n = len(table['both'])

with open(target/'crash.csv', 'w', newline='') as f:
    out = csv.DictWriter(f, table['both'][0], lineterminator='\n')
    out.writeheader()
    for rows in zip(*(table[c] for c in cases)):
        out.writerows(rows)

contrasts = {
    'both - selling (makers leaving, given selling)': dict(both=1, selling=-1),
    'selling - neither (selling, makers stay)': dict(selling=1, neither=-1),
    'withdrawal - neither (makers leaving, no selling)': dict(withdrawal=1, neither=-1),
    'both - withdrawal (selling, makers gone)': dict(both=1, withdrawal=-1),
    'interaction': dict(both=1, selling=-1, withdrawal=-1, neither=1)}
rng = random.Random(1977)
effects = []
for label, signs in contrasts.items():
    for k in ('drawdown', 'shockDrawdown', 'shockBid', 'noBid', 'unfilled'):
        rows = [[(s, table[c][i][k]) for c, s in signs.items()] for i in range(n)]
        d = [sum(s*v for s, v in r) for r in rows if all(v is not None for _, v in r)]
        if len(d) < 2:
            continue
        means = sorted(st.fmean(rng.choices(d, k=len(d))) for _ in range(10000))
        effects.append(dict(contrast=label, outcome=k, n=len(d), mean=st.fmean(d), median=st.median(d),
                            sd=st.stdev(d), low=means[249], high=means[9749]))

summary = dict(commit=commits.pop(), seeds=n, cases={}, effects=effects)
for c in cases:
    mean = lambda k: st.fmean(v) if (v := [r[k] for r in table[c] if r[k] is not None]) else None
    summary['cases'][c] = dict({k: mean(k) for k in ('drawdown', 'shockDrawdown', 'shockBid', 'requested', 'filled',
                                                     'unfilled', 'noBid', 'lowest', 'edge')},
                               edgeReached=sum(r['reached'] for r in table[c]),
                               seedsWithNoBidTurns=sum(r['noBid'] > 0 for r in table[c]),
                               recovered=sum(r['recoveryStatus'] == 'recovered' for r in table[c]))
gap = [b['drawdown']-s['drawdown'] for b, s in zip(table['both'], table['selling'])]
summary['firstSeedRank'] = dict(seed=table['both'][0]['seed'], effect=gap[0], rankFromLargest=1+sum(g > gap[0] for g in gap))
(target/'crash-summary.json').write_text(json.dumps(summary, indent=1)+'\n')

fmt = lambda v: '-' if v is None else f'{v:.2f}'
for c in cases:
    print(f'{c:11}', *(f'{k}={fmt(v)}' for k, v in summary['cases'][c].items()))
for e in effects:
    print(f"{e['contrast']:50} {e['outcome']:14} {e['mean']:9.2f} [{e['low']:.2f}, {e['high']:.2f}] median {e['median']:.2f} n={e['n']}")
print(summary['firstSeedRank'])
