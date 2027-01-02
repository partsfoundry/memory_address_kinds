//! Three kinds of memory address, each its own type, so that code cannot pass one where it means
//! another.
//!
//! A machine with an input-output memory management unit (IOMMU) has three address spaces that
//! code handles as numbers:
//!
//! - [`VirtualCpuAddress`]: a virtual address as the CPU sees it, which the CPU's page tables
//!   translate.
//! - [`VirtualDeviceAddress`]: a virtual address as a device sees it, the address a device reads or
//!   writes in a direct memory access (DMA) transfer, which the IOMMU translates.
//! - [`PhysicalMemoryAddress`]: the one physical address space that both translations end in.
//!
//! As bare `u64` values the three mix silently. A function that wants a physical address accepts
//! a virtual one, and the mistake compiles, runs and passes every test wherever the two happen to
//! be equal, as they are under an identity mapping. As three types, passing one where another is
//! wanted is a compile error, and turning one into another takes a call that a reader can see.
//!
//! The crate is `no_std`, has no dependency and contains no `unsafe` code.
//!

//! # Examples
//!
//! ```
//! use memory_address_kinds::{PhysicalMemoryAddress, VirtualCpuAddress};
//!
//! let frame = PhysicalMemoryAddress::new(0x8020_0000);
//! assert!(frame.is_multiple_of(4096));
//!
//! let end = frame.checked_add(4096).unwrap();
//! assert_eq!(end.get(), 0x8020_1000);
//!
//! // Past the end of the address space is an answer, not a wrap.
//! assert_eq!(PhysicalMemoryAddress::new(u64::MAX).checked_add(1), None);
//!
//! // Rounding to a page boundary, down and up.
//! let pointer = VirtualCpuAddress::new(0x4000_1234);
//! assert_eq!(pointer.checked_previous_multiple_of(4096), Some(VirtualCpuAddress::new(0x4000_1000)));
//! assert_eq!(pointer.checked_next_multiple_of(4096), Some(VirtualCpuAddress::new(0x4000_2000)));
//!
//! // Moving up by a known amount, where overflow is a bug the panic reports.
//! assert_eq!(frame.strict_add(4096), PhysicalMemoryAddress::new(0x8020_1000));
//!
//! // The distance from a lower address, and `None` from a higher one.
//! assert_eq!(end.checked_distance_from(frame), Some(4096));
//! assert_eq!(frame.checked_distance_from(end), None);
//!
//! // Comparing in a `const` context.
//! const ORDER: core::cmp::Ordering =
//!     PhysicalMemoryAddress::new(0x8020_0000).compare(PhysicalMemoryAddress::new(0x8020_1000));
//! assert!(ORDER.is_lt());
//!
//! // The bare value in hexadecimal, as `u64` prints it.
//! assert_eq!(format!("{:#x}", frame), "0x80200000");
//! ```

//! A physical address is not a virtual one, and the compiler says so:
//!
//! ```compile_fail
//! use memory_address_kinds::{PhysicalMemoryAddress, VirtualCpuAddress};
//!
//! fn read_at(address: VirtualCpuAddress) -> u64 {
//!     address.get()
//! }
//!
//! read_at(PhysicalMemoryAddress::new(0x8020_0000));
//! ```
//!
//! Overflow in a `const` stops the build, as `u64::strict_add` does:
//!
//! ```compile_fail
//! use memory_address_kinds::PhysicalMemoryAddress;
//!
//! const PAST_THE_END: PhysicalMemoryAddress =
//!     PhysicalMemoryAddress::new(u64::MAX).strict_add(1);
//! ```
//!

//! # The value is 64 bits everywhere
//!
//! Each type holds a `u64` on every target, whatever the width of `usize`. Page table entries,
//! device descriptors and IOMMU tables hold 64-bit addresses on 32-bit machines too, and a test
//! built for the host never truncates a physical address above 4 GiB.
//!

//! # What this crate leaves out, on purpose
//!
//! Each omission below is deliberate, and a request to add one should answer the reason beside it.
//! Adding an operation in a later release is a compatible change and removing one is not, so the
//! set starts small.
//!
//! - **No `From` or `Into`, in either direction.** `.into()` is the silent conversion this crate
//!   exists to remove. [`new`](VirtualCpuAddress::new) and [`get`](VirtualCpuAddress::get) are the
//!   only ways in and out, and both name what they do at the call site.
//! - **No conversion between kinds.** Only a page table or an IOMMU mapping knows which physical
//!   address a virtual one reaches, so the conversion belongs to the code that holds the mapping. A
//!   function in this crate that turned one kind into another would claim a mapping it cannot see.
//! - **No arithmetic or bit operators.** `+` and `-` on integers wrap in a release build and panic
//!   in a debug build, so the same expression means two things. The `checked_` methods answer
//!   [`None`] instead, in every build, and `strict_add` panics on overflow in every build and in a
//!   `const`, as the standard library's `strict_add` does. A mask with `&` hides the alignment it
//!   means; [`checked_previous_multiple_of`](VirtualCpuAddress::checked_previous_multiple_of) says
//!   it.
//! - **No pointer conversions.** Turning a [`VirtualCpuAddress`] into a pointer is a claim that the
//!   address is mapped, readable and valid for the type, which only the code that holds the
//!   mapping can make. It writes `address.get() as *const T`, where a reader can see it.
//! - **No `Default`.** Address zero is a real address on many machines, not an empty value, and a
//!   default would hand it out unasked.
//! - **No canonical-address check.** Which virtual addresses are canonical depends on the paging
//!   mode (39, 48 or 57 bits, four or five levels), so the check belongs to the paging code that
//!   knows the mode. [`new`](VirtualCpuAddress::new) accepts every `u64`.
//!
//! Register addresses are not an omission: a memory-mapped input and output (MMIO) register
//! address is a [`PhysicalMemoryAddress`], because the machine has one physical address space.

#![no_std]

/// The arithmetic each address kind exposes, written once on bare `u64` values.
///
/// A `checked_` function answers [`None`] where the exact result does not fit in a `u64`, and
/// never panics or wraps; `strict_add` panics there instead.
mod arithmetic {
    /// `value + bytes`, or [`None`] past `u64::MAX`.
    pub(crate) const fn checked_add(value: u64, bytes: u64) -> Option<u64> {
        value.checked_add(bytes)
    }

    /// `value - bytes`, or [`None`] below zero.
    pub(crate) const fn checked_sub(value: u64, bytes: u64) -> Option<u64> {
        value.checked_sub(bytes)
    }

    /// Whether `value` is a multiple of `alignment`. Zero is the only multiple of zero, as in
    /// `u64::is_multiple_of`.
    pub(crate) const fn is_multiple_of(value: u64, alignment: u64) -> bool {
        if alignment == 0 {
            value == 0
        } else {
            value % alignment == 0
        }
    }

    /// The smallest multiple of `alignment` at or above `value`, or [`None`] when `alignment` is
    /// zero or that multiple is past `u64::MAX`.
    pub(crate) const fn checked_next_multiple_of(value: u64, alignment: u64) -> Option<u64> {
        value.checked_next_multiple_of(alignment)
    }

    /// The largest multiple of `alignment` at or below `value`, or [`None`] when `alignment` is
    /// zero. Zero is a multiple of every alignment, so no other value lacks one.
    pub(crate) const fn checked_previous_multiple_of(value: u64, alignment: u64) -> Option<u64> {
        if alignment == 0 {
            None
        } else {
            Some(value - value % alignment)
        }
    }

    /// `value + bytes`, panicking past `u64::MAX` in every build.
    #[track_caller]
    pub(crate) const fn strict_add(value: u64, bytes: u64) -> u64 {
        match value.checked_add(bytes) {
            Some(value) => value,
            None => panic!("attempt to add with overflow"),
        }
    }

    /// The ordering of `value` against `other`, as `Ord::cmp` answers it.
    pub(crate) const fn compare(value: u64, other: u64) -> core::cmp::Ordering {
        if value < other {
            core::cmp::Ordering::Less
        } else if value > other {
            core::cmp::Ordering::Greater
        } else {
            core::cmp::Ordering::Equal
        }
    }
}

/// Writes `Name(0x...)`, the address in hexadecimal, for every kind's `Debug`.
fn debug_hexadecimal(
    name: &str,
    value: u64,
    formatter: &mut core::fmt::Formatter<'_>,
) -> core::fmt::Result {
    write!(formatter, "{name}({value:#x})")
}

/// A virtual address as the CPU sees it: the address a load, a store or an instruction fetch
/// names, which the CPU's page tables translate to a [`PhysicalMemoryAddress`].
///
/// It holds a `u64` on every target. [`new`](Self::new) accepts every value and checks nothing,
/// canonical form included: that check depends on the paging mode, which this type does not know.
/// The crate documentation lists what the type leaves out, and why.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct VirtualCpuAddress(u64);

impl VirtualCpuAddress {
    /// Wraps `value` as a CPU virtual address, unchecked.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The address as a bare `u64`, named as `NonZeroU64::get` is.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The address `bytes` above this one, or [`None`] past `u64::MAX`.
    pub const fn checked_add(self, bytes: u64) -> Option<Self> {
        match arithmetic::checked_add(self.0, bytes) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The address `bytes` below this one, or [`None`] below zero.
    pub const fn checked_sub(self, bytes: u64) -> Option<Self> {
        match arithmetic::checked_sub(self.0, bytes) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// Whether the address is a multiple of `alignment`, as `u64::is_multiple_of` answers it: an
    /// `alignment` of zero answers true for address zero only.
    pub const fn is_multiple_of(self, alignment: u64) -> bool {
        arithmetic::is_multiple_of(self.0, alignment)
    }

    /// The lowest address at or above this one that is a multiple of `alignment`, or [`None`] when
    /// `alignment` is zero or that address is past `u64::MAX`, as `u64::checked_next_multiple_of`
    /// answers it.
    #[doc(alias = "align_up")]
    pub const fn checked_next_multiple_of(self, alignment: u64) -> Option<Self> {
        match arithmetic::checked_next_multiple_of(self.0, alignment) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The highest address at or below this one that is a multiple of `alignment`, or [`None`]
    /// when `alignment` is zero.
    #[doc(alias = "align_down")]
    pub const fn checked_previous_multiple_of(self, alignment: u64) -> Option<Self> {
        match arithmetic::checked_previous_multiple_of(self.0, alignment) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The address `bytes` above this one, panicking if the sum is past `u64::MAX`.
    ///
    /// The panic happens in every build and in a `const`, as `u64::strict_add` does.
    ///
    /// # Panics
    ///
    /// Panics when `self.get() + bytes` exceeds `u64::MAX`.
    ///
    /// Name: provisional. The issue proposed `strict_add`; the standard library's `strict_add`
    /// gives the name the same meaning.
    #[track_caller]
    pub const fn strict_add(self, bytes: u64) -> Self {
        Self(arithmetic::strict_add(self.0, bytes))
    }

    /// The number of bytes from `other` to this address, or [`None`] when `other` is higher.
    ///
    /// Equal addresses answer `Some(0)`.
    ///
    /// Name: provisional. The issue proposed `checked_distance_from`; it names a checked answer and
    /// the address the distance is measured from.
    pub const fn checked_distance_from(self, other: Self) -> Option<u64> {
        arithmetic::checked_sub(self.0, other.0)
    }

    /// Compares this address with `other` by value, as `Ord::cmp` does, in a `const` context.
    ///
    /// `Ordering::Less` means this address is lower, `Ordering::Greater` that it is higher, and
    /// `Ordering::Equal` that the two hold the same value.
    ///
    /// Name: provisional. Considered `cmp` (it shadows `Ord::cmp` when a caller passes a
    /// reference), `const_cmp` and `is_before`; `compare` returns `core::cmp::Ordering` and so
    /// answers every relation.
    pub const fn compare(self, other: Self) -> core::cmp::Ordering {
        arithmetic::compare(self.0, other.0)
    }
}

impl core::fmt::Debug for VirtualCpuAddress {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        debug_hexadecimal("VirtualCpuAddress", self.0, formatter)
    }
}

impl core::fmt::LowerHex for VirtualCpuAddress {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::LowerHex::fmt(&self.0, formatter)
    }
}

/// A virtual address as a device sees it: the address a device reads or writes in a direct memory
/// access transfer, which the IOMMU translates to a [`PhysicalMemoryAddress`]. Some sources call it
/// an I/O virtual address.
///
/// Where neither an IOMMU nor a host bridge translates the address, or the mapping is the
/// identity, the value equals the physical address, and the type still says which view the code
/// means.
///
/// A peripheral component interconnect (PCI) base address register (BAR) holds an address on the
/// PCI bus, which is not a `VirtualDeviceAddress`. A host bridge may translate it, so the value in
/// a BAR is not by itself a [`PhysicalMemoryAddress`]. The physical address at which the CPU
/// reaches a memory BAR is one.
///
/// It holds a `u64` on every target. [`new`](Self::new) accepts every value and checks nothing.
/// The crate documentation lists what the type leaves out, and why.
#[doc(alias = "iova")]
#[doc(alias = "bus_address")]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct VirtualDeviceAddress(u64);

impl VirtualDeviceAddress {
    /// Wraps `value` as a device virtual address, unchecked.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The address as a bare `u64`, named as `NonZeroU64::get` is.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The address `bytes` above this one, or [`None`] past `u64::MAX`.
    pub const fn checked_add(self, bytes: u64) -> Option<Self> {
        match arithmetic::checked_add(self.0, bytes) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The address `bytes` below this one, or [`None`] below zero.
    pub const fn checked_sub(self, bytes: u64) -> Option<Self> {
        match arithmetic::checked_sub(self.0, bytes) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// Whether the address is a multiple of `alignment`, as `u64::is_multiple_of` answers it: an
    /// `alignment` of zero answers true for address zero only.
    pub const fn is_multiple_of(self, alignment: u64) -> bool {
        arithmetic::is_multiple_of(self.0, alignment)
    }

    /// The lowest address at or above this one that is a multiple of `alignment`, or [`None`] when
    /// `alignment` is zero or that address is past `u64::MAX`, as `u64::checked_next_multiple_of`
    /// answers it.
    #[doc(alias = "align_up")]
    pub const fn checked_next_multiple_of(self, alignment: u64) -> Option<Self> {
        match arithmetic::checked_next_multiple_of(self.0, alignment) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The highest address at or below this one that is a multiple of `alignment`, or [`None`]
    /// when `alignment` is zero.
    #[doc(alias = "align_down")]
    pub const fn checked_previous_multiple_of(self, alignment: u64) -> Option<Self> {
        match arithmetic::checked_previous_multiple_of(self.0, alignment) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The address `bytes` above this one, panicking if the sum is past `u64::MAX`.
    ///
    /// The panic happens in every build and in a `const`, as `u64::strict_add` does.
    ///
    /// # Panics
    ///
    /// Panics when `self.get() + bytes` exceeds `u64::MAX`.
    ///
    /// Name: provisional. The issue proposed `strict_add`; the standard library's `strict_add`
    /// gives the name the same meaning.
    #[track_caller]
    pub const fn strict_add(self, bytes: u64) -> Self {
        Self(arithmetic::strict_add(self.0, bytes))
    }

    /// The number of bytes from `other` to this address, or [`None`] when `other` is higher.
    ///
    /// Equal addresses answer `Some(0)`.
    ///
    /// Name: provisional. The issue proposed `checked_distance_from`; it names a checked answer and
    /// the address the distance is measured from.
    pub const fn checked_distance_from(self, other: Self) -> Option<u64> {
        arithmetic::checked_sub(self.0, other.0)
    }

    /// Compares this address with `other` by value, as `Ord::cmp` does, in a `const` context.
    ///
    /// `Ordering::Less` means this address is lower, `Ordering::Greater` that it is higher, and
    /// `Ordering::Equal` that the two hold the same value.
    ///
    /// Name: provisional. Considered `cmp` (it shadows `Ord::cmp` when a caller passes a
    /// reference), `const_cmp` and `is_before`; `compare` returns `core::cmp::Ordering` and so
    /// answers every relation.
    pub const fn compare(self, other: Self) -> core::cmp::Ordering {
        arithmetic::compare(self.0, other.0)
    }
}

impl core::fmt::Debug for VirtualDeviceAddress {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        debug_hexadecimal("VirtualDeviceAddress", self.0, formatter)
    }
}

impl core::fmt::LowerHex for VirtualDeviceAddress {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::LowerHex::fmt(&self.0, formatter)
    }
}

/// A physical memory address: a place in the one physical address space, where both a
/// [`VirtualCpuAddress`] and a [`VirtualDeviceAddress`] end after translation.
///
/// It takes no view in its name because there is only one physical address space, shared by the
/// CPU and by every device. The address of a memory-mapped input and output (MMIO) register is a
/// `PhysicalMemoryAddress` too.
///
/// It holds a `u64` on every target. [`new`](Self::new) accepts every value and checks nothing.
/// The crate documentation lists what the type leaves out, and why.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct PhysicalMemoryAddress(u64);

impl PhysicalMemoryAddress {
    /// Wraps `value` as a physical memory address, unchecked.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The address as a bare `u64`, named as `NonZeroU64::get` is.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The address `bytes` above this one, or [`None`] past `u64::MAX`.
    pub const fn checked_add(self, bytes: u64) -> Option<Self> {
        match arithmetic::checked_add(self.0, bytes) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The address `bytes` below this one, or [`None`] below zero.
    pub const fn checked_sub(self, bytes: u64) -> Option<Self> {
        match arithmetic::checked_sub(self.0, bytes) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// Whether the address is a multiple of `alignment`, as `u64::is_multiple_of` answers it: an
    /// `alignment` of zero answers true for address zero only.
    pub const fn is_multiple_of(self, alignment: u64) -> bool {
        arithmetic::is_multiple_of(self.0, alignment)
    }

    /// The lowest address at or above this one that is a multiple of `alignment`, or [`None`] when
    /// `alignment` is zero or that address is past `u64::MAX`, as `u64::checked_next_multiple_of`
    /// answers it.
    #[doc(alias = "align_up")]
    pub const fn checked_next_multiple_of(self, alignment: u64) -> Option<Self> {
        match arithmetic::checked_next_multiple_of(self.0, alignment) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The highest address at or below this one that is a multiple of `alignment`, or [`None`]
    /// when `alignment` is zero.
    #[doc(alias = "align_down")]
    pub const fn checked_previous_multiple_of(self, alignment: u64) -> Option<Self> {
        match arithmetic::checked_previous_multiple_of(self.0, alignment) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// The address `bytes` above this one, panicking if the sum is past `u64::MAX`.
    ///
    /// The panic happens in every build and in a `const`, as `u64::strict_add` does.
    ///
    /// # Panics
    ///
    /// Panics when `self.get() + bytes` exceeds `u64::MAX`.
    ///
    /// Name: provisional. The issue proposed `strict_add`; the standard library's `strict_add`
    /// gives the name the same meaning.
    #[track_caller]
    pub const fn strict_add(self, bytes: u64) -> Self {
        Self(arithmetic::strict_add(self.0, bytes))
    }

    /// The number of bytes from `other` to this address, or [`None`] when `other` is higher.
    ///
    /// Equal addresses answer `Some(0)`.
    ///
    /// Name: provisional. The issue proposed `checked_distance_from`; it names a checked answer and
    /// the address the distance is measured from.
    pub const fn checked_distance_from(self, other: Self) -> Option<u64> {
        arithmetic::checked_sub(self.0, other.0)
    }

    /// Compares this address with `other` by value, as `Ord::cmp` does, in a `const` context.
    ///
    /// `Ordering::Less` means this address is lower, `Ordering::Greater` that it is higher, and
    /// `Ordering::Equal` that the two hold the same value.
    ///
    /// Name: provisional. Considered `cmp` (it shadows `Ord::cmp` when a caller passes a
    /// reference), `const_cmp` and `is_before`; `compare` returns `core::cmp::Ordering` and so
    /// answers every relation.
    pub const fn compare(self, other: Self) -> core::cmp::Ordering {
        arithmetic::compare(self.0, other.0)
    }
}

impl core::fmt::Debug for PhysicalMemoryAddress {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        debug_hexadecimal("PhysicalMemoryAddress", self.0, formatter)
    }
}

impl core::fmt::LowerHex for PhysicalMemoryAddress {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::LowerHex::fmt(&self.0, formatter)
    }
}

/// `kani::Arbitrary` for the three kinds, so a harness in another crate can write
/// `kani::any::<PhysicalMemoryAddress>()`: any `u64`, wrapped.
///
/// Compiled only under `cfg(kani)`; no harness here depends on it.
#[cfg(kani)]
mod arbitrary {
    use super::{PhysicalMemoryAddress, VirtualCpuAddress, VirtualDeviceAddress};

    impl kani::Arbitrary for VirtualCpuAddress {
        fn any() -> Self {
            Self(kani::any())
        }
    }

    impl kani::Arbitrary for VirtualDeviceAddress {
        fn any() -> Self {
            Self(kani::any())
        }
    }

    impl kani::Arbitrary for PhysicalMemoryAddress {
        fn any() -> Self {
            Self(kani::any())
        }
    }
}

/// The proofs, for `cargo kani`. The arithmetic and comparison harnesses take any two `u64`
/// values; `strict_add` is proved to answer the exact sum when it fits and to panic when it does
/// not. The alignment harnesses prove that no address and alignment can make a method panic, then
/// check each answer exactly over three ranges: any address with any power-of-two alignment, every
/// address below 256 with every alignment below 256, and every address within 63 of `u64::MAX`
/// with every alignment below 64. Arithmetic and alignment answers are checked against exact
/// integer arithmetic in `u128`, and `compare` answers against `Ord::cmp`, so no specification
/// repeats the code it checks. Behind `#[cfg(kani)]`, so only `cargo kani` compiles it.
#[cfg(kani)]
mod verification {
    use super::*;

    /// The three kinds' answers to one method, as bare `u64` values, for a harness to check one
    /// at a time.
    fn unwrapped<A, B, C>(
        cpu: Option<A>,
        device: Option<B>,
        physical: Option<C>,
        get_cpu: fn(A) -> u64,
        get_device: fn(B) -> u64,
        get_physical: fn(C) -> u64,
    ) -> [Option<u64>; 3] {
        [
            cpu.map(get_cpu),
            device.map(get_device),
            physical.map(get_physical),
        ]
    }

    /// Whether `value` is a multiple of `alignment`, by division and multiplication in `u128`,
    /// where the implementation takes a remainder. `alignment` is not zero.
    fn is_exact_multiple(value: u64, alignment: u64) -> bool {
        (value / alignment) as u128 * alignment as u128 == value as u128
    }

    /// Checks the three alignment methods on every kind for one address and alignment. The kinds
    /// must agree, and the first kind's answer is checked against the specification, so the
    /// solver checks one division in the specification rather than three.
    ///
    /// `is_multiple_of` answers true exactly when the address is a whole number of alignments, and
    /// for an alignment of zero exactly when the address is zero.
    ///
    /// `checked_next_multiple_of` answers a multiple of the alignment at or above the address and
    /// less than one alignment above it. It answers `None` only for an alignment of zero, or when
    /// the largest multiple that fits in a `u64` is below the address.
    ///
    /// `checked_previous_multiple_of` answers a multiple of the alignment at or below the address
    /// and less than one alignment below it, and `None` exactly for an alignment of zero.
    fn check_alignment_methods(value: u64, alignment: u64) {
        let multiple = if alignment == 0 {
            value == 0
        } else {
            is_exact_multiple(value, alignment)
        };
        assert!(VirtualCpuAddress::new(value).is_multiple_of(alignment) == multiple);
        assert!(VirtualDeviceAddress::new(value).is_multiple_of(alignment) == multiple);
        assert!(PhysicalMemoryAddress::new(value).is_multiple_of(alignment) == multiple);

        let next = unwrapped(
            VirtualCpuAddress::new(value).checked_next_multiple_of(alignment),
            VirtualDeviceAddress::new(value).checked_next_multiple_of(alignment),
            PhysicalMemoryAddress::new(value).checked_next_multiple_of(alignment),
            VirtualCpuAddress::get,
            VirtualDeviceAddress::get,
            PhysicalMemoryAddress::get,
        );
        assert!(next[1] == next[0] && next[2] == next[0]);
        match next[0] {
            Some(result) => {
                assert!(alignment != 0);
                assert!(is_exact_multiple(result, alignment));
                assert!(result >= value);
                assert!((result as u128) < value as u128 + alignment as u128);
            }
            None => assert!(alignment == 0 || (u64::MAX / alignment) * alignment < value),
        }

        let previous = unwrapped(
            VirtualCpuAddress::new(value).checked_previous_multiple_of(alignment),
            VirtualDeviceAddress::new(value).checked_previous_multiple_of(alignment),
            PhysicalMemoryAddress::new(value).checked_previous_multiple_of(alignment),
            VirtualCpuAddress::get,
            VirtualDeviceAddress::get,
            PhysicalMemoryAddress::get,
        );
        assert!(previous[1] == previous[0] && previous[2] == previous[0]);
        match previous[0] {
            Some(result) => {
                assert!(alignment != 0);
                assert!(is_exact_multiple(result, alignment));
                assert!(result <= value);
                assert!((value as u128) < result as u128 + alignment as u128);
            }
            None => assert!(alignment == 0),
        }
    }

    /// Falsification: replayable `falsifications/verification.checked_add_is_the_exact_sum.patch`
    ///
    /// `checked_add` answers the exact sum when it fits in a `u64` and `None` when it does not, on
    /// every kind, for every address and byte count.
    #[kani::proof]
    #[kani::unwind(4)]
    fn checked_add_is_the_exact_sum() {
        let value: u64 = kani::any();
        let bytes: u64 = kani::any();
        let answers = unwrapped(
            VirtualCpuAddress::new(value).checked_add(bytes),
            VirtualDeviceAddress::new(value).checked_add(bytes),
            PhysicalMemoryAddress::new(value).checked_add(bytes),
            VirtualCpuAddress::get,
            VirtualDeviceAddress::get,
            PhysicalMemoryAddress::get,
        );
        let sum = value as u128 + bytes as u128;
        for answer in answers {
            match answer {
                Some(result) => assert!(result as u128 == sum),
                None => assert!(sum > u64::MAX as u128),
            }
        }
    }

    /// Falsification: replayable `falsifications/verification.checked_sub_is_the_exact_difference.patch`
    ///
    /// `checked_sub` answers the exact difference when it is not negative and `None` when it is,
    /// on every kind, for every address and byte count.
    #[kani::proof]
    #[kani::unwind(4)]
    fn checked_sub_is_the_exact_difference() {
        let value: u64 = kani::any();
        let bytes: u64 = kani::any();
        let answers = unwrapped(
            VirtualCpuAddress::new(value).checked_sub(bytes),
            VirtualDeviceAddress::new(value).checked_sub(bytes),
            PhysicalMemoryAddress::new(value).checked_sub(bytes),
            VirtualCpuAddress::get,
            VirtualDeviceAddress::get,
            PhysicalMemoryAddress::get,
        );
        for answer in answers {
            match answer {
                Some(result) => assert!(result as u128 + bytes as u128 == value as u128),
                None => assert!(bytes > value),
            }
        }
    }

    /// Falsification: replayable `falsifications/verification.alignment_methods_never_panic.patch`
    ///
    /// No address and no alignment, zero included, makes `is_multiple_of`,
    /// `checked_next_multiple_of` or `checked_previous_multiple_of` panic, on any kind. Kani
    /// checks every division, remainder and subtraction on the way.
    #[kani::proof]
    #[kani::unwind(4)]
    fn alignment_methods_never_panic() {
        let value: u64 = kani::any();
        let alignment: u64 = kani::any();
        let _ = VirtualCpuAddress::new(value).is_multiple_of(alignment);
        let _ = VirtualDeviceAddress::new(value).is_multiple_of(alignment);
        let _ = PhysicalMemoryAddress::new(value).is_multiple_of(alignment);
        let _ = VirtualCpuAddress::new(value).checked_next_multiple_of(alignment);
        let _ = VirtualDeviceAddress::new(value).checked_next_multiple_of(alignment);
        let _ = PhysicalMemoryAddress::new(value).checked_next_multiple_of(alignment);
        let _ = VirtualCpuAddress::new(value).checked_previous_multiple_of(alignment);
        let _ = VirtualDeviceAddress::new(value).checked_previous_multiple_of(alignment);
        let _ = PhysicalMemoryAddress::new(value).checked_previous_multiple_of(alignment);
    }

    /// Falsification: replayable `falsifications/verification.alignment_methods_are_exact_for_powers_of_two.patch`
    ///
    /// The three alignment methods answer exactly, on every kind, for any address and any
    /// power-of-two alignment from 1 to 2^63: every page and block size.
    #[kani::proof]
    #[kani::unwind(4)]
    fn alignment_methods_are_exact_for_powers_of_two() {
        let value: u64 = kani::any();
        let exponent: u32 = kani::any();
        kani::assume(exponent < u64::BITS);
        check_alignment_methods(value, 1 << exponent);
    }

    /// Falsification: replayable `falsifications/verification.alignment_methods_are_exact_near_zero.patch`
    ///
    /// The three alignment methods answer exactly, on every kind, for every address below 256 and
    /// every alignment below 256, zero and the alignments that are no power of two included.
    #[kani::proof]
    #[kani::unwind(4)]
    fn alignment_methods_are_exact_near_zero() {
        let value: u8 = kani::any();
        let alignment: u8 = kani::any();
        check_alignment_methods(u64::from(value), u64::from(alignment));
    }

    /// Falsification: replayable `falsifications/verification.alignment_methods_are_exact_near_the_top.patch`
    ///
    /// The three alignment methods answer exactly, on every kind, for every address within 63 of
    /// `u64::MAX` and every alignment below 64, where the next multiple may not fit. The range is
    /// narrower than near zero because every bit of such an address is set, which slows the
    /// solver: 256 by 256 took more than four minutes, and 64 by 64 takes under one.
    #[kani::proof]
    #[kani::unwind(4)]
    fn alignment_methods_are_exact_near_the_top() {
        let distance: u8 = kani::any();
        let alignment: u8 = kani::any();
        kani::assume(distance < 64 && alignment < 64);
        check_alignment_methods(u64::MAX - u64::from(distance), u64::from(alignment));
    }

    /// **Marks the point a `#[kani::should_panic]` harness must never reach.** Kani counts every
    /// assertion as a panic, `kani::assert` included, so a should-panic harness that ended in one
    /// would pass even when the code under test returned. An unwinding failure is not a panic, so
    /// under `#[kani::unwind(1)]` reaching this loop fails the harness: the call above it returned
    /// for an input that had to be refused.
    #[allow(clippy::empty_loop)]
    fn panicking_call_never_returns() -> ! {
        loop {}
    }

    /// Falsification: replayable `falsifications/verification.strict_add_is_the_exact_sum.patch`
    ///
    /// `strict_add` answers the exact sum on every kind, for every address and byte count whose
    /// sum fits in a `u64`.
    #[kani::proof]
    #[kani::unwind(4)]
    fn strict_add_is_the_exact_sum() {
        let value: u64 = kani::any();
        let bytes: u64 = kani::any();
        kani::assume(value as u128 + bytes as u128 <= u64::MAX as u128);
        let sum = value as u128 + bytes as u128;
        assert_eq!(
            VirtualCpuAddress::new(value).strict_add(bytes).get(),
            sum as u64
        );
        assert_eq!(
            VirtualDeviceAddress::new(value).strict_add(bytes).get(),
            sum as u64
        );
        assert_eq!(
            PhysicalMemoryAddress::new(value).strict_add(bytes).get(),
            sum as u64
        );
    }

    /// Falsification: replayable `falsifications/verification.strict_add_panics_on_overflow.patch`
    ///
    /// `strict_add` panics on every kind, for every address and byte count whose sum passes
    /// `u64::MAX`.
    #[kani::proof]
    #[kani::should_panic]
    #[kani::unwind(1)]
    fn strict_add_panics_on_overflow() {
        let value: u64 = kani::any();
        let bytes: u64 = kani::any();
        kani::assume(value as u128 + bytes as u128 > u64::MAX as u128);
        match kani::any::<u8>() {
            0 => {
                let _ = VirtualCpuAddress::new(value).strict_add(bytes);
            }
            1 => {
                let _ = VirtualDeviceAddress::new(value).strict_add(bytes);
            }
            _ => {
                let _ = PhysicalMemoryAddress::new(value).strict_add(bytes);
            }
        }
        panicking_call_never_returns();
    }

    /// Falsification: replayable
    /// `falsifications/verification.checked_distance_from_is_the_exact_difference.patch`
    ///
    /// `checked_distance_from` answers the exact difference on every kind, for every pair of
    /// addresses, and `None` only when `other` is higher.
    #[kani::proof]
    #[kani::unwind(4)]
    fn checked_distance_from_is_the_exact_difference() {
        let value: u64 = kani::any();
        let other: u64 = kani::any();
        let answers = [
            VirtualCpuAddress::new(value).checked_distance_from(VirtualCpuAddress::new(other)),
            VirtualDeviceAddress::new(value)
                .checked_distance_from(VirtualDeviceAddress::new(other)),
            PhysicalMemoryAddress::new(value)
                .checked_distance_from(PhysicalMemoryAddress::new(other)),
        ];
        for answer in answers {
            match answer {
                Some(result) => {
                    assert!(other <= value);
                    assert!(result as u128 + other as u128 == value as u128);
                }
                None => assert!(other > value),
            }
        }
    }

    /// Falsification: replayable `falsifications/verification.compare_orders_as_the_value.patch`
    ///
    /// `compare` orders as `Ord::cmp` does on every kind, for every pair of addresses.
    #[kani::proof]
    #[kani::unwind(4)]
    fn compare_orders_as_the_value() {
        let value: u64 = kani::any();
        let other: u64 = kani::any();
        let expected = value.cmp(&other);
        assert_eq!(
            VirtualCpuAddress::new(value).compare(VirtualCpuAddress::new(other)),
            expected
        );
        assert_eq!(
            VirtualDeviceAddress::new(value).compare(VirtualDeviceAddress::new(other)),
            expected
        );
        assert_eq!(
            PhysicalMemoryAddress::new(value).compare(PhysicalMemoryAddress::new(other)),
            expected
        );
    }
}

#[cfg(test)]
mod tests;

/// Runs the README's examples as doc tests, so the README cannot drift from the code.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
