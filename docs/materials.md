# Retained mathematical inputs

The supported answer-free build has four application data inputs. [Machine-readable inventory](../data/inventory.json)

| File | Contents |
| --- | --- |
| `data/pte.tsv` | Ten ideal Prouhet–Tarry–Escott pairs in Appendix A, in sizes 2–10 and 12. These are the distinct zero-level and second-level sets. Their stored order can affect which output normalisation is tried first. |
| `data/extra-pte.tsv` | Four supplementary pairs from earlier split-fibre work, the pair used by the manuscript's worked quintic, and the alternate size-10 pair from Coppersmith et al., equation (4). [PTE article](https://arxiv.org/html/2304.11254#S1) |
| `data/cycles-sets.tsv` | Ascending, unordered vertices from Appendix B. Signed searches receive the positive representatives. |
| `data/tails-sets.tsv` | Ascending, unordered vertices from Appendix C. The start, the terminal fixed point and all arrows must be recovered. |

Source recipes in `src/coordinator/plan.rs` also retain the following choices.

- The degree-2 radii are 1, 3, 5, 7. The degree-3 fibres are `0,7,8` and `2,3,10`. These recipes supply the full rational fibres. Their images and graph are computed.
- The quartic and sextic jobs supply norms 2210 and 5187, with positive parameter bounds 50 and 83 and three desired fibres. The engine enumerates the norm representations and compatible images. [Hajdu–Tijdeman](https://doi.org/10.1112/jlms.12746)
- Degree 7, 14 and 15 partial searches supply split root cores from the examples, with sample bounds 33, 20 and 19. The engine searches for the affine output parameters and checks the full graph.
- Degree 11 and 13 lifts supply the size-10 and size-12 pairs, both orientations and bounds 450 and 50 on the extra input. The lift parameter and extra arrow are computed.
- The orbit jobs have deterministic order, and local reassignment uses seed 33153. Larger ordinary cycles can use width 12. Full-width orbit searches do not use the seed. The planned quotas in `src/coordinator/plan.rs` include larger retained budgets for degree-12 and degree-13 tails.

These inputs supply significant arithmetic information. The application still computes and checks the surviving polynomial or orbit. The historical search and its full input-selection history are separate from the release workflow.

## Certificate catalogue

`certificates/manuscript.json` transcribes the manuscript’s 14 full graphs and 28 displayed orbit maps and arrows. `certificates/targets.json` specifies the 42 numerical goals for the independent acceptance suite. The files in `certificates/legacy/` supply the ordinary build’s `verify` command without arguments. Search uses the inputs listed above. Both certificate catalogues are absent from the isolated answer-free build. The DynaBase comparison uses the polynomial columns of Table 4. [DynaBase v1](https://arxiv.org/html/2611.26727v1#S5.SS2)
