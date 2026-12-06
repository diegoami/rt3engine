# M9 C4 on the owner's native Windows host

Claim C4 ([milestones.md](../milestones.md), milestone 9) requires that, on
the owner's native Windows host, the same offscreen command prints a hash
equal to the Linux golden hash, and that a screenshot of the live window is
recorded. **The owner makes this run.** Until the slots below are filled by
the owner, the Windows half of C4 is **not claimed**.

Why the hashes must agree: `raster2d` draws with integer arithmetic only and
the builder uses only IEEE basic operations (*Why the frame is the same on
every platform* in [raster2d-v1.md](raster2d-v1.md)). The test that pins the
Linux side is `the_committed_scenario_has_the_golden_hash`
(`crates/raster2d/tests/c4_synthetic.rs`), and
`render_prints_the_golden_hash_of_the_committed_scenario`
(`crates/rt3ctl/tests/render_c4.rs`) pins the command's output to it.

The committed scenario needs no private file: it is compiled into
`rt3ctl`. Nothing from the installation is read, so `RT3_HOME` is not needed
for this run.

## The steps

Run in a Windows terminal (PowerShell or `cmd`) at the repository root, on
the `main` commit the milestone candidate names (record it below).

1. Note the commit:

   ```
   git rev-parse HEAD
   ```

2. Build (a stable Rust toolchain for the MSVC or GNU Windows target; no
   other tool is needed, the crates have no external dependency apart from
   `serde_json`):

   ```
   cargo build --release -p rt3ctl
   ```

3. Render the committed synthetic scenario offscreen and write its PNG:

   ```
   target\release\rt3ctl.exe render --png c4-windows.png
   ```

   The output has three lines. The one that matters is the last:

   ```
   scenario committed C4 synthetic scenario
   frame 256x192
   frame-hash be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63
   ```

4. **Expected hash (the Linux golden):**
   `be881dbfdd6b0238026b77d7e9a514057d8a87cfa81da5ecef74ea9c9561bb63`.
   The run passes only if the printed `frame-hash` equals it exactly. The
   PNG is a viewing aid and is not hashed: its bytes need not be compared.

5. Optionally run the test the Linux gate runs, which asserts the same hash
   from the library and from the command:

   ```
   cargo test --release -p raster2d -p rt3ctl --test c4_synthetic --test render_c4
   ```

6. Live window: *the command to start it and the steps to take the
   screenshot are added by the change that lands the window host (C4 slice
   4); this document is updated then.*

## Slots the owner fills

Nothing below is filled in by the implementer.

### Run 1

- Date and host (Windows version, architecture):
  <!-- OWNER: fill in -->
- Commit (`git rev-parse HEAD`):
  <!-- OWNER: fill in -->
- Toolchain (`rustc -V`):
  <!-- OWNER: fill in -->
- Build output (the tail of `cargo build --release -p rt3ctl`):

  ```
  <!-- OWNER: paste -->
  ```

- Offscreen command output:

  ```
  <!-- OWNER: paste the three lines -->
  ```

- Printed hash equals the Linux golden (yes / no):
  <!-- OWNER: fill in -->
- Live-window screenshot (file name committed beside this document, or a
  link), the command that started the window, and what the screenshot shows:
  <!-- OWNER: fill in after slice 4 -->

### Verdict on the Windows half of C4

<!-- OWNER: matches / differs; if it differs, the first differing pixel is a
defect to open as an issue, not a hash to re-pin. -->
