# How an installation is recognised, version 1 (#452)

`rt3_kit::profile` turns one run's request into one checked, immutable
installation, by the contract in
[compatibility-profiles.md](../compatibility-profiles.md). **Claim level: file
identity.** Recognising a root says nothing of whether its profile plays.

```sh
cargo test -p rt3-kit --test profile           # made-up roots; the real ones where set
cargo run --release -p rt3-kit --example resolve_profile -- [--profile <id>] [--path <folder>] [--json]
cargo run --release -p rt3-kit --example resolve_profile -- --inspect <folder>
```

`--inspect` judges nothing, for finding out why a root is refused. For the
files behind a part that differs, `tools/install-audit.py` compares two roots.

With `--json` it prints one object instead of prose — the profile, the rules
revision, the fingerprint, `recorded` or `altered` with the altered parts,
where the root came from, and what `RT3.exe` is — and a refusal is an object
too, `{"refused": "…"}`. The research launcher reads it
([research-runs-v1.md](research-runs-v1.md)); no path is in either.

## What is recorded

Of the owner's three roots, 2026-12-24, in `profile/recorded.rs`. Files and the
part's digest (the first 16 digits here):

| Part | `vanilla-105` | `community-106` | `community-106-full` |
| --- | --- | --- | --- |
| `cargo` | 41 `80ec682fbd376649` | the same | 51 `062efe2b55101bfb` |
| `buildings` | 257 `6acbe864860c2add` | the same | 277 `31fe6f33af869ddb` |
| `vehicles` | 259 `1c64ae7b431ae149` | the same | 311 `df3f3cefd97ec74a` |
| `extra` | 0 `56e651ed859b3e50` | 4 `4eb6be1030b8b26a` | 27 `de3a1392e7ad9e46` |
| `RT3.exe` | `accb099b0d8ebac8` | `1993c46deaac37f5` | the same as `community-106` |
| **Fingerprint** | `77cbf4f10b802780` | `0ffdf2eaa3fdb859` | `32fbf6a57aabfdd3` |

All twelve part digests and the three fingerprints were worked out a second
time by a separate Python program written from the contract, and agree. The
minimal and the full root have one executable and are told apart by all four
parts; the minimal root and vanilla by `extra` and the executable.

## What was checked

- **On made-up installations, in CI:** only vanilla present; all three present;
  each root under each profile; precedence and no step down to a later root;
  a moved copy with saves, logs, settings, another language, another map and
  other time stamps beside it; a changed recipe, a changed locomotive, and a
  file added, removed, renamed; partial, mixed, unrecorded, incomplete,
  unreadable and ambiguous roots; a missing and an unknown executable;
  launches in turn with failures between them, after which vanilla resolves as
  before and no file has changed.
- **On the owner's roots:** each is its own profile, unaltered, and is refused
  under the other two by the name of what it is. Skipped, saying so, where the
  variables are unset.
- **By breaking the code:** 18 changes to the resolver, each against the tests
  on made-up roots. The first round left two standing: vanilla content mixed
  with one part of the full patch was refused only through its executable, and
  a message's source was not looked at. Both have assertions now, and all 18
  are caught.

Checking a root takes 0.7 s to 1.0 s over the WSL mount: about 560 small files,
sixteen at a time (4.4 s one by one).

## Limits

- One root of each profile was recorded, all from one owner and one GOG
  release. Another 1.05 with other typed data runs as `altered`. Another 1.06,
  even a sound one, is refused until its content is recorded.
- What the content *does* is not looked at: whether every reference of the full
  catalogue resolves is [#453](https://github.com/diegoami/rt3engine/issues/453).
- `rt3ctl` calls the resolver since
  [#457](https://github.com/diegoami/rt3engine/issues/457)
  ([profile-commands-v1.md](profile-commands-v1.md)). The play window does not
  yet ([#458](https://github.com/diegoami/rt3engine/issues/458)): there an
  unqualified run on a 1.06 root still goes unnoticed.
- The content is read when it is resolved. A file changed between that and its
  loading is not noticed; binding a session to its fingerprint is
  [#456](https://github.com/diegoami/rt3engine/issues/456).
