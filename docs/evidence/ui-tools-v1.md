# The Station and Track tools' panel and previews (#312)

The Station and Track tools have a panel over the world and draw what
they would build before a click commits it. This is UI task 3 of
[#306](https://github.com/diegoami/rt3engine/issues/306)
([`docs/ui/implementation-plan.md`](../ui/implementation-plan.md)), on the
layout of [#310](ui-layout-v1.md) and the briefing and overview of
[#311](ui-briefing-v1.md); it does not change a milestone claim and does
not close [#286](https://github.com/diegoami/rt3engine/issues/286).

## What the window shows

- **The tool's panel.** Over the world's bottom-left corner, clear of the
  briefing's sheet, for the Station and Track tools. It takes the pointer
  for itself. The Select tool has none.
  - *Station*: the heading in degrees; the towns the site under the
    pointer would serve; the refusal the session would give there and
    what to do about it; Left and Right, which turn the heading by 45
    degrees (`T` and `G`).
  - *Track*: the points laid; what a click would snap to (free ground, a
    station point, a track end, or a point on track that would make a
    junction); the draft's steepest grade as a percentage and its band;
    the refusal a draft ending at the pointer would get now and what to
    do about it; Commit (`Enter`), Cancel (`Esc`), Undo (`Ctrl+Z`) and
    Route (`L`), the route between the objective towns' stations.
- **The Station preview, over the world.** The catchment ring (four
  terrain cells), the footprint, the two connection points and a ring
  round each town the site would serve, in green where the session would
  accept the site and red where it would refuse it.
- **The Track preview, over the world.** A mark on each point the session
  offers a track to join — the connection points of stations with no
  track and the ends of the saved chain — and a white mark where a click
  would take.
- **No cost.** A cost line is drawn only when the engine computes a cost.
  It computes none for stations or track, so none is shown.

## The rules

- **The preview and the commit use the same picked site.** The site the
  preview shows for a pixel is the site a click on that pixel builds on;
  the built station is the previewed footprint, heading and towns.
- **A refused or canceled placement orders nothing.** A station the
  session refuses, a draft that is canceled and a commit the session
  refuses leave the order log and the session digest unchanged; the
  refusal names itself in the message bar and the panel says what to do.
- **A preview is not a state.** Nothing is ordered until a click commits
  it, and the previews are drawn only while the pointer is over the
  world.

## The layout

At 800 × 600, as merged (#313 changed the panel's width and height; see
[ui-train-v1.md](ui-train-v1.md)):

| part | x | y | w | h |
|---|---|---|---|---|
| Station panel | 8 | 440 | 248 | 130 |
| Track panel | 8 | 396 | 248 | 174 |
| Left, Right (Station) | 16, 82 | 540 | 62, 74 | 22 |
| Commit, Cancel (Track) | 16, 106 | 540 | 86, 86 | 22 |
| Undo, Route (Track) | 16, 82 | 514 | 62, 86 | 22 |

The panel is cut to the viewport's width where that is narrower. The
previews are drawn in the world's own frame, under the window's chrome.
Since #313 the panel is 320 wide, its text is wrapped to that width
instead of being cut at the edge, and its height follows its text; the
buttons keep their places.

## Checks

No display, no private fixture, cannot skip
(`cargo test -p rt3play --lib --test window_tools`):

| test | what it pins |
|---|---|
| `clicks_through_the_ui_place_two_stations_and_lay_a_route` | Start, the towns' buttons, the Station tool and a site beside each town, then the Track tool and its Route button: two stations that serve the two objective towns and one route from the first to the second |
| `a_refused_or_canceled_placement_leaves_the_log_and_digest_unchanged` | a station in water and one on a building: the panel names the refusal and the next step before the click, the click is refused in the message bar, nothing is ordered; a canceled draft and a refused commit order nothing and leave the digest as the boot session's |
| `the_preview_and_the_commit_use_the_same_picked_site` | the built site, heading, footprint and towns are the previewed ones; the heading buttons turn the next preview |
| `the_track_panel_shows_the_join_points_the_grade_and_the_manual_actions` | the four join points, drawn; the snap to a station point and the panel's word for it; the points laid; the grade and its band; Cancel drops the draft; a path finished by Commit is ordered; Undo removes it and then refuses |
| `no_cost_is_shown_while_the_engine_computes_none` | the panel has no cost, and building leaves the company's cash as it was |
| `the_previews_are_drawn_over_the_world_and_follow_the_pointer` | the accepted and refused colours, the preview following the pointer, no preview with the pointer out of the window, and the preview in the 2D view |

In the library: `overlay` (a line ends where it is told and stops at the
frame; an outline closes; a mark has an edge),
`the_tool_panel_shows_the_selected_tool_and_takes_its_own_clicks` and
`the_tool_panel_is_drawn_with_the_tools_lines` (the panel's place, its
buttons per tool, its lines, its refusal, and a cost line only when there
is a cost).

**Made to fail first.** Each mutation was applied, the tests run, and the
sources restored (45 library and 6 integration tests pass again
afterwards):

| mutation | tests that went red |
|---|---|
| the Station preview reports no refusal | `a_refused_or_canceled_placement_leaves_the_log_and_digest_unchanged`, `the_previews_are_drawn_over_the_world_and_follow_the_pointer` |
| the Station preview serves nothing | `the_preview_and_the_commit_use_the_same_picked_site` |
| the Track preview does not snap | `the_track_panel_shows_the_join_points_the_grade_and_the_manual_actions` |
| the Track preview shows no grade | `the_track_panel_shows_the_join_points_the_grade_and_the_manual_actions` |
| the Commit control does nothing | `a_refused_or_canceled_placement_leaves_the_log_and_digest_unchanged`, `the_track_panel_shows_the_join_points_the_grade_and_the_manual_actions` |
| the Cancel control does nothing | the same two |
| the Undo control does nothing | `the_track_panel_shows_the_join_points_the_grade_and_the_manual_actions` |
| the Route control does nothing | `clicks_through_the_ui_place_two_stations_and_lay_a_route` |
| the heading buttons do nothing | `the_preview_and_the_commit_use_the_same_picked_site` |
| the Station preview is not the picked site | `the_preview_and_the_commit_use_the_same_picked_site` |
| the join points are not drawn | `the_track_panel_shows_the_join_points_the_grade_and_the_manual_actions` |
| the tool's panel is not drawn | `the_tool_panel_is_drawn_with_the_tools_lines` (library) |

## What was not run

The real mouse pointer on the real window is not exercised for this task:
the tests drive the same poll, routing and host the window drives. The
native-window run through the visible controls is UI task 6
([#315](https://github.com/diegoami/rt3engine/issues/315)).

— Implementer (minimax/MiniMax-M4)

## Completion (2026-12-20)

Merged as [#318](https://github.com/diegoami/rt3engine/pull/318) at
`c94b27a`, merge commit `95acb7f`.

| done-when (#312) | closed by |
|---|---|
| clicks through the normal UI place two stations that serve different objective towns and lay a route | `clicks_through_the_ui_place_two_stations_and_lay_a_route` |
| a refused or canceled placement leaves the log and digest unchanged | `a_refused_or_canceled_placement_leaves_the_log_and_digest_unchanged` |
| a cost is shown only when the engine actually computes it | `no_cost_is_shown_while_the_engine_computes_none`; `the_tool_panel_is_drawn_with_the_tools_lines` |
| the same picked site is used for the preview and for the commit | `the_preview_and_the_commit_use_the_same_picked_site` |

Gates on the head commit: `cargo fmt --all -- --check` and
`cargo clippy --workspace --all-targets -- -D warnings` exit 0,
`cargo test --workspace` exit 0 (78 test binaries, 668 tests),
`evidence-check` self-skipped without `RT3_HOME`, `evidence-skip-test`
passed; GitHub `check` and GitGuardian passed on `c94b27a`.
