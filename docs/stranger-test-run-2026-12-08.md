# Stranger run, 2026-12-08

The first run of this repository's stranger test. It records what the stranger did, what it found,
and what the README now says as a result.

## How it was run

- A fresh agent session with no memory of this repository, given one task: get the crate building
  with its tests passing, then run everything the README tells a newcomer to run, following the
  README and nothing else.
- Its working directory was an empty folder holding one fresh clone of `main` at `622c925`. It was
  told to read nothing outside the clone, to change nothing but the falsification patch it applied
  and reverted, and to write down every question and every place the README lied, omitted or
  assumed.
- The stranger did not read the answer key: `docs/stranger-test.md` was in the clone, and it
  followed the README alone.

## Result

| Measure | Outcome |
|---|---|
| Build | passed, `cargo build` |
| Tests | passed: 12 unit tests, 3 documentation tests and 2 `compile_fail` documentation tests |
| Documentation | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` passed |
| Bare metal | `cargo build --lib --target <target>` passed for `x86_64-unknown-none`, `aarch64-unknown-none-softfloat` and `riscv64imac-unknown-none-elf` |
| Proofs | passed: plain `cargo kani`, 6 of 6 harnesses, 4 minutes 12 seconds, about 313 megabytes at the largest model checker process; the slowest harness took 172 seconds |
| One harness alone | `cargo kani --harness verification::checked_add_is_the_exact_sum --exact` passed in 1.7 seconds |
| One falsification | the patch applied, the harness ended `VERIFICATION:- FAILED` on `assertion failed: result as u128 == sum`, and `git checkout -- src` left a clean tree |
| Minimum Rust version | 1.85.1: `cargo +1.85 test` and the bare-metal build passed |
| Fuzzing | not run: the README names no fuzz target, and the crate has none |
| Installed by the stranger | nothing: Kani 0.68.0, toolchain 1.85 and the three targets were already present, so the run did not test the install path or the `can't find crate for core` claim |

Kani printed the warnings the README lists as expected and reported success.

## Findings, and what changed

1. The README said the proofs took under two minutes, with the slowest harness about a minute and
   a half. That figure was for three harnesses at a time; the plain `cargo kani` the README and CI
   run took four minutes, the slowest harness three. The README now gives the plain figure and
   says what `-j 3` does.
2. The failed check of a falsified harness sits among many more lines. The README now says to
   look for `Failed Checks:`.
3. The README had no documentation command. It now has one.
4. Not found, and so not changed: the stranger reported that a plain `cargo doc` failed once and
   did not capture the error. Run again, on its clone and on a new one, plain `cargo doc` passed.
   The report does not hold.

## Questions, from its write-up

1. Does a plain `cargo doc` fail because of a lint that CI treats as an error? (No: it passes.)
2. What is the expected total time for plain `cargo kani`? (Answered by finding 1.)
3. Is there a fuzz target? (No; the README now says so.)

## Not shown by this run

The install of Kani, the targets and the 1.85 toolchain, and the `can't find crate for core` claim,
which need a machine without them. The weekly stranger cadence has no such check; a later run on a
clean machine can record one.
