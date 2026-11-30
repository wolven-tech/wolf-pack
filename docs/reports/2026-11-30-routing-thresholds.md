# Routing thresholds on a real catalogue

Measured 2026-11-30. Result: the floor goes from 0.22 to **0.33**; the gap stays at **0.03**
(`crates/wolf-pack/src/router.rs`).

## How

- **Catalogue:** a real skill source of 33 engineering skills (a private repository, not
  committed here; entry names are left out of this report). Every skill was submitted and
  accepted into a scratch store, then indexed into a scratch Prime 0.30.2 on another port with no
  sync, so nothing reached a hosted tenant.
- **Requests:** 33, written before looking at the scores. 25 have exactly one right entry, one
  request per entry for 25 of the 33 entries. 8 have no right entry (baking, translation, travel,
  weather, poetry, a Kubernetes ingress, eslint rules for React, groceries).
- **Scores:** `pack route "<request>" --client claude-code --audience everyone --scores`, the
  top two offered entries with their raw cosine.

## Results

| Requests | Count | Right entry first | Best cosine | Gap from first to second |
|---|---:|---:|---|---|
| with one right entry | 25 | 25 | 0.349 to 0.727, median 0.571 | 0.051 to 0.518, median 0.229 |
| with no right entry | 8 | n/a | 0.101 to 0.314; 7 of 8 at 0.180 or less | n/a |

- Every request with a right answer put it first.
- The lowest right answer scored 0.349. The highest wrong one scored 0.314: "configure eslint
  rules for React" against a TypeScript tooling entry, which is adjacent but not the right skill.
- The smallest gap between a right answer and the runner-up was 0.051.

## Decision

| Threshold | Before | After | Why |
|---|---|---|---|
| Floor | 0.22 | 0.33 | 0.22 would have routed the eslint request to the TypeScript entry. 0.33 sits between the highest no-answer (0.314) and the lowest right answer (0.349), so on this set every right answer passes and every no-answer is refused |
| Gap | 0.03 | 0.03 | no right answer came within 0.051 of its runner-up, so the gap never triggered; raising it to 0.05 would have turned one clear answer into a question |

The example hub's routes are unchanged by the new floor: its right answers score 0.460 to 0.737
and its no-answers 0.013 to 0.203.

## Limits

- 33 requests on one catalogue. The margin between the highest no-answer and the lowest right
  answer is 0.035; a larger request set may close it.
- The requests are written by one person and are short. Real requests from `hub.route.decided`
  events (recorded when a hub turns usage on) are the better sample: re-measure from them once a
  hub has a few weeks of them.
- Scores depend on Prime's embedder; a Prime upgrade needs a re-measure.
