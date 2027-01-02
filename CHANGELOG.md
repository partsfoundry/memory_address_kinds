# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## Unreleased

Nothing yet.

## 0.1.0-pre.2 (2027-01-02)

- `strict_add`, `checked_distance_from` and `compare` (all three provisional names) and
  `core::fmt::LowerHex` on all three address types. Unit tests cover the edges, and Kani proofs
  with falsification patches cover the new arithmetic and comparison.

## 0.1.0-pre.1 (2026-12-09)

- First version: `VirtualCpuAddress`, `VirtualDeviceAddress` and `PhysicalMemoryAddress`, each
  `repr(transparent)` over `u64`, with `new`, `get`, `checked_add`, `checked_sub`,
  `is_multiple_of`, `checked_next_multiple_of` and `checked_previous_multiple_of` (a provisional
  name). `Debug` prints hexadecimal, and `kani::Arbitrary` comes under `cfg(kani)`.
- No `From`, `Into`, operators, conversions between kinds, pointer conversions or `Default`, so
  that every change of kind is a call a reader can see. The README says why for each.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
