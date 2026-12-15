# Milestone 9: claims against the repository, before the gate

Initial audit dated 2026-12-06 at `main` 7c1fb9c, with status updated
2026-12-15. The milestone reviewer runs the named checks on the candidate
(`reviews/milestone-prompt.md`). The [milestone plan](milestones.md) defines
the gate.

| claim | named check | what is in the repository | state |
|---|---|---|---|
| **C1** orientation provenance | an evidence doc naming the independent source and a reproduction command, and a private-fixture test asserting the corroborated relation | protocol and check written ([c1-heading-protocol.md](evidence/c1-heading-protocol.md), `rt3ctl map heading-fit`, `crates/rt3ctl/tests/c1_heading.rs`); the Windows editor session measured the rotation step and left visual corroboration open | deferred in the [milestone plan](milestones.md); [#135](https://github.com/diegoami/rt3engine/issues/135) tracks the gap |
| **C2** client core | unit tests over a synthetic scenario (inputs to exact order list, refusals with named reasons); `cargo tree -p client-core` with no graphics or window crate | `crates/client-core/tests/{track_tool,train_tool,session_orders,session_scene}.rs` and the unit tests in `src/`; `cargo tree -p client-core` lists only `engine` and `rt3-kit` | met on main |
| **C3** joined, resumable session | resume from a mid-run checkpoint matches the uninterrupted digest; a test changing each of economy, company, AI schedule and train movement shows the digest differs; fault injection on writes; corrupt or mismatched checkpoints refused by name | `a_resumed_session_matches_the_uninterrupted_run`, `a_failed_checkpoint_write_is_recovered_without_reapplying`, `a_failed_log_write_commits_nothing`, `an_order_waits_for_a_durable_checkpoint`, `tampered_records_are_refused_by_name`, `malformed_pairs_are_refused_before_booting`, `recovery_refuses_a_log_from_another_checkpoint`, `a_log_in_another_or_a_missing_directory_is_a_log_mismatch` (`rt3ctl/tests/sim_session.rs`, install-backed); `session_digest_covers_each_part_after_a_checkpoint`, `session_digest_covers_the_ai_schedule` (`engine/src/session.rs`); session version 3 ([session-digest-v1.md](evidence/session-digest-v1.md), [session-checkpoint-v1.md](evidence/session-checkpoint-v1.md)) | met on main; install-backed tests self-skip without `RT3_HOME` and must be run with it |
| **C4** 2D view | frame-hash test over the committed scenario against the golden hash, moving each element in turn; no private fixtures, cannot skip; the same offscreen command on Windows prints the same hash, and a live-window screenshot, recorded in `m9-windows-run.md` | `the_committed_scenario_has_the_golden_hash`, `each_element_and_tag_changes_the_hash` (`raster2d/tests/c4_synthetic.rs`), `render_prints_the_golden_hash_of_the_committed_scenario` (`rt3ctl/tests/render_c4.rs`), the committed scenario with oriented footprints, track and train; the window `rt3play` draws a real session | Linux half met on main; **met on both platforms:** the Windows hash matches and the live-window screenshot is recorded (run 1, 2026-12-07, commit `9cd48ba`, Windows 11 26H2); see [evidence/m9-windows-run.md](evidence/m9-windows-run.md) |
| **C5** interactive build and dispatch | client-core tests for the order list and the crossing refusal; replay of the logged session reproduces the digest | `track_tool.rs` (`CrossesFootprint` with both provenances), `session_orders.rs`; `polls_over_a_session_yield_the_exact_orders_and_a_replayable_digest`, `a_refused_path_changes_nothing_and_says_why` (`rt3play/tests/session_host.rs`); on a real save, `the_booted_session_keeps_track_out_of_the_saves_buildings` and `a_played_session_is_kept_and_resumes` (`rt3play/tests/session_pair.rs`, install-backed); the footprints' orientation and extent carry `declared` ([track-orders-v1.md](evidence/track-orders-v1.md), *The site of a save session*) | met on main, with the crossing refusal over declared footprints, as the claim allows until C1 closes |
| **C6** owner play acceptance | the owner's recorded session | the owner laid track and dispatched a train end to end in [session 1](evidence/m9-windows-run.md#session-1), then laid track and confirmed the track and trains were restored on reopening the native client in [session 2](evidence/m9-windows-run.md#session-2) | recorded |

## Gate status

- C1: deferred; the remaining visual corroboration is [#135](https://github.com/diegoami/rt3engine/issues/135).
- C4, Windows half: done. Run 1 (2026-12-07) matches and has its screenshot.
- C6: the play record includes the owner's 2026-12-15 native reopen and the private Drive backup.

## Known gaps to list in the review prompt (`{{KNOWN}}`)

- G1 ([#135](https://github.com/diegoami/rt3engine/issues/135)): building
  orientation uses the declared convention for M9.

- Gaps G3–G11 ([m9-gaps.md](m9-gaps.md); #137–#145) and #62, #8: building
  extent (a declared table is used), track geometry, original track rules,
  and so on; none gates a claim; the client draws them as `declared`.
- The footprint extents are a declared table (houses 46×46, others 92×92 half
  units; stations and service buildings are left out), a design choice
  recorded in [track-orders-v1.md](evidence/track-orders-v1.md).
- Observer issues #107–#111: not the M9 surface.

## The gate commands, on the candidate

```sh
make fmt && make clippy && make test      # with the install and saves: source .cache/env.sh
cargo check -p rt3ctl -p rt3play --target x86_64-pc-windows-gnu --all-targets
rt3ctl render                               # the golden hash
```

`make test` last ran on main with the installation and all four saves: 453
passed, 0 failed, evidence checks and the skip regression passed. The Windows
check compiles (the Windows target needs the `x86_64-pc-windows-gnu` toolchain).
