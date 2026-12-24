# Decision 0009 — the `sha2` crate in `rt3-kit`

Date: 2026-12-24. Owner: diegoami. Status: decided — the owner's words, "yes use the sha2 crate",
were given to the orchestrating session of the parallel tracks and passed on by it to the
implementer of [#391](https://github.com/diegoami/rt3engine/issues/391), who records them here and signs nothing as the owner.

## What it allows

`rt3-kit` depends on one crate, `sha2`, for `rt3_kit::save::sha256`. It is an exception to the sentence of
[decision 0005](0005-m9-render-route.md) (item 5) that `engine` and `rt3-kit` stay dependency-free, and to nothing else:
`engine` gets no dependency of its own, and another crate in either is another decision.

## Why

Every order of a kept game is checked against the digest of the state it left, and the freight of a large map is
megabytes. Hashing was some two thirds of the processor time that opening a long game took. Processors have
instructions for SHA-256. Using them takes `unsafe` code, which the workspace forbids in its own crates; `sha2` has it, and
is widely used. On 8 MB buffers it hashed some 1,300 MB/s where the implementation in this
repository did 345. What that does to a game is in [open-time-v1.md](../evidence/open-time-v1.md).

## How

- Version 0.11 without its default features. It finds out as it runs whether the processor has the instructions, and has
  plain code for one that has not, so a build runs on both.
- The function's name, arguments and results are as before. No digest, log or checkpoint changes. The former
  implementation stays in the tests, which compare the two.
- `unsafe_code = "forbid"` holds for the workspace's crates as before. It does not reach into a dependency.

## What it brings

`cargo tree -p rt3-kit --edges normal`; every one is under *MIT OR Apache-2.0*:

| Crate | Version | New in `Cargo.lock` |
| --- | --- | --- |
| `sha2` | 0.11.3 | yes |
| `digest` | 0.11.3 | yes |
| `block-buffer` | 0.12.3 | yes |
| `crypto-common` | 0.2.2 | yes |
| `hybrid-array` | 0.4.16 | yes |
| `typenum` | 1.20.1 | yes |
| `cpufeatures` | 0.3.2 | yes |
| `cfg-if` | 1.0.5 | no |

On ARM and LoongArch processors `cpufeatures` also takes `libc`, which was there.
