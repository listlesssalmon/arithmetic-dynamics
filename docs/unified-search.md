# Search controls and outcomes

`search --degree D` accepts exactly one positive threshold from `--points N`, `--period N`, and `--tail N`. Orbit and count targets are lower bounds. The elementary formulas for period `d+1` and fixed-point tail length `d` are available in `auto` and `explore`. They enable elementary goals even in degrees above the assignment engine limit. Ordinary assignment engines support 24 nodes, hence fixed-point tails of at most 23 arrows. The signed engine supports up to 24 magnitudes or 48 vertices. Methods generating PTE, partial-fibre or lattice inputs have separate bounded domains in the planner.

## Bounds and output

- The default global deadline is 120 seconds. `--seconds` controls wall time, including setup and verification. The scheduler and verifier poll the deadline, so process cleanup and saving logs can add a small delay.
- `--jobs` sets maximum concurrent search workers (default 2). `--budget` sets the run’s quota limit (default 50 million point-search units or 400 million orbit-search units). The coordinator uses bounded waves and deterministically divides undersized allocations among waiting tasks. A wave can retain about a quarter of the remaining quota for later waves. Completed workers return unused reservations when a work total is known. Interrupted or failed jobs are conservatively charged their reservation.
- Candidate normalisations, sparse lattice vectors and meet-in-the-middle leaves are different units. Native counters and the unit name appear in per-job outcomes. Setup time, exact graph checks and verification also consume wall time. Where emitted, setup records and snapshots preceding a witness are in worker logs. Summing units is an allocation rule, not a measure of CPU cost.
- `--continue` allows further search after a hit. With the default stopping rule, other jobs may be interrupted once the coordinator has accepted a witness.
- `--invariant-fallback` permits a fibre candidate with a forward-invariant set to contribute a point lower bound when its complete graph exceeds the resource cap. The ordinary search prefers a complete graph on equal counts. The exact graph and lower-bound certificates have distinct shapes. Direct fibre modes accept `--invariant-fallback 1`.
- `--output DIR` selects the parent directory for unique run directories. `run.json` records the build and configuration. Each job records its input recipe, stdout, stderr and outcome. A worker report is a candidate. A verified improvement receives a separate verification record and updates `best.json`.

| Summary field | Interpretation |
| --- | --- |
| `status=target_reached` | A verified witness meets the target. |
| `status=verified_below_target` | An incumbent was verified and fell below the threshold. |
| `status=bounded_search_unsuccessful` | No eligible witness was accepted under the run’s limits. |
| `status=no_applicable_engine` | The selected strategy has no method for these parameters. Zero jobs. |
| `status=internal_error` | Job execution, verification or coordination failed. Inspect logs. Invalid arguments and incompatible checkpoint inputs produce command errors. |
| `termination` | Why the run ended, for example `time_limit`, `work_budget`, `finite_space_exhausted` or `bounded_plan_finished`. Finite exhaustion applies only to the planned and checked domains. |

Inspect both status and termination. Successfully recorded bounded outcomes normally exit zero, including no applicable engine. Invalid input and internal failure exit nonzero. Every miss is scoped to the tested domains, parameters and limits.

## Checkpoints and cancellation

`--resume RUN-DIR` reopens a compatible checkpoint, performs exact reverification of any inherited incumbent, and writes a new linked run directory. A resumed incumbent has `origin=inherited_reverified` and `reproduction_level=null`. The task object records the nominal recipe for verification and audit, not a claim about what actually ran. New verified improvements have `origin=current_execution`. A new deadline, budget, worker count, and destination may be set. A resumed run can enable `--continue`. The goal, strategy and invariant-set policy stay fixed.

Checkpoints are tied to the schema, application version, build configuration, source and retained inputs. The loader recomputes the plan, checks task identities and cursor ranges, checks the saved payload checksum, and rechecks the mathematics. The fingerprint is a consistency check, not historical attestation. Old format checkpoints require a fresh run. Completed jobs can be skipped and retained fibre searches can advance by candidate cursor. Input grouping can be repeated. An interrupted meet-in-the-middle worker restarts its join. Finite exhaustion and early success are reported separately.

Workers and graph verifier subprocesses monitor a pipe held by the coordinator. A normal stop kills and reaps workers, while coordinator termination closes the pipe so surviving children exit. An externally killed coordinator cannot write a final summary. Its last persisted checkpoint is usable if it is complete and compatible.

## Direct modes

| Mode | Common choices |
| --- | --- |
| `verify` | `--coeff A0,A1,…` with optional `--grid`, `--radius`, `--growth`, `--refine 0`. `--coeff F --conjugate G --scale S --offset T` checks `G(Sx+T)=Sf(x)+T`. `--degree D --orbit X,… --kind cycle\|tail` verifies ordered data. |
| `pte` | Supply `--a` and `--b`, or use retained pairs. `--generate 1 --degree D --bound H` groups integer root subsets capped by the budget. |
| `multiple` | Use `--norms` in degrees 2, 4 or 6, or supply two or more complete fibres as `--sets 'A;B;C'`. Set `--fibres` to choose the number of generated fibres. The sextic bound is on the positive parameters, so their sum can be larger. |
| `partial` | Use `--roots`, optional `--second` for a prescribed common level, or sampled normalisation with `--bound`, `--denominator`, `--offsets` and `--broad 1`. Generate symmetric cores with `--core-limit`. `--interval N` selects exact LLL and bounded sparse search instead. |
| `lift` | Degree means output degree. Use a retained pair or `--a` and `--b`. Choose `--orientation`, an optional `--root`, explicit `--u` or `--params`, or coordinate bounds for automatic proposals. |
| `cycle`, `odd-cycle`, `tail` | Use explicit `--points`, default retained nodes, or `--length` with generation bounds. A full-width untruncated search on a fixed admissible grid tests every applicable image assignment up to its first witness. Lower widths use trial, seed and width controls for heuristic local reassignment. Rational nodes use `p/q`. |

[Mathematical algorithms](algorithms.md) · [Release acceptance](release.md)

For a bounded generated-node example above the elementary cycle bound, use
`arithmetic-dynamics search --degree 17 --period 20 --strategy explore --seconds 15`.
The generated integer grids and signed image assignments are part of the search, and the resulting polynomial is verified before it contributes to the goal.
