# CRASH: results

Simulated outcomes under the frozen design in [PLAN.md](PLAN.md), run once from commit `fec2a22`. Seeds 1–30, all kept.

## Answer

**In this model it was neither on its own. It was both together.** Selling into a full book cost 1.59 points of extra drawdown. Makers leaving without selling cost 1.57. Both together cost 12.63, about four times the sum of the two. The interaction is +9.47 points [8.13, 10.91].

## Four cases (means over 30 seeds)

| | Neither | Selling only | Withdrawal only | Both |
|---|---:|---:|---:|---:|
| **Max drawdown %** (primary) | 1.06 | 2.65 | 2.63 | **13.69** |
| Mean ALPHA bid lots in shock | 5,600 | 5,375 | 365 | 168 |
| Forced lots requested | – | 737.6 | – | 737.6 |
| Forced lots filled | – | 737.6 | – | 552.9 |
| Unfilled share % | – | 0.00 | – | **24.53** |
| Shock turns with no bids (of 200) | 0 | 0 | 0 | **49.8** |
| Seeds with any no-bid turn | 0 | 0 | 0 | 25 |
| Seeds reaching the surviving maker's ladder edge | 0 | 0 | 0 | **25** |

## Paired effects

Mean difference with exploratory 95% percentile bootstrap interval, n = 30, not adjusted for multiple comparisons.

| Effect | Drawdown, points | No-bid turns | Unfilled share, points |
|---|---:|---:|---:|
| Makers leaving, given selling (the hero pair) | +11.05 [9.73, 12.43] | +49.77 [35.70, 63.93] | +24.53 [17.70, 31.68] |
| Makers leaving, no selling | +1.57 [1.33, 1.83] | 0 | – |
| Selling, makers stay | +1.59 [1.50, 1.68] | 0 | – |
| Selling, makers gone | +11.06 [9.71, 12.46] | +49.77 [35.63, 64.40] | – |
| **Interaction** | **+9.47 [8.13, 10.91]** | +49.77 [35.50, 64.03] | – |

## Seed 1 (the hero)

| | Makers stay | Makers gone |
|---|---:|---:|
| Max drawdown % | 2.43 | 10.98 |
| Lowest price | ₹24.10 | ₹22.30 |
| Forced lots filled / requested | 688 / 688 | 430 / 688 |
| Unfilled share % | 0 | 37.5 |
| Shock turns with no bids | 0 | 82 |
| Reached the ladder edge | no | yes, exactly at ₹22.30 |

Its drawdown effect is +8.55 points, 17th largest of 30. It is a slightly mild seed, not a lucky one.

## Read this with care

- **Drawdown in "both" is a floor, not a measurement of the full fall.** In 25 of 30 seeds the price reached the last bid of the one remaining ladder. After that there was often nobody to sell to, so the price stopped while selling went on. The 48-level ladder partly sets the size of the number.
- **The direction was close to built in.** Forced selling is about twice one maker's ladder. The size of the interaction is a property of this design, not of real markets.
- **Do not use the recovery measure here.** It counts one trade at the old price as recovery. In a nearly empty book a single small buy can do that, so seed 1's treatment "recovers" after one turn.
- The withdrawal is imposed. Nothing here shows that real makers would leave.

## Reproduce

From `terminal/`, on a clean checkout: `npm run crash:record` and `npm run crash:study`. The study checks that the 2,000 baseline turns are identical in all four cases for every seed. [crash.py](../../research/crash.py) rederives each outcome from the [recorded rows](../../research/crash.jsonl.gz) independently of the terminal code. Outputs: [per-case outcomes](../../research/crash.csv) and [effects](../../research/crash-summary.json).
