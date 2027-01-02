extern crate std;

use super::*;
use std::collections::hash_map::DefaultHasher;
use std::format;
use std::hash::{Hash, Hasher};

/// The values each test runs every method on: zero, one, the edges of the address space and of a
/// page, and two ordinary addresses.
const VALUES: [u64; 9] = [
    0,
    1,
    4095,
    4096,
    4097,
    0x8020_1234,
    u64::MAX - 4096,
    u64::MAX - 1,
    u64::MAX,
];

/// The alignments each test uses: zero, one, a page, a large page, an alignment that is no power
/// of two, and the largest.
const ALIGNMENTS: [u64; 7] = [0, 1, 2, 4096, 0x20_0000, 3000, u64::MAX];

/// The methods of one kind, as answers over bare `u64` values, so that one table of
/// expectations checks all three kinds.
struct Kind {
    round_trip: fn(u64) -> u64,
    checked_add: fn(u64, u64) -> Option<u64>,
    checked_sub: fn(u64, u64) -> Option<u64>,
    is_multiple_of: fn(u64, u64) -> bool,
    checked_next_multiple_of: fn(u64, u64) -> Option<u64>,
    checked_previous_multiple_of: fn(u64, u64) -> Option<u64>,
    strict_add: fn(u64, u64) -> u64,
    checked_distance_from: fn(u64, u64) -> Option<u64>,
    compare: fn(u64, u64) -> core::cmp::Ordering,
}

const CPU: Kind = Kind {
    round_trip: |value| VirtualCpuAddress::new(value).get(),
    checked_add: |value, bytes| {
        VirtualCpuAddress::new(value)
            .checked_add(bytes)
            .map(VirtualCpuAddress::get)
    },
    checked_sub: |value, bytes| {
        VirtualCpuAddress::new(value)
            .checked_sub(bytes)
            .map(VirtualCpuAddress::get)
    },
    is_multiple_of: |value, alignment| VirtualCpuAddress::new(value).is_multiple_of(alignment),
    checked_next_multiple_of: |value, alignment| {
        VirtualCpuAddress::new(value)
            .checked_next_multiple_of(alignment)
            .map(VirtualCpuAddress::get)
    },
    checked_previous_multiple_of: |value, alignment| {
        VirtualCpuAddress::new(value)
            .checked_previous_multiple_of(alignment)
            .map(VirtualCpuAddress::get)
    },
    strict_add: |value, bytes| VirtualCpuAddress::new(value).strict_add(bytes).get(),
    checked_distance_from: |value, other| {
        VirtualCpuAddress::new(value).checked_distance_from(VirtualCpuAddress::new(other))
    },
    compare: |value, other| VirtualCpuAddress::new(value).compare(VirtualCpuAddress::new(other)),
};

const DEVICE: Kind = Kind {
    round_trip: |value| VirtualDeviceAddress::new(value).get(),
    checked_add: |value, bytes| {
        VirtualDeviceAddress::new(value)
            .checked_add(bytes)
            .map(VirtualDeviceAddress::get)
    },
    checked_sub: |value, bytes| {
        VirtualDeviceAddress::new(value)
            .checked_sub(bytes)
            .map(VirtualDeviceAddress::get)
    },
    is_multiple_of: |value, alignment| VirtualDeviceAddress::new(value).is_multiple_of(alignment),
    checked_next_multiple_of: |value, alignment| {
        VirtualDeviceAddress::new(value)
            .checked_next_multiple_of(alignment)
            .map(VirtualDeviceAddress::get)
    },
    checked_previous_multiple_of: |value, alignment| {
        VirtualDeviceAddress::new(value)
            .checked_previous_multiple_of(alignment)
            .map(VirtualDeviceAddress::get)
    },
    strict_add: |value, bytes| VirtualDeviceAddress::new(value).strict_add(bytes).get(),
    checked_distance_from: |value, other| {
        VirtualDeviceAddress::new(value).checked_distance_from(VirtualDeviceAddress::new(other))
    },
    compare: |value, other| {
        VirtualDeviceAddress::new(value).compare(VirtualDeviceAddress::new(other))
    },
};

const PHYSICAL: Kind = Kind {
    round_trip: |value| PhysicalMemoryAddress::new(value).get(),
    checked_add: |value, bytes| {
        PhysicalMemoryAddress::new(value)
            .checked_add(bytes)
            .map(PhysicalMemoryAddress::get)
    },
    checked_sub: |value, bytes| {
        PhysicalMemoryAddress::new(value)
            .checked_sub(bytes)
            .map(PhysicalMemoryAddress::get)
    },
    is_multiple_of: |value, alignment| PhysicalMemoryAddress::new(value).is_multiple_of(alignment),
    checked_next_multiple_of: |value, alignment| {
        PhysicalMemoryAddress::new(value)
            .checked_next_multiple_of(alignment)
            .map(PhysicalMemoryAddress::get)
    },
    checked_previous_multiple_of: |value, alignment| {
        PhysicalMemoryAddress::new(value)
            .checked_previous_multiple_of(alignment)
            .map(PhysicalMemoryAddress::get)
    },
    strict_add: |value, bytes| PhysicalMemoryAddress::new(value).strict_add(bytes).get(),
    checked_distance_from: |value, other| {
        PhysicalMemoryAddress::new(value).checked_distance_from(PhysicalMemoryAddress::new(other))
    },
    compare: |value, other| {
        PhysicalMemoryAddress::new(value).compare(PhysicalMemoryAddress::new(other))
    },
};

const KINDS: [Kind; 3] = [CPU, DEVICE, PHYSICAL];

/// The exact sum in `u128`, or `None` past `u64::MAX`: the specification `checked_add` meets.
fn exact_sum(value: u64, bytes: u64) -> Option<u64> {
    u64::try_from(value as u128 + bytes as u128).ok()
}

/// The exact difference in `i128`, or `None` below zero: the specification `checked_sub` meets.
fn exact_difference(value: u64, bytes: u64) -> Option<u64> {
    u64::try_from(value as i128 - bytes as i128).ok()
}

#[test]
fn new_and_get_hand_back_the_value_unchanged() {
    for kind in &KINDS {
        for value in VALUES {
            assert_eq!((kind.round_trip)(value), value);
        }
    }
}

#[test]
fn checked_add_is_the_exact_sum_or_none() {
    for kind in &KINDS {
        for value in VALUES {
            for bytes in VALUES {
                assert_eq!(
                    (kind.checked_add)(value, bytes),
                    exact_sum(value, bytes),
                    "{value:#x} + {bytes:#x}"
                );
            }
        }
        assert_eq!((kind.checked_add)(u64::MAX - 1, 1), Some(u64::MAX));
        assert_eq!((kind.checked_add)(u64::MAX, 1), None);
        assert_eq!((kind.checked_add)(1, u64::MAX), None);
        assert_eq!((kind.checked_add)(u64::MAX, 0), Some(u64::MAX));
    }
}

#[test]
fn checked_sub_is_the_exact_difference_or_none() {
    for kind in &KINDS {
        for value in VALUES {
            for bytes in VALUES {
                assert_eq!(
                    (kind.checked_sub)(value, bytes),
                    exact_difference(value, bytes),
                    "{value:#x} - {bytes:#x}"
                );
            }
        }
        assert_eq!((kind.checked_sub)(1, 1), Some(0));
        assert_eq!((kind.checked_sub)(0, 1), None);
        assert_eq!((kind.checked_sub)(u64::MAX, u64::MAX), Some(0));
        assert_eq!((kind.checked_sub)(u64::MAX - 1, u64::MAX), None);
    }
}

#[test]
fn strict_add_is_the_exact_sum_when_it_fits() {
    for kind in &KINDS {
        for value in VALUES {
            for bytes in VALUES {
                if let Some(expected) = exact_sum(value, bytes) {
                    assert_eq!(
                        (kind.strict_add)(value, bytes),
                        expected,
                        "{value:#x} + {bytes:#x}"
                    );
                }
            }
        }
        assert_eq!((kind.strict_add)(u64::MAX - 1, 1), u64::MAX);
        assert_eq!((kind.strict_add)(u64::MAX, 0), u64::MAX);
        assert_eq!((kind.strict_add)(0, 0), 0);
    }
}

#[test]
#[should_panic(expected = "attempt to add with overflow")]
fn strict_add_panics_for_virtual_cpu_address() {
    VirtualCpuAddress::new(u64::MAX).strict_add(1);
}

#[test]
#[should_panic(expected = "attempt to add with overflow")]
fn strict_add_panics_for_virtual_device_address() {
    VirtualDeviceAddress::new(u64::MAX - 1).strict_add(2);
}

#[test]
#[should_panic(expected = "attempt to add with overflow")]
fn strict_add_panics_for_physical_memory_address() {
    PhysicalMemoryAddress::new(1).strict_add(u64::MAX);
}

#[test]
fn checked_distance_from_is_the_exact_difference_or_none() {
    for kind in &KINDS {
        for value in VALUES {
            for other in VALUES {
                assert_eq!(
                    (kind.checked_distance_from)(value, other),
                    value.checked_sub(other),
                    "{value:#x} from {other:#x}"
                );
            }
        }
        assert_eq!((kind.checked_distance_from)(0x2000, 0x1000), Some(0x1000));
        assert_eq!((kind.checked_distance_from)(0x1000, 0x2000), None);
        assert_eq!((kind.checked_distance_from)(0x1000, 0x1000), Some(0));
        assert_eq!((kind.checked_distance_from)(u64::MAX, 0), Some(u64::MAX));
        assert_eq!((kind.checked_distance_from)(0, u64::MAX), None);
    }
}

#[test]
fn compare_orders_as_the_value() {
    use core::cmp::Ordering;
    for kind in &KINDS {
        for value in VALUES {
            for other in VALUES {
                let answer = (kind.compare)(value, other);
                let expected = if value < other {
                    Ordering::Less
                } else if value > other {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                };
                assert_eq!(answer, expected, "{value:#x} {other:#x}");
                assert_eq!(answer, value.cmp(&other), "{value:#x} {other:#x}");
                assert_eq!(answer == Ordering::Less, value < other);
                assert_eq!(answer == Ordering::Greater, value > other);
                assert_eq!(answer == Ordering::Equal, value == other);
            }
        }
    }
}

#[test]
fn is_multiple_of_matches_the_standard_library() {
    for kind in &KINDS {
        for value in VALUES {
            for alignment in ALIGNMENTS {
                let expected = if alignment == 0 {
                    value == 0
                } else {
                    value % alignment == 0
                };
                assert_eq!(
                    (kind.is_multiple_of)(value, alignment),
                    expected,
                    "{value:#x} {alignment:#x}"
                );
            }
        }
        assert!((kind.is_multiple_of)(0, 0));
        assert!(!(kind.is_multiple_of)(1, 0));
        assert!((kind.is_multiple_of)(0, 4096));
        assert!((kind.is_multiple_of)(u64::MAX, u64::MAX));
        assert!((kind.is_multiple_of)(u64::MAX, 1));
        assert!(!(kind.is_multiple_of)(4097, 4096));
        assert!((kind.is_multiple_of)(6000, 3000));
    }
}

#[test]
fn checked_next_multiple_of_matches_the_standard_library() {
    for kind in &KINDS {
        for value in VALUES {
            for alignment in ALIGNMENTS {
                assert_eq!(
                    (kind.checked_next_multiple_of)(value, alignment),
                    value.checked_next_multiple_of(alignment),
                    "{value:#x} {alignment:#x}"
                );
            }
        }
        assert_eq!((kind.checked_next_multiple_of)(4097, 4096), Some(8192));
        assert_eq!((kind.checked_next_multiple_of)(4096, 4096), Some(4096));
        assert_eq!((kind.checked_next_multiple_of)(0, 4096), Some(0));
        assert_eq!((kind.checked_next_multiple_of)(1, 3000), Some(3000));
        assert_eq!((kind.checked_next_multiple_of)(5, 0), None);
        assert_eq!((kind.checked_next_multiple_of)(u64::MAX, 4096), None);
        assert_eq!(
            (kind.checked_next_multiple_of)(u64::MAX - 4095, 4096),
            Some(u64::MAX - 4095)
        );
        assert_eq!((kind.checked_next_multiple_of)(u64::MAX - 4094, 4096), None);
        assert_eq!(
            (kind.checked_next_multiple_of)(u64::MAX, u64::MAX),
            Some(u64::MAX)
        );
        assert_eq!((kind.checked_next_multiple_of)(u64::MAX, 1), Some(u64::MAX));
    }
}

#[test]
fn checked_previous_multiple_of_rounds_down() {
    for kind in &KINDS {
        for value in VALUES {
            for alignment in ALIGNMENTS {
                let expected = value.checked_div(alignment).map(|count| count * alignment);
                assert_eq!(
                    (kind.checked_previous_multiple_of)(value, alignment),
                    expected,
                    "{value:#x} {alignment:#x}"
                );
            }
        }
        assert_eq!((kind.checked_previous_multiple_of)(4097, 4096), Some(4096));
        assert_eq!((kind.checked_previous_multiple_of)(4095, 4096), Some(0));
        assert_eq!((kind.checked_previous_multiple_of)(8192, 4096), Some(8192));
        assert_eq!((kind.checked_previous_multiple_of)(5999, 3000), Some(3000));
        assert_eq!((kind.checked_previous_multiple_of)(5, 0), None);
        assert_eq!((kind.checked_previous_multiple_of)(0, 0), None);
        assert_eq!(
            (kind.checked_previous_multiple_of)(u64::MAX, 4096),
            Some(u64::MAX - 4095)
        );
        assert_eq!(
            (kind.checked_previous_multiple_of)(u64::MAX - 1, u64::MAX),
            Some(0)
        );
        assert_eq!(
            (kind.checked_previous_multiple_of)(u64::MAX, u64::MAX),
            Some(u64::MAX)
        );
        assert_eq!(
            (kind.checked_previous_multiple_of)(u64::MAX, 1),
            Some(u64::MAX)
        );
    }
}

/// A fixed sequence of 64-bit numbers (xorshift64), so a test can sweep the whole range of
/// addresses and alignments the proofs do not cover, and fail the same way on every run.
fn sweep(count: usize) -> impl Iterator<Item = u64> {
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    (0..count).map(move |_| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    })
}

/// The alignment methods against `u128` arithmetic for 64-bit addresses and alignments of every
/// width, outside the ranges the proofs cover: the alignment is shifted right by a varying amount,
/// so wide, middling and narrow ones all occur.
#[test]
fn alignment_methods_are_exact_across_the_whole_range() {
    let values: std::vec::Vec<u64> = sweep(400).collect();
    let alignments: std::vec::Vec<u64> = sweep(1200)
        .skip(400)
        .enumerate()
        .map(|(index, number)| number >> (index % 64))
        .collect();
    for kind in &KINDS {
        for (index, &value) in values.iter().enumerate() {
            for &alignment in &alignments[index..index + 400] {
                let expected_previous = value.checked_div(alignment).map(|count| count * alignment);
                assert_eq!(
                    (kind.checked_previous_multiple_of)(value, alignment),
                    expected_previous,
                    "{value:#x} {alignment:#x}"
                );
                let expected_next = expected_previous.and_then(|below| {
                    if below == value {
                        Some(value)
                    } else {
                        below.checked_add(alignment)
                    }
                });
                assert_eq!(
                    (kind.checked_next_multiple_of)(value, alignment),
                    expected_next,
                    "{value:#x} {alignment:#x}"
                );
                assert_eq!(
                    (kind.is_multiple_of)(value, alignment),
                    expected_previous.map_or(value == 0, |below| below == value),
                    "{value:#x} {alignment:#x}"
                );
            }
        }
    }
}

#[test]
fn debug_prints_hexadecimal() {
    assert_eq!(
        format!("{:?}", VirtualCpuAddress::new(0x4000_1000)),
        "VirtualCpuAddress(0x40001000)"
    );
    assert_eq!(
        format!("{:?}", VirtualDeviceAddress::new(0)),
        "VirtualDeviceAddress(0x0)"
    );
    assert_eq!(
        format!("{:?}", PhysicalMemoryAddress::new(u64::MAX)),
        "PhysicalMemoryAddress(0xffffffffffffffff)"
    );
    assert_eq!(
        format!("{:?}", Some(PhysicalMemoryAddress::new(0x8020_0000))),
        "Some(PhysicalMemoryAddress(0x80200000))"
    );
}

#[test]
fn lower_hex_prints_the_value() {
    fn assert_lower_hex<T: core::fmt::LowerHex>(address: T, value: u64) {
        assert_eq!(format!("{:x}", address), format!("{value:x}"));
        assert_eq!(format!("{:#x}", address), format!("{value:#x}"));
        assert_eq!(format!("{:016x}", address), format!("{value:016x}"));
        assert_eq!(format!("{:>18x}", address), format!("{:>18x}", value));
    }
    for value in VALUES {
        assert_lower_hex(VirtualCpuAddress::new(value), value);
        assert_lower_hex(VirtualDeviceAddress::new(value), value);
        assert_lower_hex(PhysicalMemoryAddress::new(value), value);
    }
    let address = PhysicalMemoryAddress::new(0x8020_0000);
    assert_eq!(format!("{:x}", address), "80200000");
    assert_eq!(format!("{:#x}", address), "0x80200000");
    assert_eq!(format!("{:016x}", address), "0000000080200000");
}

#[test]
fn equality_and_order_follow_the_value() {
    let low = PhysicalMemoryAddress::new(0x1000);
    let high = PhysicalMemoryAddress::new(0x2000);
    assert!(low < high);
    assert_eq!(low.max(high), high);
    assert_eq!(low, PhysicalMemoryAddress::new(0x1000));
    assert_ne!(low, high);
    let copy = low;
    assert_eq!(copy.clone(), low);
    assert!(VirtualCpuAddress::new(0) < VirtualCpuAddress::new(u64::MAX));
    assert!(VirtualDeviceAddress::new(7) > VirtualDeviceAddress::new(6));
}

/// The hash of `item` under the standard library's default hasher.
fn hash_of<T: Hash>(item: T) -> u64 {
    let mut hasher = DefaultHasher::new();
    item.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn hash_is_the_hash_of_the_value() {
    for value in VALUES {
        assert_eq!(hash_of(VirtualCpuAddress::new(value)), hash_of(value));
        assert_eq!(hash_of(VirtualDeviceAddress::new(value)), hash_of(value));
        assert_eq!(hash_of(PhysicalMemoryAddress::new(value)), hash_of(value));
    }
}

#[test]
fn each_kind_is_the_size_and_alignment_of_a_u64() {
    use core::mem::{align_of, size_of};
    assert_eq!(size_of::<VirtualCpuAddress>(), size_of::<u64>());
    assert_eq!(size_of::<VirtualDeviceAddress>(), size_of::<u64>());
    assert_eq!(size_of::<PhysicalMemoryAddress>(), size_of::<u64>());
    assert_eq!(align_of::<VirtualCpuAddress>(), align_of::<u64>());
    assert_eq!(align_of::<VirtualDeviceAddress>(), align_of::<u64>());
    assert_eq!(align_of::<PhysicalMemoryAddress>(), align_of::<u64>());
}

#[test]
fn the_methods_work_in_a_constant() {
    const PAGE: PhysicalMemoryAddress = PhysicalMemoryAddress::new(0x8020_0000);
    const NEXT: Option<PhysicalMemoryAddress> = PAGE.checked_add(4096);
    const ROUNDED: Option<VirtualCpuAddress> =
        VirtualCpuAddress::new(0x1234).checked_previous_multiple_of(0x1000);
    const ALIGNED: bool = VirtualDeviceAddress::new(0x2000).is_multiple_of(0x1000);
    const STRICT: PhysicalMemoryAddress = PAGE.strict_add(4096);
    const DISTANCE: Option<u64> =
        PhysicalMemoryAddress::new(0x8020_1000).checked_distance_from(PAGE);
    const ORDER: core::cmp::Ordering = PAGE.compare(PhysicalMemoryAddress::new(0x8020_1000));
    const BEFORE: bool = ORDER.is_lt();
    const SAME: bool = PAGE.compare(PAGE).is_eq();
    assert_eq!(NEXT, Some(PhysicalMemoryAddress::new(0x8020_1000)));
    assert_eq!(ROUNDED, Some(VirtualCpuAddress::new(0x1000)));
    const { assert!(ALIGNED) };
    assert_eq!(STRICT, PhysicalMemoryAddress::new(0x8020_1000));
    assert_eq!(DISTANCE, Some(4096));
    const { assert!(BEFORE) };
    const { assert!(SAME) };
}
