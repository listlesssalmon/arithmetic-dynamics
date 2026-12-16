# Arithmetic dynamics over the rationals

**arithmetic-dynamics** does many things around the study of rational preperiodic points on polynomials. It's going through substantial rework at present and so is not especially useful in its current state. 

## Mathematical Material
Originally this was supporting material for a (now abandoned) formalish write-up project. Nonetheless the first pass at this is in the repo linked below. I intend to add my own much less formal notes to the repo at some stage.
[Read the manuscript (PDF)](mathematics/manuscript.pdf)

Update- I made small progress in the degree 7 case see the notes [here](mathematics/degree_seven.md)

## Install and reproduce a target

Use Rust 1.100 or newer on Linux, Windows, or macOS. The locked dependencies use pure Rust arbitrary-precision arithmetic.

```sh
cargo install --path . --locked
```

To install the answer-free build in a separate location, run the following from the checkout root.

```sh
cargo install --path . --locked --no-default-features --root answer-free
```

Run `answer-free/bin/arithmetic-dynamics` or `answer-free\bin\arithmetic-dynamics.exe` on Windows. `--version` displays the certificate feature. Both builds run the same searches. The default feature `manuscript-certificates` embeds a certificate fixture for `arithmetic-dynamics verify` without arguments. Both builds can verify a supplied polynomial or ordered orbit. The release acceptance suite builds with the certificate files physically absent.

e terminal fixed point.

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


## Licensing

The original software and documentation are available under your choice of MIT, Apache-2.0 or BSD Zero Clause (0BSD). The source archive declares its Cargo dependencies, which keep their own licences. This includes Malachite under LGPL-3.0-only. [Project licences](LICENSE) · [Source and binary distribution](docs/release.md#licensing-and-distribution)
