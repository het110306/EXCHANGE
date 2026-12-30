# CRASH: plan

Status: **approved 30 December 2026, with the additions in section 12. Parameters were frozen before any deep-book simulation was run.**
Figures marked *computed* are exact arithmetic on the formula below. Figures marked *estimate* are unmeasured.

## 1. Question and comparison

Was it the selling, or the missing liquidity? One seed, two arms, ALPHA only.

| | Control | Treatment |
|---|---|---|
| Forced selling on ALPHA | yes | same turns, same agents, same requested lots |
| Makers | all 15 keep quoting | 14 of 15 cancel and stop quoting ALPHA for the shock |

Fills may differ. Requested and filled forced lots are reported separately in each arm.

The primary outcome is maximum ALPHA drawdown over shock plus recovery, using the existing `analyze()` definition: the largest peak-to-trough fall over executed prices, starting from the last pre-shock price. The effect is treatment minus control, in percentage points.

## 2. Frozen parameters

After approval these change only if a **baseline-only** run fails a gate in section 4. In that case I stop, add a dated amendment here and ask you. No crash result can change them.

| Parameter | Value | Reason |
|---|---|---|
| Hero seed | 1 | You fixed it. |
| Study seeds | 1–30 | Same set as the published research. |
| Population | 15/5/5/10/5/10 | Published population, unchanged. |
| Baseline (warm-up) | 2,000 turns | Fills every ladder. See section 4. |
| Shock / recovery | 200 / 600 turns | Published windows, unchanged. |
| Forced-selling intensity | 65% | Published Flash and Breaker value, unchanged. |
| Forced sale size | 8 lots (`2 + 65/10`) | Published Flash rule, unchanged, so the size is not chosen to suit the deep book. |
| Makers withdrawn | 90%, so 14 of 15 | Published study A value. |
| Ordinary strategies and order sizes | unchanged, 1–4 lots | Only maker depth and balances should differ from the old model. |
| Maker half-spread | 2 ticks | Existing value. |
| Ladder levels | 48 per side per maker, 1 tick apart | Clears the 40-level target even if the inner levels are eaten. |
| Ladder market | ALPHA only | The question is about ALPHA. BETA and GAMMA keep the old two-sided quote, which avoids about two thirds of the extra commands. |
| Hump distance `h` | 8–24 ticks, drawn once per maker | Makers differ, and depth peaks away from the touch. |
| Shape | 2 at the centre, 10 at `h`, 3 at the edge | Thin touch, thick middle, tapering tail. |
| Size noise | 50–150% per level | Varied sizes from each maker's own stream. |
| Large orders | 1 level in 12, ×4 | Occasional large resting orders, giving a right-skewed size distribution. |
| Opening balance | ₹5,00,000 and 4,000 units per symbol | Exactly 100× the old account. The largest possible ladder side is 1,992 lots *(computed)*, or about ₹49,800 at ₹25. |
| Inventory skew | 3 ticks per 1,000 excess units | The old rule (3 ticks per 10 of 40 units) at the same 100× scale. |
| Bootstrap | 10,000 resamples, RNG 1977, ranks 250 and 9,750 | Same method as the published intervals. |

### Ladder formula

All integer arithmetic. `x` is the distance in ticks from the maker's centre, for `x = 2..49`.

```
centre   = mid - (inventory - 4000) * 3 / 1000     mid as in the old rule, else last price
shape(x) = 2 + 8x/h                     if x <= h
           10 - 7(x-h)/(49-h)           if x >  h
u        = 50 + draw(101)
j        = 4 if draw(12) == 0 else 1
lots(x)  = max(1, shape(x) * u * j / 100)
bid at centre - x, ask at centre + x
```

- Each maker gets a **second** random stream for `h`, `u` and `j`. The old stream takes no extra draws, so ordinary decisions stay aligned with the old model.
- All 192 draws happen on every ALPHA maker turn, even when that maker is withdrawn. The arms therefore stay aligned after the shock.
- A level below 1 tick is skipped, not clamped, so orders cannot pile up at the minimum price.
- As today, a maker cancels its old ALPHA quotes before placing new ones.

*Computed* for a full book: about 375 lots per maker per side and 5,600 lots per side in total. That is roughly 41 lots at the first level, 765 within 10 ticks and 164 at the peak level. The real book will be lower or offset, because ladders are centred at different times and get partly filled.

### What this arithmetic already implies

About 91 forced sales are expected, or 728 requested lots. That is about 13% of a full bid side, but about twice one maker's ladder. So before any run we should expect a small fall in control and a much larger one in treatment. See section 9.

## 3. Changes in Rust

| File | Change |
|---|---|
| `venue.rs` | `funded(count)` keeps its signature and calls a new function that takes cash and units. |
| `session.rs` | A new constructor for the deep venue. `--lab` is unchanged. |
| `agents/mod.rs` | A `Profile` (cash, units, skew divisor, optional ladder). The default is the old profile. |
| `agents/strategy.rs` | Makers use the ladder on ALPHA only when the profile has one. |
| `agents/crisis.rs` | A `Crash` scenario whose control is `Flash`, plus optional fields `deep`, `withdraw` and `levels`. |

`src/` (matching, settlement, accounting) is not touched.

`Crash` requires `deep`. Omitted fields mean the old behaviour. The LAB screen's scenario list does not change.

**Hard-coded balances found**

| Where | Value | Handling |
|---|---|---|
| `venue.rs:20-21` | 500,000 and 40 | Becomes the default profile. |
| `strategy.rs:75` | 40 | Reads the profile. |
| `crisis.rs:91` | 500,000 (cash-call buffer) | Reads the profile. |
| `crisis.rs:296`, `tests.rs:47-48, 161` | 675,200, 50,200,000, 4,020 and 40 | Existing tests, left alone. New tests derive their own totals. |
| `research.ts:87` | 40 | Uses 4,000 only when `design.deep` is set. |
| `research.ts:1`, `API.md` | 4,020 (documented bound) | Text notes the deep bound. |
| `research/audit.py:48-66` | 500,000 and 40 | Left alone. It audits the old archive only. A new script covers the deep runs. |

**New response fields, only when requested**

- `levels: true` adds `"levels": [[[ticks, lots], …bids], […asks]]` for ALPHA to each row.
- `deep: true` adds `"forced": [requested, filled]` to each row.

## 4. Warm-up

Each maker acts once per 50-turn round and picks ALPHA one time in three. After `R` rounds, the chance that some maker has never quoted ALPHA is at most `15 × (2/3)^R`.

| Turns | One seed | Any of 30 seeds |
|---:|---:|---:|
| 1,000 | 0.45% | 13.5% |
| 1,500 | 0.008% | 0.23% |
| **2,000** | **0.00014%** | **0.004%** |

I chose 2,000 because it makes an unfilled ladder negligible across the whole study.

**Baseline-only gates**, checked on seeds 1–30 over the last 300 baseline turns, before any crash run:

1. All 15 makers have resting ALPHA orders at turn 2,000.
2. At least 40 occupied levels per side on every turn.
3. Total depth between 1,000 and 10,000 lots per side.
4. No rejected orders.

## 5. Keeping old results byte-identical

1. Before any change, build `main` and save the raw gateway responses for all six scenarios, plus a main-venue agent run.
2. After the change, compare the same requests byte for byte.
3. Regenerate all 180 published pairs and `cmp` them with `research/runs.jsonl.gz`.
4. Run every existing Rust, Python and browser test unmodified. Browser tests overwrite tracked screenshots, so they run in a disposable checkout.

`defaults` in `research.ts` gains no keys, because it is written into the archive.

## 6. New tests

- Cash and units conserved, and holds matching the book, on **every** turn in both arms.
- Both arms identical through turn 2,000, including per-level depth.
- Same turns, agents and requested lots for forced sales in both arms.
- Same seed gives the same output. A different seed does not.
- The 14 withdrawn makers have no ALPHA orders on any shock turn, and the fifteenth can still quote.
- Per-level depth sums to the existing depth totals on every row.
- No rejections in the deep profile.
- Old profile: response bytes match the saved ones.

Development tests use seed 1977, so I do not see the hero result while building.

## 7. Recording, study and timing

**Commands** (in `terminal/`): `npm run crash:record` and `npm run crash:study`. Both use the existing experiment endpoint, as `studies.mjs` does.

**Hero file:** `terminal/public/crash/seed-1.json`, plain JSON with one turn per line.

```
{ format, commit, design, profile, tick_paise, first_turn, shock: [2001, 2200],
  arms: [ { name,
            start: { bids: [[ticks, lots]…], asks: […] },
            turns: [ [last, bidLots, askLots, spread,
                      bidChanges, askChanges,            // [ticks, newLots], 0 removes
                      fills,                             // [ticks, lots, buyAggressor]
                      requested, filled] … ],
            events, result } × 2 ] }
```

- It stores turns 1,401–2,800. The first 300 exist only to fill the landscape behind the opening shot.
- `result` is computed from the full run, including the warm-up.
- The page rebuilds depth from the changes and checks it against the engine's totals on every turn. A mismatch shows an error instead of a picture.
- Expected size is under 1 MB *(estimate)*. The limit is 5 MB.
- The recorder refuses to run on a dirty tree, so the commit hash is true. **Part A therefore needs two commits:** the code, then the recordings made from it.

**Study:** seeds 1–30, saved as `research/crash.csv` (one row per arm) and `research/crash-summary.json`. It covers drawdown, shock-only drawdown, bid lots, lowest price, requested and filled forced lots, and recovery. Each paired difference has its mean, median, SD and 95% interval. All 30 seeds are kept, and seed 1's rank among them is reported.

**Cost:** each ALPHA maker turn becomes about 192 commands, or about 108,000 extra commands per pair *(estimate)*. The engine clones and reconciles a book of about 1,400 more orders for each one. I will measure time per pair on this M5 and report it. The engine will not be rewritten.

## 8. Hero screen

A separate Vite entry, `crash.html`, with its own CSS. It needs no login, token or gateway. `npm run crash` builds and opens it. Three.js (MIT) is the one new dependency, pinned in the lockfile and added to `DEPENDENCIES.md`.

### Drawing the terrain at 60 fps

- Each arm's depth goes into one GPU texture: price × turn, with bid and ask lots in two channels. It is uploaded once.
- One static grid mesh covers 300 visible turns with 4 columns per tick. The vertex shader reads heights from the texture. Playback changes only a time offset, so no geometry is rebuilt.
- For a range of about 160 ticks that is about 190,000 vertices per arm *(estimate)*, doubled in split view.
- Contour lines, hairlines, fog and the soft sheen are computed in the fragment shader. Fine points are one extra draw call on the occupied levels.
- The price river is one ribbon and the sparks are one instanced draw. Bloom runs at half resolution.
- Pixel ratio is capped at 1.5 and steps down to 1.25, then 1.0, if frames run slow. I will measure frame times at full screen in single and split view.

### Keeping the picture honest

- Height is linear in lots. Both scales are fixed for the whole recording, identical in both arms and labelled.
- The price range is every occupied level and trade in either arm, rounded out to 10 ticks. The height range is the largest single level in either arm.
- Heights at each tick and turn are exact. Between them the surface is interpolated, and a level next to an empty price falls to zero within half a tick, so the canyon is never filled in. The screen says "Smoothed between turns".
- The river sits at the true last price, even when that is at the canyon's edge.
- Each spark is one real fill. Icy blue means the buyer was the aggressor, amber the seller.
- Drawdown reads "—" before the shock.

### Sequence and controls

- **1x is 15 turns per second**, constant throughout: about 20 s calm, 13 s shock, 40 s recovery.
- Opening: a glide over the calm book in the control arm, through the shock and 100 recovery turns. It then returns to 30 turns before the shock and plays the treatment arm to the end. Any input stops the automatic sequence.
- Play/pause, a scrub bar with the shock marked, 1x/2x/4x, an arm switch, and a split view sharing one clock and one camera. Drag orbits and R resets.
- Text: the title, price in rupees, drawdown, bid lots, scale labels and "Simulated market, recorded engine run, seed 1". Existing black/amber palette and fonts.
- Reduced motion: starts paused, no camera glide, no spark animation.

### Checks

A browser check covers loading without a gateway, scrubbing, arm switching, split-view sync, reduced motion and console errors. I will then take screenshots at calm, mid-shock and recovery in both arms, review them critically and fix what looks cheap.

## 9. Weakest assumption

**The liquidity withdrawal is imposed, not chosen, and it removes about 14/15 of the book.** With the same selling, a deeper fall in treatment is close to mechanical. The experiment can measure *how much* the missing makers matter in this model. It cannot show that real makers would leave, or why.

Other limits:

- **Two arms do not fully answer the title.** They show the effect of withdrawal *given* selling. They do not show what withdrawal does without selling. See decision 1.
- **Makers react slowly.** Each re-quotes ALPHA about once per 150 turns, so "keeps quoting" mostly means leaving a resting ladder in place.
- **Inventory skew is almost inactive** at 100× balances. Control makers barely lower their bids after buying, which may flatter control.
- **Treatment depends on one surviving maker**, whose ladder varies by seed. That is why the 30-seed summary matters.
- The ladder shape is a plausible choice, not fitted to market data.

## 10. Decisions made

1. The 30-seed study includes the withdrawal-only comparison. The hero stays a two-arm pair.
2. Part A is two commits: code, then the recordings made from it.

## 11. Order of work

1. Create branch `crash` and save the old outputs.
2. Build the deep profile, scenario and tests. Run the baseline gates.
3. Prove the old results are identical. Commit the part A code with this plan.
4. Record seed 1, run seeds 1–30 and commit the recordings.
5. Build only the terrain, river, sparks, lighting and camera. Save the three look screenshots and **stop for review**. Report tests, byte identity, timings, seed 1, the four cases and the 30-seed summary.
6. After approval, build the controls, split view and opening, check them, review the screenshots and commit part B. Nothing is pushed.

## 12. Additions on approval

Written before any deep-book run.

### Outcomes beside drawdown

When bids run out, forced sales go unfilled and the last price stops moving, so drawdown alone can make the worst moment look calm. Drawdown stays primary. Every arm also reports the following.

| Outcome | Definition |
|---|---|
| Unfilled share | 1 - filled / requested forced lots, over the shock. Undefined in cases without forced selling. |
| No-bid turns | Shock turns that end with zero ALPHA bid lots, out of 200. |
| Ladder edge reached | Whether any shock trade printed at or below the lowest bid price in the ladder the surviving maker (the fifteenth) most recently placed. The lowest price and that edge are also reported. |

The first two get paired differences and intervals. For the edge, each case reports a count out of 30.

The engine rows gain `edge` with `deep: true`. It is the lowest bid price of that maker's latest ladder.

### Four cases

| | Makers stay | 14 of 15 leave |
|---|---|---|
| No forced selling | neither | withdrawal only |
| Forced selling | selling only | both |

`Crash` gives selling only against both. `Withdrawal` with `deep` gives neither against withdrawal only. Both designs use 65% selling intensity and `withdraw: 90`, so all four cases share seeds, warm-up and random draws. Every baseline row must be identical across the four cases for each seed. The study stops if one is not.

Interaction = both - selling only - withdrawal only + neither, computed per seed, with the same bootstrap. It is reported for drawdown, bid lots and no-bid turns. The unfilled share has no interaction, because it is undefined without selling. The result is stated plainly even if it is unclear or dull.

### Empty book on the hero screen

With no bids, the screen shows a small "NO BIDS" state and the price river dims, because that price is stale. Unfilled forced lots sit next to drawdown. No fall is animated unless trades printed it.

### Look checkpoint

After part A is committed, only the terrain, river, sparks, lighting and camera are built, from the real seed 1 recording. Three 1920x1080 screenshots go to `docs/crash/look/`: calm, the first turns of the shock in treatment, and the same turn in control. Then work stops for review.

Makers re-quote about every 150 turns, so the terrain may look like extruded stripes. That may be fixed only with lighting, contour detail, camera angle and time scale. Depth is never invented and frozen parameters do not move.

## 13. Build notes

- 30 December 2026: all four baseline gates passed on seeds 1-30. Over turns 1,701-2,000 the lowest values were 47 levels and 5,031 lots per side. No parameter changed.
- The opt-in settings are a separate `deep` object beside `design` in the request, not extra fields inside it. The existing tests build `Design` directly, so new fields there would have forced edits to them.
- Look checkpoint: the thin price line and the sparks sit at exact recorded prices. The soft glow on the canyon floor followed the average last price within ten turns, because the last price bounces between bid and ask. It is light, not data, and part B must label it. A jump between two prints is drawn faintly, because nothing traded in between.
- Hero screen: the glow now averages last prices within three turns and five ticks of each other, and says so on screen. That keeps it on the exact line during the fall.
- One camera path serves both arms. It is computed from both arms' prices, so the view never hints at which arm is showing.
- Bare floor carries one dot per empty price every fourth turn and a line every ten ticks. It is a scale, not depth.
- Seed 1 has no bids from turn 2,119 to 2,207. The screen says "price stopped: nobody left to buy" only until 2,163. At 2,164 buyers lifted the asks and the price printed higher with the bid side still empty, so from there it says "last trade was a buyer paying the ask".
- The recovery measure is left off the screen because it is misleading here. See [RESULTS.md](RESULTS.md).
- Frame times on a MacBook Air M5 at 1470x956 and 2x, pixel ratio capped at 1.5: 16.7 ms median between displayed frames in single and split view, with no late frames. The work per frame is about 6 ms in either view, or about 12 ms when the GPU runs at a low clock. `node crash-perf.mjs` repeats this.
- Final cut: 1x is 12.5 turns per second, not the 15 planned above. The opening plays makers stay from turn 1,900 to 2,225, then makers gone from 1,970 to 2,230, and lasts about 47 seconds. Closing the card carries on from there. The scale label is a fixed bar in the corner, 100 lots long at the middle of the front edge.
- The repository keeps three stills: [calm](look/1-calm.webp), [turn 2,100 without makers](look/2-turn-2100-makers-gone.webp) and [split view](look/3-split-turn-2100.webp).
