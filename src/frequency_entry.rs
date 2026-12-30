//! Exact decimal frequency entry on the ten-hertz synthesizer grid.
//! A normal field contains three MHz digits and five fractional digits. A wide field contains four MHz digits and the same five fractional digits. Leading zeroes are significant for field positioning.
//! The complete field is accepted automatically. Menu may explicitly accept a shorter field once all three integer-kHz digits are present. Missing fractional positions are zero-filled, never rounded.
//! Normal field examples: 446081   with Menu selects 446081000 Hz. 4460812  with Menu selects 446081200 Hz. 44608125 selects 446081250 Hz automatically.
//! Input precision is independent of the selected tuning increment. Entering a frequency does not quantize it onto a tuning grid, change modulation, replace a route, or establish transmission permission.
//! The largest nine-digit candidate fits u32 before conversion. Checked multiplication rejects values that cannot be represented in hertz. The caller independently validates its receive or transmit interval.
//! Preview contains ten ASCII cells including the decimal point. Normal fields leave the final cell blank. A Large field occupies 120 pixels and fits the 128-pixel framebuffer at horizontal origin four.

pub(crate) const fn count(wide: bool) -> usize {
    if wide { 9 } else { 8 }
}

pub(crate) const fn required(wide: bool) -> &'static [u8] {
    if wide {
        b"REFUSE: AT LEAST 7 DIGITS"
    } else {
        b"REFUSE: AT LEAST 6 DIGITS"
    }
}

pub(crate) const fn hint(wide: bool) -> &'static [u8] {
    if wide {
        b"7-9 DIGITS / MENU ACCEPT"
    } else {
        b"6-8 DIGITS / MENU ACCEPT"
    }
}

/// Convert a complete or explicitly confirmed decimal prefix to hertz. The remaining positions determine the scale, not the numeric magnitude.
#[inline(never)]
pub(crate) const fn hertz(
    value: u32, digits: usize, wide: bool,
) -> Option<u32> {
    let maximum = count(wide);

    if digits > maximum || digits < maximum - 2 {
        return None;
    }

    let scale = match maximum - digits {
        0 => 10,
        1 => 100,
        _ => 1000,
    };

    value.checked_mul(scale)
}

/// Display every entered digit, including the two positions below 1 kHz. Unfilled positions remain visible until explicit or automatic acceptance.
#[inline(never)]
pub(crate) const fn preview(
    mut value: u32, digits: usize, wide: bool,
) -> [u8; 10] {
    assert!(digits <= count(wide));

    let whole = if wide { 4 } else { 3 };
    let mut text = [b'-'; 10];

    text[whole] = b'.';

    if !wide {
        text[9] = b' ';
    }

    let mut index = digits;

    while index > 0 {
        index -= 1;

        let position = if index < whole {
            index
        } else {
            index + 1
        };

        text[position] = b'0' + (value % 10) as u8;
        value /= 10;
    }

    text
}

const fn expect_preview(
    value: u32, digits: usize, wide: bool, expected: &[u8; 10],
) {
    let actual = preview(value, digits, wide);
    let mut index = 0;

    while index < actual.len() {
        assert!(actual[index] == expected[index]);
        index += 1;
    }
}

const _: () = {
    assert!(count(false) == 8);
    assert!(count(true) == 9);

    assert!(hertz(44608, 5, false).is_none());
    assert!(hertz(446081, 6, true).is_none());
    assert!(hertz(446081250, 9, false).is_none());

    assert!(matches!(hertz(446081, 6, false), Some(446_081_000)));
    assert!(matches!(hertz(4460812, 7, false), Some(446_081_200)));
    assert!(matches!(hertz(44608125, 8, false), Some(446_081_250)));

    assert!(matches!(hertz(5000000, 8, false), Some(50_000_000)));
    assert!(matches!(hertz(14550000, 8, false), Some(145_500_000)));
    assert!(matches!(hertz(43307500, 8, false), Some(433_075_000)));
    assert!(matches!(hertz(11800833, 8, false), Some(118_008_330)));
    assert!(matches!(hertz(11801667, 8, false), Some(118_016_670)));

    assert!(matches!(hertz(1000000, 7, true), Some(1_000_000_000)));
    assert!(matches!(hertz(130000000, 9, true), Some(1_300_000_000)));

    assert!(hertz(999999999, 9, true).is_none());
    assert!(hertz(u32::MAX, 8, false).is_none());

    expect_preview(0, 0, false, b"---.----- ");
    expect_preview(446081, 6, false, b"446.081-- ");
    expect_preview(4460812, 7, false, b"446.0812- ");
    expect_preview(44608125, 8, false, b"446.08125 ");
    expect_preview(5000000, 8, false, b"050.00000 ");
    expect_preview(130000000, 9, true, b"1300.00000");

    // Independent decimal input vectors for all analog PMR446 centers. Each result is compared against the corresponding integer-Hz grid.
    let inputs = [
        44600625, 44601875, 44603125, 44604375,
        44605625, 44606875, 44608125, 44609375,
        44610625, 44611875, 44613125, 44614375,
        44615625, 44616875, 44618125, 44619375,
    ];

    let mut index = 0;

    while index < inputs.len() {
        let expected = 446_006_250 + index as u32 * 12_500;

        assert!(matches!(
            hertz(inputs[index], 8, false),
            Some(value) if value == expected,
        ));

        index += 1;
    }

    assert!(4 + 10 * 12 <= 128);
};