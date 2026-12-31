# Arithmetic dynamics over the rationals

**arithmetic-dynamics** is a repo combining a Rust program for investigating rational preperiodic points on polynomials, combined with some details of constructions (in the Mathematics folder). Combining these two things is probably questionable, but we are where we are.

## Mathematical Material
The [manuscript](mathematics/manuscript.pdf) gives the background to the searches for rational preperiodic points. These shorter notes cover some further examples.

- [Degree seven](mathematics/degree_seven.md) gives 17 points by raising the degree of a Prouhet–Tarry–Escott construction.
- [Even reflection](mathematics/even_reflection_construction.md) gives examples from degree 2 through 14, including infinite families in degrees 6 and 8.
- [Odd polynomials and their fibres](mathematics/odd_polynomials.md) includes the degree-15 example with 25 points, a composition of two cubics and examples with all finite fixed points rational.

## Software README

[Discover and investigate examples](#discover-and-investigate-examples) · [Claims and limits](#claims-and-limits) · [Development](#development) · [Portraits and discovery](#portraits-and-discovery) · [Research workflows](#research-workflows)

`adyn` is a lightweight exact-arithmetic tool for polynomial dynamics over the rationals. It is a single Rust package containing a reusable library and CLI. The core program needs Rust 1.85 or newer to build. SVG output also requires Graphviz. Python is optional for the independent checks.

From the repository root, install the CLI and try a few examples.

```sh
cargo install --path . --locked
adyn points "x^2 - 29/16"
adyn inspect "(x^5 - 125*x^3 + 3004*x)/720"
adyn orbit "x^2 - 29/16" --start 3/4
adyn interpolate --cycle "0,1,2"
adyn generate --degree 13 --count 10 --certificate examples.json --json
adyn construct cycle --degree 20 --svg cycle.svg
adyn search cycle --degree 15 --length 18 --seconds 600 --seed 1
```

Run `adyn help` for the concise command reference. Rational arithmetic uses `num-bigint` and `num-rational`. Coefficients and points are never converted to floating point.

### Discover and investigate examples

Build with `cargo build --release --locked` and use
`target/release/adyn` to try this checkout alongside an older installation.
Nested help such as `adyn fibre raise --help` prints the command group.

| Question | Starting point |
|---|---|
| What is the complete graph? | `points` for a tree, `analyse` for structural JSON |
| Which constructions produce many points? | `search points` |
| Does a finite orbit have exact preperiod m and period n? | `search orbit` |
| Which configurations are available? | `pte list` |
| Can I preserve some arrows while changing a polynomial? | `search points --base ... --preserve ...` |
| Can I recover more evidence from an earlier run? | `research retry` and `research export` |

#### From a small seed to a complete graph

```sh
adyn fibre raise --roots -1,1 --support -2,2,3 --min-complete-points 8
adyn search points --degree 3 --source known --grid 0,4 --min-points 8
adyn analyse 'x+(3-x)*(x^2-1)/3' --target -1
```

The first command finds an eight-point graph from a six-point projective
seed. For `fibre affine` and `fibre raise`, the historical `--min-points`
means `--min-seed-points` and includes sampled preimages. Setting
`--min-complete-points` requests enumeration without a preliminary cutoff,
even for an empty finite seed. Supplying both thresholds deliberately screens
seeds first. A failed enumeration leaves the seed and reason in
`results.unresolved`. An empty finite invariant subset certifies only infinity
for a polynomial of degree at least two. All three count options include infinity.

The second command derives the parameter 3 from the two arrows 0 and 4
mapping to −1. It also tries the reversed PTE assignment. The third command
returns the verified finite graph as a table with component indices, exact
preperiods and periods, cycle multipliers, rational indegrees and critical
flags. Backward layers give shortest reverse distances within that graph.
The target must be preperiodic. Each fibre gives the roots and quotient of
F minus its image. The fixed cofactor uses F minus x. Coefficient arrays
are ascending. Full fibre pairs appear under `pte`. The centred parity
test uses affine conjugation. Decompositions have a monic inner polynomial
with zero constant term and are checked by exact recomposition.
`inspect` reports `root_status` and `analyse` reports `critical_status`.
An incomplete rational-root calculation can omit roots. A complete empty
list proves absence. The identity has all rational points fixed.

#### PTE data and automatic supports

```sh
adyn pte list --size 9
adyn pte list --size 8 --source all --parameter-height 3 > pairs.json
adyn pte list --input pairs.json
adyn search points --degree 9 --input pairs.json --improve 19 --budget 200
adyn fibre pte --roots -1,1 --height 4
```

Size n is the number of coordinates on each side. Raising gives degree
n+1. The default library source `known` covers sizes 2–10 and 12.
The additional size 9, 10 and 12 entries come from equations (3), (4),
(6) and (7) of [Coppersmith et al.](https://arxiv.org/pdf/2304.11254).
The original entries retain their repository labels. The library makes no
claim that individually stored pairs lie outside known families.

Use `--source families` for generated pairs, or `--source all` to
include individual solutions. The same options work in `search points`
and `search orbit`. The default discovery schedule includes both when
available. Size 9 has stored examples only. Size 11 has no built-in pair.

| PTE size | Raised degree | Construction | Bound |
|---|---|---|---|
| 2–4 | 3–5 | Opposite pairs, zero-sum triples, rational rotations | Parameter height |
| 5 | 6 | Borwein F5 | Parameter height |
| 6 | 7 | Septic raising family | Parameter height |
| 7 | 8 | Gloden F7 | Parameter height |
| 8 | 9 | Quadratic and quartic parametrisations | Parameter height |
| 10 | 11 | Letac–Smyth | Curve steps |
| 12 | 13 | Choudhry–Wróblewski | Curve steps |

```sh
adyn pte list --size 7 --source families --parameter-height 6
adyn pte list --size 12 --source families --curve-steps 3
adyn search points --degree 11 --source all --curve-steps 2 --height 3 --budget 50
adyn search points --degree 13 --source families --curve-steps 1 --grid 0,1 --budget 4 --json
```

For sizes 2–8, `parameter` is the reduced rational input. Its numerator
in absolute value and positive denominator are bounded by `--parameter-height`
(1–32, default 2 except 3 for size 7). Small boxes can yield only degenerate
pairs. For sizes 10 and 12, `parameter` is the one-based index in a
deterministic sequence of rational points. `--curve-steps` (1–12, default
2) counts points visited including the seed. Coordinates grow rapidly.
The step count does not bound coordinate height or imply exhaustive
coverage. Search `--height` independently controls the attachment probes.
Both orientations are tried. Earlier search offsets for degrees 6, 8,
11 and 13 using automatic or all sources may now select different maps.

The formulas for sizes 5, 7 and 10 follow [Borwein, chapter 11](https://www.math.ucla.edu/~pak/hidden/Courses/Borwein-TEP.pdf).
Size 12 uses [Choudhry and Wróblewski, equations (5) and (9)](https://hrj.episciences.org/161/pdf).
The recurrence and seeds are in [the PTE library](src/pte_library.rs).

The import format is a JSON array with rational-string arrays `a`, `b`
and optional `source` and `parameter`, or the output of `analyse`.
Every pair is checked for distinct disjoint coordinates, equal moments
through n−1 and a nonzero constant polynomial difference K. Multisets are
excluded. Import recalculates K and the affine key. The key maps the two
extremes to 0 and 1 in both orders, sorts both sides and takes the least
representation including side exchange. Generated families deduplicate
within a generation run. The original coordinates remain available and
both orientations are searched.

#### Search objectives and constructions

```sh
adyn search points --degree 9 --improve 19 --seconds 3600 --ledger runs.jsonl
adyn search orbit --degree 2 --preperiod 2 --period 3 --grid -29/16 --min-component 8
adyn search points --degree 3 --next 1,0,1 --min-periodic 2 --height 3
adyn search points --degree 3 --base x --preserve -1,0,1 --symmetry odd
adyn search points --degree 4 --base 'x^2-29/16' --preserve -7/4,5/4,-1/4 --direction x
adyn search points --degree 4 --roots -2,0,2 --height 3
adyn search points --degree 4 --from 'x^2-29/16' --budget 20
```

The discovery commands combine inclusive `--min-points` (projective) or
strict `--improve` with finite `--min-fixed`, `--min-periodic`,
`--min-component`, `--min-period` and `--min-preperiod`. Exact
`--preperiod` and `--period` concern the same orbit. `--next` requires
an injectively embedded finite successor vector with zero-based indices,
up to 12 vertices. Other points may exist. These are positive witness
conditions. Enumeration is attempted independently of the sampled count.
An invariant subset can already prove a match. If it falls short and
enumeration failed, the objective remains unresolved. JSON findings include
matches, complete running records and every unresolved candidate. Check
`meets_objective` and the certificate type separately.

Use `--from POLYNOMIAL` or `--catalogue FILE` to extract arrow sets
from complete graphs. These include individual fibres, cycles, components,
the periodic set and the entire finite graph when they fit the target
degree. For each set S the direction is x^(d−|S|) ∏(x−s). All original
points are available as targets. Zero can be preserved as an extra arrow
from the monomial factor. Catalogue representatives above the requested
degree are skipped. Source enumeration uses `--catalogue-limit` (default
1,000,000) and happens before the search clock starts.

The default search uses both orientations of applicable raised PTE pairs,
the family x^d+t and partial raising on consecutive centred integer roots.
Explicit `--source` or `--input` selects PTE only. `--roots` uses each
sampled nonzero level, including partial fibres. For other constructions,
`--base U --direction V --preserve S` gives U + t V ∏(x−s) over s in S.
V defaults to 1 and S to the empty set. This preserves the base arrows
at S and supports one free cofactor parameter. `--symmetry odd|even`
imposes parity in the supplied coordinates. The automatic odd search
also tries x^d+t x.

For each pencil U+tV, an arrow w→y forces (y−U(w))/V(w) when V(w)
is nonzero. An identically satisfied or impossible arrow supplies no
parameter. The scheduler joins equal parameters, tries those with more
distinct inputs first, and includes direct grid parameters. Targets are
marked coordinates or the grid for unmarked pencils. It alternates among
up to 16 sources at a time. `--grid` supplies probes directly. Otherwise
`--height H` uses reduced p/q with |p|, q ≤ H and q positive (default 4,
maximum 512). Discovery grids allow at most 4,096 coordinates. A source permits at most 250,000 input–target pairs.

Defaults are 30 seconds, 1,000 assignments, 10 matches and a complete
grid limit of 10,000. The first limit reached stops the search. Time
checks are cooperative after source generation. Progress goes to stderr
every 100 assignments. Resume with `--offset` set to `next_offset`,
keeping source files, grid, options and program version unchanged.
Deduplication restarts per invocation. Schedule exhaustion covers only the
specified finite assignments. It cannot exclude other maps or settle
unresolved candidates. Use modest budgets as retained evidence occupies memory.

#### Cumulative research

```sh
adyn search points --degree 3 --budget 20 --grid-limit 1 --ledger trial.jsonl
adyn research history trial.jsonl
adyn research retry trial.jsonl --grid-limit 100000
adyn research records trial.jsonl
adyn research export trial.jsonl > evidence.json
adyn verify evidence.json
adyn research import other.jsonl evidence.json
```

Use one writer per ledger. Each normally finished run appends a JSON
line, including runs with no matches. History preserves the original
report. Export, records and retry verify certificates and union closed
sets only for identical polynomials. A verified complete graph supersedes
its subsets. Different maps with the same graph remain separate.
Records are local projective maxima by degree and evidence scope.
No entry is a global optimality claim. Retry attempts completion of
outstanding subsets and appends the outcome. Import accepts closed
certificates, arrays, fibre reports with unresolved witnesses, or one
discovery JSON report. Use the existing catalogue for graph classification.

### Claims and limits

`points` returns a graph only after proving a denominator bound and real escape radius and enumerating the entire resulting grid. If `--limit` is too small it returns an error, not a partial graph. Invariant-set and generated certificates explicitly prove lower bounds rather than complete counts.

`inspect` uses the rational-root theorem with an explicit divisor budget; it is not a general factorisation system. `orbit` distinguishes repetition, certified escape, an arithmetic-size limit and an iteration limit. `conjugacy` decides rational affine conjugacy for polynomials of equal degree at least two; it does not address arbitrary Möbius conjugacy except where a separate invariant certificate says so.

The PTE generator supports degrees 3–11 and 13. Degree 12 would require an ideal rational PTE pair of size 11. No such pair is known, and a rational example would clear denominators to solve the open integer problem. The command therefore refuses degree 12 rather than emitting an uncertified substitute.

### Development

```sh
cargo test --locked
cargo build --release --locked
```

The acceptance test generates and verifies 100 examples in every supported degree and checks the strictly increasing maximum fixed-multiplier invariant. `scripts/independent_verify.py` is an optional Python standard-library arrow checker and is not required by the Rust program.

Historical examples are data returned by `adyn examples`; no manuscript answer table is linked into mathematical algorithms.

### Portraits and discovery

`points` prints each functional component once as a cycle with preimage trees.
Use `--ascii` for ASCII branches or `--summary` to omit trees. `--dot FILE`
writes Graphviz source with no external dependency. `--svg FILE` invokes an
optionally installed Graphviz `dot`; failure explains how to fall back to DOT.
The same exporter handles complete graphs and certified lower-bound portraits.

`construct cycle|tail --degree D` implements the exact binomial families. The
cycle length is `D+1`; the tail has `D` strictly preperiodic steps before its
fixed endpoint. `search cycle|tail` runs a reproducible bounded exact-
interpolation search. It automatically selects odd symmetry for odd-degree,
even-period objectives, reports progress on stderr, and never turns failure in
a bounded or heuristic run into a nonexistence claim. Search certificates can
be checked by both `adyn verify` and `scripts/independent_verify.py`.

#### Searching for longer orbits

Build with `cargo build --release --locked` or install this checkout with `cargo install --path . --locked --force`.

```sh
adyn construct tail --degree 20
adyn search cycle --degree 3 --length 5 --support 0,1,2,3,4 --strategy general
adyn search tail --degree 3 --improve 3 --bound 8
adyn search cycle --degree 15 --length 18 --certificate orbit.json --svg orbit.svg
adyn verify orbit.json
adyn search cycle --degree 35 --length 38 --seconds 60 --workers 2 --memory-mb 256 --json
```

The cubic fixed-support command finds `0 → 4 → 2 → 1 → 3 → 0` after five join leaves. A leaf represents a partial assignment in the modular join. Every accepted cycle or fixed-point tail passes exact degree and arrow checks. A tail length counts the arrows before reaching its fixed endpoint.

Automatic search takes the elementary construction at its baseline length. Above that baseline it selects the signed odd-polynomial strategy for odd degrees and even periods, and the general moment join otherwise. Use `--strategy general` to include asymmetric cycles. With an explicit support the general engine takes actual orbit nodes, and the odd engine takes positive magnitudes (one per antipodal pair). The integer-grid generator tries subsets of 0 through the bound for general searches, or 1 through the bound for odd searches. Supports must determine the interpolant (general: degree < size ≤ 24, odd: floor(degree/2) < magnitude count ≤ 31).

A full-width join can exhaust its finite domain. Narrow joins sample local reassignments. The reported completion flag applies only to the selected supports and symmetry. The search stops at the first verified witness, a completed trial schedule, the leaf budget or the wall-clock budget. The default width is at most 10 general or 12 odd; explicit widths range from 2 to 14. A general tail requires one more support point than its requested length. The default time and leaf limits are 30 seconds and one million leaves. Progress goes to stderr.

Parallel odd trials share their interpolation matrix. The default is one worker and the maximum is four. General joins use one worker. The memory setting budgets estimated aggregate search workspace, including table growth; exact arithmetic and allocator overhead can affect process RSS. A fixed seed and worker count reproduce leaf-budget searches with sufficient wall time. Changing worker count can change the winning trial.
#### Graph signatures and local catalogues

```sh
adyn points 'x^2 - 29/16' --signature ordinary --certificate quadratic.json
adyn verify quadratic.json --signature marked
adyn catalogue import reference.json quadratic.json
adyn catalogue count reference.json
adyn catalogue count reference.json --json > counts-by-degree.json
adyn catalogue export reference.json > representatives.json
adyn catalogue compare reference.json another.json
adyn search cycle --degree 3 --length 5 --bound 7 --count 8 --unique graph --json > run.json
adyn catalogue import reference.json run.json
adyn search cycle --degree 3 --length 5 --bound 7 --count 8 --novel-against reference.json --json
```

The ordinary key includes infinity as a fixed vertex. The marked key identifies that particular vertex. Each key includes its completeness scope and format version. Equality compares the entire canonical string. Directed cycle order is preserved up to rotation. A verified invariant subset carries the prefix `invariant-subset/`; catalogue entries require a complete projective graph over Q.

Multi-result searches default to exact polynomial uniqueness. `--unique conjugacy` compares rational affine changes of coordinate. `--unique graph` compares complete projective graphs. Catalogue novelty checks complete graphs in the same degree. Results with a certified orbit whose enumeration exceeds `--grid-limit` are listed in `results.unresolved` with their certificates and the reason. Use `--json` to retain the full report, or `--certificate NEWFILE` for a batch of certificates. The batch writer requires a fresh filename. Partial results remain available on normal budget termination. Multi-result mode reserves memory for retained results and graph grids. Exact verification uses cooperative time checks. Ordinary first-witness searches keep the Phase 2A defaults.

Count, compare and import print summaries by degree. Add `--json` for the degree-count map, the comparison with full graph keys, or import statistics (added, duplicates, total and added_by_degree). Export writes the certificate array directly to stdout. Fibre commands also accept `--json` for saving certificates or full results.

Import accepts certificate files, certificate arrays, multi-result reports, generated-map certificates, and the complete-graph rows from `data/manuscript.json` and `data/extensions.json`. Import verifies complete graphs and stores one representative per degree, field and ordinary signature. The catalogue stores coefficients and arrows in the complete graph certificate, together with provenance, projective counts and orbit statistics. Subsequent catalogue reads recheck the data. Use one writer per file. Successful updates replace the file by rename. `--grid-limit` bounds catalogue validation and `--catalogue-limit` bounds reference validation during searches.

#### Rational fibre search

Supply distinct roots of a monic polynomial P and any additional rational coordinates to probe. Each distinct nonzero value K of P on this support defines a fibre. Full fibres give ideal PTE partners. Partial fibres also contribute to the search. The search groups equal values once, independent of the ordering of coordinates within a fibre.

```sh
adyn fibre pte --roots -1,1 --support -3,-2,0,2,3
adyn fibre affine --roots -1,1 --support -3,-2,0,2,3 --min-points 4 --count 3
adyn fibre raise --roots -2,0,2 --support -4,-3,-1,1,3,4 --unique graph --count 2 --json > found.json
adyn catalogue import local.json found.json
```

Use a space between each option and its argument. Affine mode sends levels 0 and K to every ordered pair of distinct support coordinates. Raise mode uses x+(t-x)P(x)/K for each support coordinate t. Both retain the largest union of forward orbits staying inside the support, including sampled iterated preimages. Enlarge the support to probe additional rational coordinates. Accepted invariant sets certify lower bounds. Graph uniqueness and --novel-against FILE invoke complete enumeration with --grid-limit N.

The candidate budget (--budget) and clock (--seconds) apply between candidates. Use one worker for reproducible early stopping, or --workers 2 through 4 to partition target coordinates. --memory-mb budgets stored results and screens support size, with arbitrary-precision arithmetic and complete enumeration requiring additional transient memory.

#### Eliminate one unknown portrait coordinate

```sh
adyn portrait-solve --coordinates 0,1,2,-1 --next 0,4,2,2,4 --critical 1,3
```

For degree d, give d+1 distinct rational coordinates and one further vertex with unknown coordinate z. Successors and optional critical vertices use zero-based indices. Affine conjugacy allows any two distinct labelled vertices to be placed at 0 and 1. Interpolation of the first d+1 arrows gives F_z=A+zB. The last arrow supplies a univariate equation. The command tests rational roots exactly, rejects coordinate collisions and degree drops, then checks every arrow and specified derivative. For an identity or a large divisor calculation, supply a bounded list of z values with --support. Use --unique graph or --novel-against FILE for complete-graph comparison. Default output certifies the specified invariant subset.

#### Enumerate and target small complete-graph candidates

The census and scan examples use a local catalogue. Create `reference.json` with `adyn catalogue import` as shown above, or substitute your own catalogue.

```sh
adyn census reference.json --degree 3 --max-finite 5 --json > census.json
```

The JSON includes a representative successor vector for each candidate and counts grouped by projective cardinality, finite cycle lengths and maximum tail. Pass a full projective key to --signature to select one row. portrait-solve also accepts --signature in place of --next for a census target with d+2 finite vertices. This matches an invariant subset; inspect the independently certified complete graph before claiming the target as a complete realisation.

Enumeration constructs bare directed cycles and grafts tree leaves, merging isomorphic intermediate graphs. Filters bound finite indegree and period counts, and for cubics allow at most two vertices of indegree two. A separate isolated fixed point represents infinity. Passing these necessary tests leaves realisability open. The census supports at most nine finite vertices.

#### Scan a group of missing portraits

```sh
adyn portrait-scan reference.json \
  --degree 3 --grid -2,-1,2,3 --budget 200 --seconds 30 --count 5
```

This deterministic single-worker scan takes each admissible missing (d+2)-vertex finite portrait, fixes the first two coordinates at 0 and 1, and assigns distinct remaining known coordinates from the grid. It solves for the last vertex. Supply --signature to target one portrait. The budget counts coordinate prefixes; --memory-mb controls result storage and --grid-limit caps complete enumeration. The clock is checked between prefixes. A solution with additional rational preperiodic points increments larger_graphs and is discarded. An accepted scan result includes a verified complete graph of the target cardinality. Prefixes with identically zero equations or coefficients beyond the divisor-search limit increment unresolved_prefixes. Use --support Q,... to run a bounded last-coordinate search instead. A negative bounded result leaves the portrait open.

Across commands that support it, `--min-points N` means at least N projective points, including infinity. For `fibre affine` and `fibre raise`, the threshold applies to the certified invariant subset, including any extra preimages. The default is the number of marked roots plus two projective points.

For fibre searches, --preimages Q,... probes extra coordinates after the invariant core is found. These points may form chains ending in that core. For example, `adyn fibre affine --roots 0,1 --support -1 --preimages 2 --min-points 5 --count 10` recovers x²−x−1 with the additional preimage 2→1. The probes do not increase the number of affine assignments.

#### Discover complete graphs from small invariant seeds

```sh
adyn portrait-scan reference.json --degree 3 --discover --height 4 \
  --seed 42 --budget 1200 --seconds 30 --count 15 --json > discovered-cubics.json
adyn catalogue import discoveries.json discovered-cubics.json
adyn catalogue list discoveries.json --degree 3 --min-points 7 --max-tail 3
```

Use **portrait-solve** for prescribed arrows and coordinates, **portrait-scan** for a missing complete graph of the target size, and **portrait-scan --discover** to extend a small invariant seed to its entire rational graph. Discovery tries seeds already present in its references. It checks the resulting complete graph against each same-degree reference and against previously accepted ordinary signatures. An enumeration exceeding the candidate grid limit retains the verified invariant subset and reason in the JSON report. Reference catalogues are independently validated with --catalogue-limit (default 1,000,000).

Discovery fixes two vertices at 0 and 1, enumerates distinct coordinate prefixes, and solves exactly for the last coordinate. The solver uses two exact interpolations per prefix. It shuffles coordinate and portrait orders from the seed (default 42), then tries every seed shape at one coordinate prefix before advancing. It streams prefixes using one labelling per shape. With --height H the grid contains reduced p/q with |p| and q at most H, q positive, excluding 0 and 1. Use --grid for an explicit list. An identically zero equation tests last coordinates from the same grid in discovery. A divisor search beyond the supported coefficient bound is counted as unresolved; --support selects an explicit bounded last-coordinate search.

Both seed and complete shapes obey finite indegree and period bounds. The cubic bound of two fibres of indegree exactly two applies only to complete graphs: a seed can omit a third preimage. Time and prefix limits are cooperative between seed/prefix attempts. --memory-mb budgets coordinate storage, retained results and the candidate enumeration grid; arbitrary-precision temporaries and reference validation also consume memory. A budgeted run is reproducible with fixed inputs and seed when the time limit does not intervene. Bounded searches can miss classes through coordinate bounds, labelling, root limits or incomplete enumeration.

The height-four command above examined 1,200 seed/prefix combinations across 41 cubic seeds. It found 278 exact solutions before deduplication, and one complete class outside the DynaBase reference. Its signature `complete/adyn-fg1/ordinary/[((())())(())][()]` occurs in the historical new-cubics catalogue.

**Catalogue browsing.** List filters combine. --min-points and --max-points bound projective cardinality including infinity. --max-cycle and --max-tail bound the longest cycle and deepest tail; --periodic-points and --largest-component request exact projective counts. Add --json for rows with exact coefficients in ascending order. Census, portrait-solve and portrait-scan also accept --json.

### Research workflows

#### Persistent exact evaluation

```sh
adyn points 'x^2*(x^2-49)/120' --json
echo '{"id":"A","coefficients":["0","0","-49/120","0","1/120"]}' > candidates.jsonl
adyn evaluate batch --input candidates.jsonl --output results.jsonl --include-graphs
adyn evaluate batch --catalogue reference.json --min-points 10 < candidates.jsonl
```

Use one JSON object per line. Supply coefficients (or polynomial) in ascending powers as rational strings. Integer literals fitting i64 or u64 also work. Quote larger integers. Each line produces an ordered, flushed response with line number and optional id and metadata. Degree below two and enumeration failures produce error records. --fail-fast exits after writing the first error. The default summary includes infinity in projective_count, components and cycle_lengths. --min-points flags results below the projective threshold and suppresses their certificate. --include-graphs embeds the full finite arrows in a replayable complete certificate. Output files must be new. Catalogue lookup loads once and compares ordinary graph signatures in the same degree.

```python
import json, subprocess
with subprocess.Popen(["adyn", "evaluate", "batch"], text=True,
                      stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
    for n in range(4):
        print(json.dumps({"id": n, "coefficients": [n, 0, 1]}),
              file=process.stdin, flush=True)
        print(json.loads(process.stdout.readline()))
    process.stdin.close()
```

#### Catalogue multiplicities

```sh
adyn catalogue migrate reference.json --dry-run
adyn catalogue migrate reference.json --output richer.json
adyn points 'x^2+1' --certificate first.json
adyn points 'x^2+2' --certificate second.json
adyn catalogue import richer.json first.json second.json --source trial
adyn catalogue stats richer.json --degree 2
adyn catalogue list richer.json --min-multiplicity 2
adyn catalogue export richer.json --representatives > all.json
```

Create a fresh version-two catalogue directly with catalogue import NEWFILE CERT... --multiple. Legacy imports retain one representative per graph. Migration copies the available representatives. Reimport historical certificates or search reports to recover others. The first verified representative stays preferred. Use catalogue show FILE SIGNATURE for the full entry including sources. Preserve the catalogue file itself for provenance. Certificate export defaults to one per graph. Stats report recorded multiplicities and maxima by degree as [projective count, graph classes, polynomial classes]. Use --points for exact projective cardinality.

Equal normalised coefficients identify a representative. Within each directed graph class the exact rational affine test tries the possible rational scales from the leading terms, aligns polynomial centres and checks the identity. Conjugacy over an algebraic closure may change rational points. Neither that relation nor general Möbius conjugacy is used for grouping. Source labels default to input basenames. Use --source to distinguish experiments. Imports recheck certificates before saving.

#### Even free cofactors

```sh
adyn fibre cofactor --roots 9,25,31,37,43,49 --image -11 --inputs 1,5 --outputs 9,7
adyn fibre cofactor --roots 9,25,31,37,43,49 --image -11 --inputs 1,5 \
  --targets 1,7,9,-11,-29 --irreducible --min-points 23 --count 10 > hits.json
adyn verify hits.json --signature ordinary
adyn catalogue import richer.json hits.json --source anchors
adyn catalogue import richer.json results.jsonl --source batch
```

For nonzero marked magnitudes a, put Q(x)=∏(x²−a²). Given image c, interpolate S at distinct squared inputs x² with values (y−c)/Q(x). The output F=c+Q(x)S(x²) requires full interpolation degree. One arrow specifies a constant cofactor and two specify a quadratic. Zero is allowed as an anchor. An anchor in the marked fibre supplies no independent constraint.

With --image, search fixes two anchors and enumerates ordered pairs of target images, including equal images. --irreducible excludes rational roots of the quadratic. Complete enumeration checks that both anchors and c are preperiodic. --min-points includes infinity. Results are graph-unique, with optional --novel-against FILE. --budget, --seconds and --grid-limit bound assignments, cooperative runtime and certification. Resume with --offset set to next_offset and the same ordered targets. Deduplication starts afresh each invocation. Grid failures are reported on stderr. This bounded search cannot exclude solutions with other arrows or unresolved grids.

For direct reconstruction, omit --image and supply one more arrow to solve for c. For example, use --inputs 1,5,7 --outputs 9,7,1 with the same six roots. Interpolating y/Q and 1/Q separately gives two leading coefficients whose ratio determines c. A zero denominator signals inconsistent or underdetermined data. For a quadratic search without --image, use three inputs. The search infers c for each ordered target triple and rejects anchor configurations that cannot determine c uniquely.

```sh
adyn fibre cofactor --roots 9,25,31,37,43,49 --inputs 1,5,7 --targets 9,7,1 --offset 5 --budget 1
adyn fibre cofactor --root-sets '2;3' --image 0 --inputs 0,1 --targets -2,-1,0,1,2 --count 100
```

Use --root-sets to scan an explicit semicolon-separated list of equal-sized root sets in order. Each set occupies one block of target tuples, with the last target varying fastest. Offsets are zero-based across all blocks. Keep root sets, inputs and targets in the same order when resuming. The scan is complete when next_offset equals total_assignments. All blocks share the result count, graph deduplication and search budgets.

The unresolved array records the global index, zero-based root_set, image and error for the first 100 enumeration failures. Set --unresolved-limit N to change the JSON detail cap. The unresolved_assignments count and stderr diagnostics cover every failure. Replay a record with --offset INDEX --budget 1 and a higher --grid-limit.

Run the external workflow regressions with `python3 tests/research.py target/release/adyn`.

## Licensing

The original software and documentation are available under your choice of MIT, Apache-2.0 or BSD Zero Clause (0BSD). The source archive declares its Cargo dependencies, which keep their own licences. [Project licences](LICENSE) 
