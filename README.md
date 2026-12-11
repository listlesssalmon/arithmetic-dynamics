# Arithmetic dynamics over the rationals

**arithmetic-dynamics** searches for polynomials over `Q` with many rational preperiodic points, long rational cycles, or long rational tails to fixed points. It accompanies Gareth Smith’s *Constructions of polynomials with many rational preperiodic points and long rational orbits*. The manuscript has three targets in each degree 2–15. Counts include the fixed point at infinity. The reported examples certify existence and attained lengths.

## Install and reproduce a target

Use Rust 1.100 or newer on Linux, Windows, or macOS. The locked dependencies use pure Rust arbitrary-precision arithmetic.

```sh
cargo install --path . --locked
arithmetic-dynamics search --degree 13 --points 27
arithmetic-dynamics search --degree 15 --period 18
arithmetic-dynamics search --degree 14 --tail 16
```

To install the answer-free build in a separate location, run the following from the checkout root.

```sh
cargo install --path . --locked --no-default-features --root answer-free
```

Run `answer-free/bin/arithmetic-dynamics` or `answer-free\bin\arithmetic-dynamics.exe` on Windows. `--version` displays the certificate feature. Both builds run the same searches. The default feature `manuscript-certificates` embeds a certificate fixture for `arithmetic-dynamics verify` without arguments. Both builds can verify a supplied polynomial or ordered orbit. The release acceptance suite builds with the certificate files physically absent.

## Exact verification and exploration

Coefficients go in ascending degree order. Use commas without empty entries. Tail length counts the arrows to the terminal fixed point.

```sh
arithmetic-dynamics verify --coeff "-29/4,0,1/4" --radius 8 --growth 17/16
arithmetic-dynamics verify --degree 2 --orbit "0,1,2" --kind cycle
arithmetic-dynamics search --degree 16 --tail 16 --strategy explore --seconds 15
arithmetic-dynamics search --degree 13 --points 27 --strategy reproduce --jobs 1
arithmetic-dynamics search --resume "PATH_TO_RUN" --seconds 60 --budget 1000000
```

`search --help` describes the coordinator. The main help lists direct engines `pte`, `multiple`, `partial`, `lift`, `cycle`, `odd-cycle`, and `tail`. See [Search controls and outcomes](docs/unified-search.md) for detailed options.

`auto` starts with applicable retained inputs, then explores bounded families. `reproduce` uses the retained-input recipes only. `explore` generates inputs in bounded families and may also try available PTE pairs for point-count goals. Each job records the actual inputs and its reproduction level. For point searches, an exact count covers the full rational preperiodic graph. An explicit forward-invariant set certifies a lower bound. Use `--invariant-fallback` to permit this certificate when a fibre proposal exceeds the exact grid cap. Orbit certificates verify the required exact degree and every arrow.

The goal parser accepts degrees 2–128. Individual engines have smaller domains. Ordinary assignment searches support at most 24 nodes, including the fixed endpoint for a tail. Odd assignment searches support up to 24 positive magnitudes. Elementary cycle and tail formulas cover period `d+1` and fixed-point tail length `d` in all accepted degrees. Larger goals can have no applicable engine. A bounded miss gives no general nonexistence result.

## Results and provenance

Each invocation saves a new directory under `search-runs/`. See `summary.json` for the outcome and `best.json` for the best verified result. Worker arguments, native work units, bounds and logs are stored per job. A resumed incumbent is marked `inherited_reverified` with a null current reproduction level.

| Level | Evidence |
| --- | --- |
| 1 | Exact verification of supplied historical coefficients or an ordered orbit |
| 2 | Reconstruction using retained arithmetic, such as a PTE pair, norm or split root core |
| 3 | Reconstruction of an orbit ordering from retained unordered nodes |
| 4 | A bounded generator or a general construction supplies its own inputs |

Accepted witnesses can differ from the manuscript representatives. The [input inventory](docs/materials.md) discloses which data the build retains, including the degree-dependent recipes. Reproduction from these inputs does not replay the original discovery search.

## Check the manuscript certificates

The independent verifier uses Python 3.10 or newer and its standard library.

```sh
python3 independent/manuscript.py
```

This checks the 42 original examples in [the certificate catalogue](certificates/manuscript.json). Pass `--tex PATH` to compare it with the manuscript source as well. For the final manuscript PDF, `python3 independent/check_pdf.py PATH` checks the displayed data with Poppler’s `pdftotext`. Both comparisons check the projective totals in the polynomial and finite-set tables and the annotated periods and tail lengths against the listed nodes. Run `python3 -m unittest discover -s tests` for the parser regression tests.

## Reproduce all targets

The acceptance suite builds a fresh answer-free copy, runs the public search command for each of the 42 targets in a separate empty directory, and independently verifies each witness and every original certificate.

```sh
python3 scripts/release_acceptance.py --output release-evidence/my-run
```

Add `--offline` after caching the locked Cargo dependencies. The output includes JSON, a readable table, per-run logs, an input inventory and source checksums. For regression checks, run `cargo test --locked` and `cargo test --locked --no-default-features`. [Recorded release results](release-evidence/v1.0.0/acceptance.md)

- [Algorithms and exactness](docs/algorithms.md)
- [Search controls, work budgets and checkpoint behaviour](docs/unified-search.md)
- [Retained mathematical inputs](docs/materials.md)
- [Archival release and citation checklist](docs/release.md)

## Licensing

The original software and documentation are available under your choice of MIT, Apache-2.0 or BSD Zero Clause (0BSD). The source archive declares its Cargo dependencies, which keep their own licences. This includes Malachite under LGPL-3.0-only. [Project licences](LICENSE) · [Source and binary distribution](docs/release.md#licensing-and-distribution)
