"""Read-only cross-check of the frozen campaign manifest and all published CSV intervals."""
import csv
import gzip
import json
import math
import random
from pathlib import Path

from audit import audit, check

root = Path(__file__).parent
baseline = dict(counts=[15,5,5,10,5,10],baseline=500,shock=200,recovery=600,
                threshold=60,halt=50,skew=3,control_skew=None)
plans = {'A':dict(scenario='Withdrawal',intensity=90),
         'B':dict(scenario='Breaker',intensity=65)}
for intensity in (30,90):
    for skew in (3,8):
        plans[f'C{intensity}k{skew}'] = dict(scenario='Withdrawal',intensity=intensity,skew=skew,control_skew=0)


def describe(xs):
    n = len(xs)
    mean = math.fsum(xs)/n
    ordered = sorted(xs)
    middle = (ordered[(n-1)//2]+ordered[n//2])/2
    return [mean,middle,math.sqrt(math.fsum((v-mean)**2 for v in xs)/(n-1))]


def verify(path):
    samples, rows = audit(path)
    expected = [(name,seed) for name in plans for seed in range(1,31)]
    with gzip.open(path,'rt') as f:
        for name,seed in expected:
            trial = json.loads(next(f))
            check(trial['name'],name)
            check(trial['design'],dict(baseline,seed=seed) | plans[name])
        assert not f.readline()

    with open(root/'paired.csv') as f:
        check(list(csv.DictReader(f)),[{k:'' if v is None else str(v) for k,v in row.items()} for row in rows])

    # Use individual uniform draws instead of choices, and explicit order statistics.
    draw = random.Random(1977).random
    with open(root/'summary.csv') as f:
        summary = csv.reader(f)
        next(summary)
        for name, pairs in samples.items():
            for key in 'shockBid drawdown recovery twoSided volume exposure makerPaise portfolioDD restricted'.split():
                pairs_used = [(float(x[key]),float(y[key])) for x,y in pairs if x[key] is not None and y[key] is not None]
                n = len(pairs_used)
                row = next(summary)
                check(row[:3],[name,key,str(n)])
                x,y = zip(*pairs_used)
                delta = [b-a for a,b in pairs_used]
                means = sorted(sum(delta[int(n*draw())] for _ in range(n))/n for _ in range(10000))
                stats = describe(x)+describe(y)+describe(delta)+[means[249],means[9749]]
                assert len(row)==14 and all(abs(float(a)-b)<=0.00000501 for a,b in zip(row[3:],stats)), (name,key)
        assert next(summary,None) is None
    print('All six designs, 180 pairs, 360 outcome rows and 54 statistical summaries agree.')


if __name__=='__main__':
    verify(root/'runs.jsonl.gz')
