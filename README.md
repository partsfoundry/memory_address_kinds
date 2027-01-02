# memory_address_kinds

[![check](https://github.com/partsfoundry/memory_address_kinds/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/partsfoundry/memory_address_kinds/actions/workflows/ci.yml?query=branch%3Amain)
[![proofs](https://github.com/partsfoundry/memory_address_kinds/actions/workflows/proofs.yml/badge.svg?branch=main)](https://github.com/partsfoundry/memory_address_kinds/actions/workflows/proofs.yml?query=branch%3Amain)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/partsfoundry/memory_address_kinds#license)
[![minimum Rust version](https://img.shields.io/badge/rust-1.85%2B-blue.svg)](https://github.com/partsfoundry/memory_address_kinds/blob/main/Cargo.toml)

Three kinds of memory address as three types, so that code cannot pass a physical address where it
means a virtual one, or a device's view of memory where it means the CPU's. Each type holds a `u64`
and nothing else. The crate is `no_std`, has no dependency and contains no `unsafe` code.

## What it does

A machine with an input-output memory management unit (IOMMU) has three address spaces that code
handles as plain numbers:

- `VirtualCpuAddress`: a virtual address as the CPU sees it, which the CPU's page tables translate.
- `VirtualDeviceAddress`: a virtual address as a device sees it, the address a device reads or
  writes in a direct memory access (DMA) transfer, which the IOMMU translates. Other sources call it
  an I/O virtual address. A peripheral component interconnect (PCI) base address register (BAR)
  holds an address on the PCI bus, which is not a `VirtualDeviceAddress`. A host bridge may
  translate it, so the value in a BAR is not by itself a `PhysicalMemoryAddress`. The physical
  address at which the CPU reaches a memory BAR is one.
- `PhysicalMemoryAddress`: the one physical address space where both translations end. It takes no
  view in its name because the CPU and every device share it. A memory-mapped input and output
  (MMIO) register address is a `PhysicalMemoryAddress`: the machine has one physical address space,
  and page tables map memory and registers alike.

As bare `u64` values the three mix silently, and the mistake passes every test wherever two of them
happen to be equal, as they are under an identity mapping. As three types, the mix is a compile
error.

Each type is `repr(transparent)` over `u64` and has the same methods:

- `new(u64)` wraps a value, unchecked, and `get()` hands it back. Both are `const fn`.
- `checked_add(bytes)` and `checked_sub(bytes)` move the address by a byte count and answer `None`
  past either end of the 64-bit space, in every build.
- `strict_add(bytes)` moves the address up by a byte count and panics on overflow in every build
  and in a `const`, as `u64::strict_add` does. The name is provisional.
- `checked_distance_from(other)` answers the byte distance from `other` up to the address, or `None`
  when `other` is higher. Equal addresses answer `Some(0)`. The name is provisional.
- `compare(other)` compares two addresses by value in a `const`, returning `core::cmp::Ordering`
  as `Ord::cmp` does. The name is provisional.
- `is_multiple_of(alignment)` and `checked_next_multiple_of(alignment)` answer as the `u64` methods
  of the same names do.
- `checked_previous_multiple_of(alignment)` rounds down to a multiple of the alignment, and answers
  `None` only for an alignment of zero. An alignment need not be a power of two.
- `Clone`, `Copy`, `PartialEq`, `Eq`, `PartialOrd`, `Ord` and `Hash` come from the value, and
  `Debug` prints it in hexadecimal: `PhysicalMemoryAddress(0x80200000)`. `core::fmt::LowerHex`
  prints the bare value as `u64` does, so `format!("{:#x}", address)` gives `0x80200000`.
- Under `cfg(kani)`, each type implements `kani::Arbitrary`, so a harness writes
  `kani::any::<PhysicalMemoryAddress>()`. Kani supplies that crate, so this adds no dependency.

The value is 64 bits on every target, whatever the width of `usize`. Page table entries, device
descriptors and IOMMU tables hold 64-bit addresses on 32-bit machines too, and a test built for the
host never truncates a physical address above 4 GiB.

## EXAMPLES

```rust
use memory_address_kinds::{PhysicalMemoryAddress, VirtualCpuAddress};

let frame = PhysicalMemoryAddress::new(0x8020_0000);
assert!(frame.is_multiple_of(4096));
assert_eq!(frame.checked_add(4096), Some(PhysicalMemoryAddress::new(0x8020_1000)));

// Past the end of the address space is an answer, not a wrap.
assert_eq!(PhysicalMemoryAddress::new(u64::MAX).checked_add(1), None);

// Rounding to a page boundary, down and up.
let pointer = VirtualCpuAddress::new(0x4000_1234);
assert_eq!(pointer.checked_previous_multiple_of(4096), Some(VirtualCpuAddress::new(0x4000_1000)));
assert_eq!(pointer.checked_next_multiple_of(4096), Some(VirtualCpuAddress::new(0x4000_2000)));

// Moving up by a known amount, where overflow is a bug the panic reports.
let end = frame.strict_add(4096);
assert_eq!(end, PhysicalMemoryAddress::new(0x8020_1000));

// The distance from a lower address, and `None` from a higher one.
assert_eq!(end.checked_distance_from(frame), Some(4096));
assert_eq!(frame.checked_distance_from(end), None);

// Comparing in a `const` context.
const ORDER: core::cmp::Ordering =
    PhysicalMemoryAddress::new(0x8020_0000).compare(PhysicalMemoryAddress::new(0x8020_1000));
assert!(ORDER.is_lt());

// The bare value in hexadecimal, as `u64` prints it.
assert_eq!(format!("{:#x}", frame), "0x80200000");
```

A function that takes one kind refuses the others at compile time:

```rust,compile_fail
use memory_address_kinds::{PhysicalMemoryAddress, VirtualCpuAddress};

fn read_at(address: VirtualCpuAddress) -> u64 {
    address.get()
}

read_at(PhysicalMemoryAddress::new(0x8020_0000)); // error: expected `VirtualCpuAddress`
```

Overflow in a `const` stops the build, as `u64::strict_add` does:

```rust,compile_fail
use memory_address_kinds::PhysicalMemoryAddress;

const PAST_THE_END: PhysicalMemoryAddress =
    PhysicalMemoryAddress::new(u64::MAX).strict_add(1);
```

The code that holds a mapping is the one place that turns one kind into another, and it says so:

```rust
use memory_address_kinds::{PhysicalMemoryAddress, VirtualCpuAddress};

/// A direct map: all physical memory, mapped at one fixed offset.
const DIRECT_MAP_OFFSET: u64 = 0xffff_8000_0000_0000;

fn direct_map(physical: PhysicalMemoryAddress) -> Option<VirtualCpuAddress> {
    physical.get().checked_add(DIRECT_MAP_OFFSET).map(VirtualCpuAddress::new)
}

assert_eq!(
    direct_map(PhysicalMemoryAddress::new(0x1000)),
    Some(VirtualCpuAddress::new(0xffff_8000_0000_1000))
);
```

## What is proven

Ten [Kani](https://github.com/model-checking/kani) harnesses, in `mod verification` at the end of
`src/lib.rs`. Each runs the methods on all three kinds. It checks `compare` against `Ord::cmp` and
every other answer against exact integer arithmetic in `u128`, so no specification repeats the code
it checks. Kani also checks every arithmetic operation for overflow and division by zero.

- `checked_add_is_the_exact_sum`: for any address and any byte count, `checked_add` answers the
  exact sum when it fits in a `u64`, and `None` only when it does not.
- `checked_sub_is_the_exact_difference`: for any address and any byte count, `checked_sub` answers
  the exact difference when it is not negative, and `None` only when it is.
- `strict_add_is_the_exact_sum`: for any address and any byte count whose sum fits in a `u64`,
  `strict_add` answers the exact sum.
- `strict_add_panics_on_overflow`: for any address and any byte count whose sum passes `u64::MAX`,
  `strict_add` panics.
- `checked_distance_from_is_the_exact_difference`: for any two addresses,
  `checked_distance_from` answers the exact difference when `other` is at or below the address, and
  `None` only when `other` is higher.
- `compare_orders_as_the_value`: for any two addresses, `compare` answers the ordering of the
  values as `Ord::cmp` does.
- `alignment_methods_never_panic`: no address and no alignment, zero included, makes
  `is_multiple_of`, `checked_next_multiple_of` or `checked_previous_multiple_of` panic.
- `alignment_methods_are_exact_for_powers_of_two`: the three alignment methods answer exactly for
  any address and any power-of-two alignment, which covers every page and block size.
- `alignment_methods_are_exact_near_zero`: the same, for every address and every alignment below
  256, zero and the alignments that are no power of two included.
- `alignment_methods_are_exact_near_the_top`: the same, for every address within 63 of `u64::MAX`
  and every alignment below 64, where the next multiple may not fit.

"Exactly" means this. `is_multiple_of` is true when the address is a whole number of alignments,
and for an alignment of zero only when the address is zero. Rounding up or down answers a multiple
of the alignment less than one alignment from the address, on the right side of it. Rounding up
answers `None` only when no such multiple fits in a `u64`, and both answer `None` for zero.

The alignment answers are not proven for every pair of 64-bit address and alignment. A model checker
turns a 64-bit division into a circuit, and proving two such circuits agree over every input ran
for more than 25 minutes without an answer. The three ranges above finish in minutes. The unit
tests check the alignments in between against `u64::checked_next_multiple_of` and the remainder.

Each harness has a patch in `falsifications/` that breaks the property it proves, and the proof
fails on the patched code. `new`, `get` and the derived traits lie outside the proofs, and so do
`Debug` and `LowerHex`; the unit tests cover them.

## What it leaves out, on purpose

Each omission below is deliberate. A request to add one should answer the reason beside it. Adding
an operation in a later release is a compatible change and removing one is not, so the set starts
small.

- No `From` or `Into`, in either direction. `.into()` is the silent conversion this crate
  exists to remove. `new` and `get` are the only ways in and out, and both say what they do at the
  call site.
- No conversion between kinds. Only a page table or an IOMMU mapping knows which physical
  address a virtual one reaches, so the conversion belongs to the code that holds the mapping, as
  the direct map example above shows.
- No arithmetic or bit operators. `+` and `-` on integers wrap in a release build and panic in a
  debug build, so the same expression means two things. The `checked_` methods answer `None`
  instead, in every build, and `strict_add` panics on overflow in every build and in a `const`, as
  the standard library's `strict_add` does. A mask with `&` hides the alignment it means, and
  `checked_previous_multiple_of` says it.
- No pointer conversions. Turning a `VirtualCpuAddress` into a pointer claims that the address
  is mapped, readable and valid for the type, which only the code that holds the mapping can claim.
  It writes `address.get() as *const T`, where a reader can see it.
- No `Default`. Address zero is a real address on many machines, not an empty value, and a
  default would hand it out unasked.
- No canonical-address check. Which virtual addresses are canonical depends on the paging mode
  (39, 48 or 57 bits, four or five levels), so the check belongs to the paging code that knows the
  mode. `new` accepts every `u64`.

## Building and testing

```sh
cargo build
cargo test
rustup target add x86_64-unknown-none aarch64-unknown-none-softfloat riscv64imac-unknown-none-elf
cargo build --lib --target x86_64-unknown-none   # also aarch64-unknown-none-softfloat, riscv64imac-unknown-none-elf
```

Run `rustup target add` once, before the first bare-metal build. Without it, that build stops with
`can't find crate for core`. The tests run on the host in a fraction of a second. The crate has no
features, so a plain `cargo test` runs every test.

### Running the proofs

The proofs need Kani, which `rustup` does not install. Install it once, with network access. Run
`cargo install --locked kani-verifier --version 0.69.0`, then `cargo kani setup`, which downloads a
model checker. CI uses version 0.69.0, and another version may verify differently.

Then `cargo kani`, from the crate's directory, runs all ten harnesses one after another. The times
below come from a run of the six earlier harnesses. On a GitHub-hosted runner it takes about two
minutes. No model checker process used more than about 320 megabytes on a machine with 80 cores.
The division in the alignment proofs is the slow part: the slowest harness,
`alignment_methods_are_exact_for_powers_of_two`, takes about a minute and a half, and the other
five together take about 45 seconds. `cargo kani -j 3` runs three harnesses at a time and is
bounded by the slowest one. CI runs plain `cargo kani`, with no extra flags. To run one harness,
give its full path and `--exact`:

```sh
cargo kani --harness verification::checked_add_is_the_exact_sum --exact
```

A passing run prints several lines that look alarming. All of them are expected:

- `warning: use of an unstable feature`, about `#![feature(register_tool)]`, which Kani sets.
- `warning: Found the following unsupported constructs`, followed by "Verification will fail if
  one or more of these constructs is reachable". A run that ends in `VERIFICATION:- SUCCESSFUL`
  never reached them.
- Checks described as unreachable code. They report code that cannot run, and they are no failure.
- Future-compatibility warnings from the toolchain Kani ships.

Trust the last line of the run, and not the length of the output: `Complete - 10 successfully
verified harnesses, 0 failures, 10 total.`

### Running one falsification patch

```sh
patch -p1 --no-backup-if-mismatch < falsifications/verification.checked_add_is_the_exact_sum.patch
cargo kani --harness verification::checked_add_is_the_exact_sum --exact   # ends VERIFICATION:- FAILED
git checkout -- src
```

The harness name is the part of the patch's file name after `verification.`. The run ends with
`Complete - 0 successfully verified harnesses, 1 failures, 1 total.`, and the failed check names
the assertion that the patch breaks, on the line that starts `Failed Checks:`. The output around it
lists many more checks, so `| grep 'Failed Checks'` after the command finds the one that matters.
`git checkout -- src` reverts the patch.

## Documentation

```sh
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
```

This builds the documentation with every warning an error, and prints nothing but
`Finished` and the path of the page it wrote. The crate has no fuzz target.

## BUGS

- A type protects only while the value stays wrapped. Code that calls `get` at once and passes the
  bare `u64` on has the protection of a bare `u64`. The types help where function signatures take
  them.
- The types cannot stop a deliberate wrong conversion, such as
  `PhysicalMemoryAddress::new(virtual_address.get())`. They stop the silent one.
- The names `strict_add`, `checked_distance_from` and `compare` are provisional and await
  ratification before release.

## How it differs from other address crates

Read from each crate's source on crates.io, at the newest version published, pre-releases included.

- [`x86_64`](https://crates.io/crates/x86_64) 0.16.0-rc.0 has `VirtAddr(u64)` and `PhysAddr(u64)`. Its
  `new` panics on a non-canonical virtual address or a physical address with a bit set above bit 51,
  by the x86-64 rules, and `try_new` refuses one. It implements `Add<u64>` and `Sub<u64>`, which
  panic on overflow, offers `align_up` and `align_down` for power-of-two alignments, converts a
  virtual address to and from a pointer, and implements `kani::Arbitrary` for both types under
  `cfg(kani)`.
- [`memory_addresses`](https://crates.io/crates/memory_addresses) 0.4.0, from the Hermit project, has
  `VirtAddr` and `PhysAddr` over `u64` on x86-64, 64-bit Arm and RISC-V and over `usize` elsewhere, with
  each architecture's canonical check in `new`. It implements `From<usize>`, `Add`, `Sub` and the bit
  operators, and gives `checked_add` and `checked_sub` through its `MemoryAddress` trait.
- [`memory_addr`](https://crates.io/crates/memory_addr) 0.5.0-alpha.const-addr-and-ranges.0, from the
  ArceOS project, mints
  `PhysAddr(usize)` and `VirtAddr(usize)` with one macro. They implement `From<usize>`, `Into<usize>`,
  `Default`, and `Add` and `Sub`, which panic on overflow in a debug build; its `MemoryAddr` trait
  adds the `checked_`, `wrapping_` and `overflowing_` forms, alignment for powers of two, and address
  ranges. This pre-release can make the types and traits `const`, and needs a nightly compiler.

None of the three has a type for an address as a device sees it, so a DMA address shares a type
with a physical one, and nothing marks where an IOMMU translates. This crate adds
`VirtualDeviceAddress`, keeps a `u64` on every target, leaves the canonical check to paging code, and
has no conversion that compiles without a call a reader can see.

Each claim above describes the version it names. [`docs/compared-crates.toml`](docs/compared-crates.toml)
records the date of each reading; a weekly check opens an issue when one of these crates releases a
newer version.

## Minimum Rust version

1.85. To check it, install that toolchain and its bare-metal target, then test and build with it:

```sh
rustup toolchain install 1.85 --profile minimal --target x86_64-unknown-none
cargo +1.85 test
cargo +1.85 build --lib --target x86_64-unknown-none
```

## License

Licensed under either of the MIT license ([LICENSE-MIT](LICENSE-MIT)) or the Apache License,
Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), at your option.
