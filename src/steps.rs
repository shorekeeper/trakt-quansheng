//! Tuning increments and their persistent representation.
//! Frequencies use integer hertz. The immutable catalog contains units of ten hertz, matching the synthesizer frequency word. A u16 covers the complete catalog through 500 kHz without floating-point arithmetic.
//! Persistent codes zero, one and two identify 12.5, 25 and 100 kHz. Code three is unassigned. Codes four through twenty-four select the remaining increments. Navigation positions are independent of these codes and follow ascending frequency order.
//! The low two code bits occupy tuning-word bits 27..28. The high three bits occupy route-word bits 29..31. Route decoding receives only its own low twenty-nine bits. A standalone route never accepts those extension bits. Historical profile contracts restrict the step codes independently of the current catalog.
//! CW uses a separate navigation position for each VFO. A zero persistent CW choice selects 100 Hz through XOR coding with its default position. Editing one modulation's increment does not alter the other increment.
//! The 8.33 kHz selection denotes thirds of 25 kHz. Each carrier is rounded independently to the nearest ten-hertz synthesizer position. It is not a repeated addition of 8330 Hz and does not implement aviation channel designator entry. The stored 8330 Hz value identifies this selection.
//! Ordinary increments preserve the current frequency's relative offset. Changing a selection never retunes the receiver. Manual and scan tuning share the same directional frequency calculation.

pub(crate) const COUNT: u32 = 24;
pub(crate) const CW_DEFAULT: u8 = 2;
pub(crate) const THIRD: u32 = 8_330;
pub(crate) const ROUTE_MASK: u32 = 0x1FFF_FFFF;

// The host channel codec reads this exact catalog instead of maintaining another mapping between persistent codes and frequency increments.
const UNITS: [u16; 25] = [
    1250, 2500, 10000, 0, 1, 5, 10, 25, 50, 100,
    125, 250, 500, 625, 833, 900, 1000, 1500, 2000,
    3000, 5000, 12500, 20000, 25000, 50000,
];

const ORDER: [u8; 24] = [
    4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    16, 0, 17, 18, 1, 19, 20, 2, 21, 22, 23, 24,
];

// Fixed five-cell labels avoid a pointer-length pair for every string. Menu, channel editing and Home use the same immutable display bytes.
const LABELS: [[u8; 5]; 24] = [
    *b"10HZ ", *b"50HZ ", *b"100HZ", *b"250HZ",
    *b"500HZ", *b"1K   ", *b"1.25K", *b"2.5K ",
    *b"5K   ", *b"6.25K", *b"8.33K", *b"9K   ",
    *b"10K  ", *b"12.5K", *b"15K  ", *b"20K  ",
    *b"25K  ", *b"30K  ", *b"50K  ", *b"100K ",
    *b"125K ", *b"200K ", *b"250K ", *b"500K ",
];

/// Invalid and reserved codes return zero. A zero tuning increment never belongs to an admitted profile.
pub(crate) const fn hz(code: u32) -> u32 {
    if code < UNITS.len() as u32 {
        UNITS[code as usize] as u32 * 10
    } else {
        0
    }
}

/// Resolve an ascending navigation position into a persistent code.
pub(crate) const fn code_at(selection: u32) -> u32 {
    if selection < COUNT {
        ORDER[selection as usize] as u32
    } else {
        3
    }
}

pub(crate) const fn at(selection: u32) -> u32 {
    hz(code_at(selection))
}

/// COUNT is an invalid navigation position. This search also handles malformed arbitrary u32 values without narrowing them to u16 first.
#[inline(never)]
pub(crate) const fn selection(step: u32) -> u32 {
    let mut index = 0;

    while index < COUNT {
        if at(index) == step {
            return index;
        }

        index += 1;
    }

    COUNT
}

pub(crate) const fn code(step: u32) -> u32 {
    code_at(selection(step))
}

pub(crate) const fn valid(step: u32) -> bool {
    selection(step) < COUNT
}

pub(crate) const fn legacy(step: u32) -> bool {
    matches!(step, 12_500 | 25_000 | 100_000)
}

pub(crate) const fn label(selection: u32) -> &'static [u8] {
    if selection < COUNT {
        &LABELS[selection as usize]
    } else {
        b"?"
    }
}

pub(crate) const fn name(step: u32) -> &'static [u8] {
    label(selection(step))
}

pub(crate) const fn next(step: u32) -> u32 {
    let index = selection(step);
    assert!(index < COUNT);

    at(if index + 1 == COUNT { 0 } else { index + 1 })
}

/// Preserve the default CW choice as an all-zero extension.
pub(crate) const fn cw_encode(selection: u8) -> u32 {
    assert!((selection as u32) < COUNT);
    (selection ^ CW_DEFAULT) as u32
}

pub(crate) const fn cw_decode(code: u32) -> Option<u8> {
    let index = code ^ CW_DEFAULT as u32;

    if index < COUNT {
        Some(index as u8)
    } else {
        None
    }
}

/// Recover a five-bit step code from its two independent profile fields.
pub(crate) const fn unpack(tune: u32, route: u32) -> u32 {
    ((tune >> 27) & 3) | ((route >> 27) & 28)
}

/// Return the largest third-channel index whose rounded carrier is not above the given frequency. The caller supplies an admitted RX frequency in the range 50..1300 MHz on a ten-hertz boundary.
pub(crate) const fn third_index(frequency: u32) -> u32 {
    ((frequency / 10) * 3 + 1) / 2500
}

/// Three consecutive indices span exactly 25000 Hz. The rounding term operates in ten-hertz units. The supported RX range keeps the numerator and final multiplication within u32.
pub(crate) const fn third_frequency(index: u32) -> u32 {
    ((index * 2500 + 1) / 3) * 10
}

/// Move one increment before applying the caller's inclusive band limits. On the third-channel raster an off-center input enters the next exact carrier in the selected direction. An exact carrier advances one slot.
#[inline(never)]
pub(crate) const fn shift(frequency: u32, step: u32, up: bool) -> u32 {
    if step == THIRD {
        let index = third_index(frequency);
        let below = third_frequency(index);

        if up {
            third_frequency(index + 1)
        } else if below == frequency {
            third_frequency(index - 1)
        } else {
            below
        }
    } else if up {
        frequency.saturating_add(step)
    } else {
        frequency.saturating_sub(step)
    }
}

const _: () = {
    assert!(UNITS.len() == 25);
    assert!(ORDER.len() == COUNT as usize);
    assert!(LABELS.len() == COUNT as usize);
    assert!(core::mem::size_of::<[u16; 25]>() == 50);
    assert!(core::mem::size_of::<[[u8; 5]; 24]>() == 120);

    assert!(hz(0) == 12_500);
    assert!(hz(1) == 25_000);
    assert!(hz(2) == 100_000);
    assert!(hz(3) == 0);
    assert!(hz(25) == 0);
    assert!(hz(u32::MAX) == 0);

    assert!(at(0) == 10);
    assert!(at(2) == 100);
    assert!(at(9) == 6_250);
    assert!(at(10) == THIRD);
    assert!(at(23) == 500_000);
    assert!(at(24) == 0);

    assert!(selection(0) == COUNT);
    assert!(selection(1) == COUNT);
    assert!(selection(u32::MAX) == COUNT);

    assert!(!valid(0));
    assert!(!valid(8_333));
    assert!(valid(6_250));
    assert!(valid(500_000));

    assert!(next(12_500) == 15_000);
    assert!(next(500_000) == 10);

    assert!(cw_encode(CW_DEFAULT) == 0);
    assert!(matches!(cw_decode(0), Some(CW_DEFAULT)));
    assert!(cw_decode(31).is_none());

    let mut index = 0;
    while index < COUNT {
        let step = at(index);
        let packed = code(step);

        assert!(step != 0 && step % 10 == 0);
        assert!(selection(step) == index);
        assert!(hz(packed) == step);
        assert!(packed < 25 && packed != 3);
        assert!(legacy(step) == (packed < 3));
        assert!(!label(index).is_empty());
        assert!(!name(step).is_empty());

        let first = (packed & 3) << 27;
        let second = (packed & 28) << 27;
        assert!(unpack(first, second) == packed);
        assert!(second & ROUTE_MASK == 0);

        let encoded = cw_encode(index as u8);
        assert!(matches!(
            cw_decode(encoded), Some(value) if value as u32 == index,
        ));

        if index > 0 {
            assert!(at(index - 1) < step);
        }

        index += 1;
    }

    assert!(shift(446_000_000, 6_250, true) == 446_006_250);
    assert!(shift(446_006_250, 12_500, true) == 446_018_750);
    assert!(shift(446_018_750, 12_500, false) == 446_006_250);

    assert!(shift(118_000_000, THIRD, true) == 118_008_330);
    assert!(shift(118_008_330, THIRD, true) == 118_016_670);
    assert!(shift(118_016_670, THIRD, true) == 118_025_000);
    assert!(shift(118_025_000, THIRD, false) == 118_016_670);
    assert!(shift(118_016_670, THIRD, false) == 118_008_330);
    assert!(shift(118_008_330, THIRD, false) == 118_000_000);

    assert!(shift(118_009_000, THIRD, true) == 118_016_670);
    assert!(shift(118_009_000, THIRD, false) == 118_008_330);

    let mut frequency = 118_000_000;
    index = 0;

    while index < 1200 {
        let next = shift(frequency, THIRD, true);
        assert!(shift(next, THIRD, false) == frequency);
        assert!(next % 10 == 0);
        assert!(next - frequency == 8330 || next - frequency == 8340);
        frequency = next;
        index += 1;
    }

    assert!(frequency == 128_000_000);

    let highest = third_index(1_300_000_000);
    assert!(third_frequency(highest) == 1_300_000_000);
};