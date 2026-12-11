# Archival release v1.0.0

This release accompanies Gareth Smith’s *Constructions of polynomials with many rational preperiodic points and long rational orbits*. [Citation metadata](../CITATION.cff) · [Changelog](../CHANGELOG.md)

## Reproducibility manifest

| Component | Location |
| --- | --- |
| Rust source and lockfile | `src/`, `Cargo.toml`, `Cargo.lock`, `build.rs` |
| Retained mathematical inputs and source recipes | `data/` and the [input inventory](materials.md) |
| Original manuscript certificates and numerical targets | `certificates/manuscript.json`, `certificates/targets.json` |
| Optional built-in verification fixture | `certificates/legacy/`, feature `manuscript-certificates` |
| Independent exact checks, PDF comparison and small exhaustive controls | `independent/manuscript.py`, `independent/certificate_math.py`, `independent/check_pdf.py`, `independent/controls.py` |
| Release checks and native regression tests | `scripts/release_acceptance.py`, `tests/`, `.github/workflows/` |
| Observed release evidence | [Acceptance report](../release-evidence/v1.0.0/acceptance.md), [machine-readable evidence](../release-evidence/v1.0.0/acceptance.json) and [build and test results](../release-evidence/v1.0.0/regression.md) |

Run `python3 scripts/release_acceptance.py --output release-evidence/retest` in the checkout, optionally with `--tex PATH` or `--offline`. The acceptance script constructs a clean allowlisted source tree with all four retained tables and no answer data, builds offline if requested, starts every target from an empty directory, and validates fresh results with Python rational arithmetic. The certificate catalogue contains coefficients checked against the final appendices. Use `python3 independent/manuscript.py --tex PATH` to check it against the source, or omit `--tex` to check the bundled catalogue’s mathematics by itself. The manuscript SHA-256 identifies the final TeX file tested; a text-only revision can keep the same certificate data.

`acceptance.json` records the binary SHA-256, source checksums, exact witness certificates, per-worker parameters and counters, and the results of independent graph and orbit checks. Its relative run paths locate per-target logs when you rerun the suite. The workflows are configured to test both feature builds and run the release suite on Linux, Windows and macOS. See the build and test results for platforms exercised in preparing this distribution.

## Prepare an archive

```sh
python3 scripts/source_archive.py ../arithmetic-dynamics-v1.0.0.zip --evidence release-evidence/v1.0.0
```

The archive contains the source, lockfile, docs, tests, catalogue, input tables and final acceptance summaries. Use a fresh destination path. The script writes an internal SHA-256 manifest and prints the archive hash.

## Licensing and distribution

The original software and documentation are available under MIT, Apache-2.0 or 0BSD at the recipient’s option. The retained mathematical inputs have their own provenance. Third-party dependencies and any separately licensed material retain their terms. [Project licences](../LICENSE) · [Input inventory](materials.md)

The source archive identifies dependencies through Cargo and its lockfile. Readers build the executable locally with Cargo. Malachite 0.15.0, including both `malachite-base` and `malachite-nz`, is licensed LGPL-3.0-only and is statically linked into the tested Linux executable.

Shipping that executable would invoke LGPLv3 §4. For the static-linking option in §4(d)(0), supply the required notices and both GPLv3 and LGPLv3 texts. Provide the corresponding Malachite source and the application code, data and build files needed to rebuild the executable with a modified Malachite, using a source-delivery method permitted by GPLv3 §6. The distribution terms must allow library modifications and reverse engineering to debug them. Include installation information where §4(e) requires it. [LGPLv3 §4](https://spdx.org/licenses/LGPL-3.0-only.html) · [GPLv3 §6](https://www.gnu.org/licenses/gpl-3.0.html#section6)

## Publication steps for the maintainer

1. Initialise the publication directory as a fresh Git repository. Confirm the repository URL and add it to Cargo and `CITATION.cff` before tagging.
2. Run the release workflow on the intended revision and retain its evidence. Publish tag `v1.0.0` and the corresponding release.
3. Deposit the tagged sources and acceptance evidence with Zenodo, or enable its GitHub integration before releasing the tag. Record the version-specific DOI in the citation metadata and manuscript reference. [GitHub’s Zenodo instructions](https://docs.github.com/en/repositories/archiving-a-github-repository/referencing-and-citing-content)
4. Cite the versioned archive in the manuscript, for example *Gareth Smith, arithmetic-dynamics, v1.0.0, software and verification data, Zenodo, DOI [version-specific DOI].*

Suggested software availability text:

> The source and independent exact verification tools for this paper are archived as arithmetic-dynamics v1.0.0 [version-specific DOI]. The archive includes the 42 manuscript certificates and a release test that reconstructs their numerical targets from retained arithmetic inputs or unordered nodes using the answer-free build. The test records which inputs were supplied and verifies the resulting witnesses exactly.
