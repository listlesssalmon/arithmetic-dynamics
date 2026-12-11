# Release build and test results

## Final manuscript and parser checks

The following checks ran on x86-64 Linux with Rust 1.100.0, Python 3.12.3 and Poppler 24.02.0. Paths in the commands use the manuscript filenames as supplied from a separate directory.

| Artifact compared | SHA-256 |
| --- | --- |
| `paper_final_review.tex` | `06d6d3f2c52d49024e1738721459ab68488bf19baeec5502fb24f4f028a299c2` |
| `paper_final_review.pdf` | `076df4f6a2b6a0b633885f2032a32f682fedef39e1209e52b80f5e86958469af` |
| `certificates/manuscript.json` | `8e29c633076d2f9d7ca60809bd41fd1836e98db19ff45789d599b2641d9a639d` |
| `certificates/targets.json` | `e8d1d16c714b71efe86515b8d09220ef2dbd18b209728e5e6a07d588f21bb17a` |

| Executed check | Result |
| --- | --- |
| `python3 independent/check_pdf.py paper_final_review.pdf` | All 42 displayed certificates agreed with the catalogue. Both point-count columns and the 28 explicit orbit-length annotations passed. |
| `python3 independent/manuscript.py --tex paper_final_review.tex` | All 42 extracted certificates agreed with the catalogue. Exact verification passed for the complete rational point sets, degrees, orbit arrows and lengths. |
| `python3 -m unittest discover -s tests` | Seven parser regression tests passed, including rejection of incorrect annotations, consistent miscounts, and a malformed numeric cell. |
| Four negative controls on copies of the final TeX, each compiled to PDF | Both parsers rejected each single-field alteration: degree-10 polynomial count, degree-11 finite-set count, degree-11 period, and degree-14 tail length. |
| Recompiled editorial variant | Both comparison commands passed with changed prose, renamed appendices, renumbered tables, a forced page break and rewrapped text. The unit fixtures also move tables relative to orbits. |
| `python3 scripts/release_acceptance.py --offline --tex paper_final_review.tex --output NEW_DIRECTORY` | All 42 targets reconstructed from a fresh answer-free build and independently verified. All 42 original certificates passed. The recorded TeX digest matches the source above. |
| Small orbit controls and worker cleanup | All 21 controls passed. The Linux worker exited after parent termination. |

The isolated build took 157.2 s. Per-target elapsed times ranged from 0.023 to 15.259 s. [Per-target results](acceptance.md) · [Exact witnesses and counters](acceptance.json)

## Earlier release checks

These build, installation and Rust regression results were recorded before the manuscript-parser correction. The correction changes the Python comparison tools, tests and release materials. The Rust search sources are identical.

| Check | Result |
| --- | --- |
| `cargo build --release --locked --offline` in both feature configurations | Both built successfully. |
| `cargo install --path . --locked --offline` in both feature configurations | Both installed into separate roots. The installed ordinary binary reconstructed degree 15 period 18. The installed answer-free binary reconstructed degree 13 with 27 points. Python independently verified both witnesses. |
| `cargo test --release --locked --offline` | 26 passed. |
| `cargo test --release --locked --offline --no-default-features` | 25 passed. |
| `cargo fmt --check` | Passed. |
| Ordinary `verify` fixture | 14 maps, 94,554 grid points, and 28 ordered orbit certificates verified. |
| Answer-free `verify --degree 2 --orbit 0,1,2 --kind cycle` | Verified the supplied cycle and recovered its exact coefficients. |

The CI configuration includes Linux, Windows and macOS. The observed checks reported here ran on Linux.
