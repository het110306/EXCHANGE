"""Independent Phase 8 reduction. Run from the repository root, Python 3.9+."""
import csv, gzip, json, math, random, statistics as st
from collections import defaultdict, Counter
from pathlib import Path
import sys

if not __debug__:
    raise RuntimeError("Run verification without -O so checks cannot be disabled")

root = Path(__file__).parent
families = ['Maker','Momentum','Reversion','Noise','Fundamental','Taker']


def check(actual, expected):
    if isinstance(expected, float):
        assert math.isclose(actual, expected, abs_tol=1e-9), (actual, expected)
    else:
        assert actual == expected, (actual, expected)


def drawdown(series):
    if len(series) < 2:
        return None
    peak = series[0]
    losses = []
    for x in series:
        peak = max(peak, x)
        losses.append(1 - x / peak)
    return 100 * max(losses)


def average(xs):
    if xs:
        return st.fmean(xs)


def verify(a, r, d):
    rows = a['rows']
    n = sum(d['counts'])
    check(len(a['agents']),n)
    check([p['id'] for p in a['agents']],list(range(3,3+n)))
    check([p['family'] for p in a['agents']],[i for i,count in enumerate(d['counts']) for _ in range(count)])
    assert all(len(p['inventory'])==3 for p in a['agents'])
    check(len(r['markets']),3)
    check(len(r['groups']),6)
    assert len(r['corr'])==3 and all(len(row)==3 for row in r['corr'])
    for pos in zip(*(p['inventory'] for p in a['agents'])):
        check(sum(pos),40*n)
    marks = [None]*3
    ticks = [5,10,1]
    for row in rows:
        if row['fills']:
            marks[row['asset']] = row['fills'][-1][0]
        check([book[0] for book in row['books']],marks)
        equity = None if None in marks else str(n*(500000+40*sum(x*y for x,y in zip(marks,ticks))))
        check(row['equity'],equity)
    if rows[-1]['equity']:
        opening = n*(500000+40*(500*5+130*10+580))
        check(sum(int(p['realized'])+int(p['unrealized']) for p in a['agents']),int(rows[-1]['equity'])-opening)
    b, h = d['baseline'], d['shock']
    pre, shock, after = rows[:b], rows[b:b+h], rows[b:]
    check(r['portfolioDD'], drawdown([int(x['equity']) for x in rows[b-1:] if x['equity']]))
    for i, g in enumerate(r['groups']):
        people = [p for p in a['agents'] if p['family']==i]
        check(g['family'], families[i])
        check(g['exposure'], sum(abs(x-40) for p in people for x in p['inventory']) if people else None)
        check(g['pnl'], str(sum(int(p['realized'])+int(p['unrealized']) for p in people))
              if people and all(p['unrealized'] is not None for p in people) else None)
    for key in ('orders','rejects'):
        check(sum(p[key] for p in a['agents']), sum(x[key] for x in rows))
    returns = []
    for i, m in enumerate(r['markets']):
        bids = lambda period: average([x['books'][i][1] for x in period])
        spreads = lambda period: [x['books'][i][3] for x in period if x['books'][i][3] is not None]
        base, stressed = bids(pre), bids(shock)
        check(m['baselineBid'], base)
        check(m['shockBid'], stressed)
        check(m['depletion'], (base-stressed)*100/base if base and shock else None)
        check(m['twoSided'], len(spreads(shock))*100/len(shock) if shock else None)
        check(m['spreadExpansion'], st.mean(spreads(shock))-st.mean(spreads(pre))
              if spreads(pre) and spreads(shock) else None)
        market = [x for x in after if x['asset']==i]
        orders = sum(x['orders'] for x in market)
        check(m['rejection'], 100*sum(x['rejects'] for x in market)/orders if orders else None)
        check(m['blocked'], sum(x['blocked'] for x in market) if after else None)
        trades = [(t,*f) for t,x in enumerate(after,1) if x['asset']==i for f in x['fills']]
        volume = sum(q for t,p,q,touch,buy in trades)
        check(m['volume'], volume if after else None)
        check(m['slippage'], sum(abs(p-touch)*q for t,p,q,touch,buy in trades)/volume if volume else None)
        ref = pre[-1]['books'][i][0]
        prices = ([ref] if ref else [])+[f[1] for f in trades]
        check(m['drawdown'], drawdown(prices))
        check(m['volatility'], 100*math.sqrt(sum((math.log(y)-math.log(x))**2
            for x,y in zip(prices,prices[1:]))) if len(prices)>1 else None)
        hits = [p for t,p,*_ in trades if t<=h]
        recovered = [t-h for t,p,*_ in trades if t>h and ref and p>=ref]
        status = ('unknown' if len(after)<=h or not hits or not ref else 'no fall' if min(hits)>=ref
                  else 'recovered' if recovered else 'censored')
        check(m['recoveryStatus'], status)
        check(m['recovery'], min(recovered) if status=='recovered' else None)
        closes = [x['books'][i][0] for x in rows[b-1::20]]
        returns.append({j:math.log(y/x) for j,(x,y) in enumerate(zip(closes,closes[1:])) if x and y})
    for i,x in enumerate(returns):
        for j,y in enumerate(returns):
            keys = x.keys() & y.keys()
            rho = None
            if len(keys)>=3:
                xs,ys = [[v[k] for k in keys] for v in (x,y)]
                if min(xs)!=max(xs) and min(ys)!=max(ys):
                    mx,my = st.mean(xs),st.mean(ys)
                    rho = st.mean((u-mx)*(v-my) for u,v in zip(xs,ys))/(st.pstdev(xs)*st.pstdev(ys))
            check(r['corr'][i][j],rho)


def audit(path):
    samples = defaultdict(list)
    data = []
    seen = set()
    with gzip.open(path,'rt') as stream:
        for line in stream:
            trial = json.loads(line)
            name,d = trial['name'],trial['design']
            key = (name,d['seed'])
            assert key not in seen, key
            seen.add(key)
            assert len(trial['arms'])==len(trial['results'])==2, key
            if d['control_skew'] is None:
                b = d['baseline']
                assert trial['arms'][0]['rows'][:b]==trial['arms'][1]['rows'][:b]
            for label,a,r in zip(('control','treatment'),trial['arms'],trial['results']):
                assert len(a['rows'])==sum(d[k] for k in ('baseline','shock','recovery'))
                verify(a,r,d)
                m = r['markets'][0]
                # Restricted waiting time includes censored paths through the observation limit.
                wait = d['recovery'] if m['recoveryStatus']=='censored' else m['recovery']
                data.append(dict(study=name,seed=d['seed'],arm=label,**m,restricted=wait,portfolioDD=r['portfolioDD'],
                                 exposure=r['groups'][0]['exposure'],makerPaise=r['groups'][0]['pnl']))
            samples[name].append(data[-2:])
    assert seen, 'Empty campaign'
    print('Verified',len(data),'arms')
    return samples,data


def report(samples,data):
    assert list(samples)==['A','B','C30k3','C30k8','C90k3','C90k8']
    for pairs in samples.values():
        assert [a['seed'] for a,b in pairs]==list(range(1,31))
    with open(root/'paired.csv','w') as f:
        writer = csv.DictWriter(f,fieldnames=data[0],lineterminator='\n')
        writer.writeheader()
        writer.writerows(data)
    rng = random.Random(1977)
    with open(root/'summary.csv','w') as f:
        out = csv.writer(f,lineterminator='\n')
        out.writerow('study metric n Cmean Cmedian Csd Tmean Tmedian Tsd Dmean Dmedian Dsd lower95 upper95'.split())
        for name,pairs in samples.items():
            assert [a['seed'] for a,b in pairs]==list(range(1,31))
            print(name,[Counter(p[i]['recoveryStatus'] for p in pairs) for i in (0,1)])
            for key in ('shockBid','drawdown','recovery','twoSided','volume','exposure','makerPaise','portfolioDD','restricted'):
                good = [(float(a[key]),float(b[key])) for a,b in pairs if None not in (a[key],b[key])]
                if len(good)<2:
                    out.writerow([name,key,len(good)]+['']*11)
                    continue
                diff = [y-x for x,y in good]
                n = len(diff)
                boot = sorted(sum(rng.choices(diff,k=n))/n for _ in range(10000))
                stats = [fn(v) for v in (*zip(*good),diff) for fn in (st.mean,st.median,st.stdev)]
                out.writerow([name,key,n]+[round(v,5) for v in stats+[boot[249],boot[9749]]])


if __name__=='__main__':
    if len(sys.argv)>1:
        audit(sys.argv[1])
    else:
        report(*audit(root/'runs.jsonl.gz'))
