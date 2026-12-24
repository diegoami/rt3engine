# Decision 0005 — milestone 9 renders 2D first

Date: 2026-12-02. Owner: diegoami. Status: decided — recorded by the owner's ordered merge of
pull request #131 (`PRINCIPLES.md`, *Owner decisions*). The owner's words in the working session were: "let us
build 2d first", after stating that the end target is 3D, that most play is
zoomed in, that the owner plays on a native Windows build, and that a 2D view
is worth building under any route as an alternative view in the final game.

The route package is [`docs/m9-render-route.md`](../m9-render-route.md).

Decided:

1. **Milestone 9 builds the 2D view first** (the package's Route B stage 1),
   inside the layered design: a presentation-free `client-core`, and a
   renderer whose 2D map layer comes first. The 2D view stays a product view
   (overview/alternative mode, browser and mobile reach), not throwaway work.
2. **3D is the end target and is not dropped.** A later 3D scene layer, with
   an isometric (RT2-style) camera preset as its first mode, is scheduled
   after the slice and re-evaluated at milestone 10 scoping. `.3dp` and DDS
   decoders are not on the milestone 9 critical path.
3. **The client targets a native Windows build.** WSLg is a development
   convenience only. Headless gates stay on Linux with a CPU path.
4. **Orientation decoding is the first headless dependency**: corroborate
   the building heading semantics and decode track/station orientation (#62),
   so that footprints, stations parallel to track and no-overlap rules are not
   invented. Until then the slice labels orientation as declared.
5. **Dependencies** follow decision 0001 (item 5): each new crate (window,
   graphics) is justified in its change, with the transitive tree reported;
   `engine` and `rt3-kit` stay dependency-free.
   (Since 2026-12-24 `rt3-kit` has one, `sha2`: [decision 0009](0009-sha2-in-rt3-kit.md).)
6. Browser play remains a non-gating stretch (decision 0001, item 3).

After this is recorded, a change to `docs/milestones.md` adds the numbered
milestone 9 claims (C1…Cn) and checks before any slice code.
