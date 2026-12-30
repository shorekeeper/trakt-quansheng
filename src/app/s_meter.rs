//! Estimated VHF/UHF signal strength from the cached BK4829 RSSI field.
//! The UV-K1 / UV-K5 V3 F4HWN reference uses integer RSSI divided by two minus 160 dBm, followed by a frequency-band correction. The correction values correspond to dBmCorrTable in App/misc.c and the band boundaries follow frequencyBandTable in App/frequencies.c. These are reference offsets, not individual calibration measurements of this receiver.
//! The nine-bit RSSI field has nominal half-decibel resolution. Odd raw values are truncated to the lower integer dBm before correction. Frequency is supplied in hertz, not ten-hertz synthesizer units.
//! IARU Region 1 uses S9 at -93 dBm above 30 MHz, with six decibels per S-unit. S1 therefore begins at -141 dBm. A reading below that threshold displays S0. Values above S9 retain whole-decibel excess through +40.
//! Nine ordinary segments represent S1..S9. Four additional segments represent complete ten-decibel intervals above S9. Values exceeding the upper scale display a greater-than marker beside the dBm limit.
//! The calculation is a presentation projection. It never reads REG_67, changes receiver gain, updates SQL, supplies carrier admission, or modifies the independent CW envelope. Fixed-gain CW observations do not use the automatic-gain conversion.
//! A missing observation displays dashes rather than an invented S0. No signal history, smoothing buffer, or additional framebuffer exists.

use crate::ui::{font::Size, widgets, Frame};

#[derive(Clone, Copy)]
struct Reading {
    dbm: i16,
    level: u8,
    excess: u8,
}

/// The seven ranges describe reference RSSI corrections. They are independent of the board's two physical LNA paths and TX allocation. The upper correction is extrapolated across the extended RX interval.
const fn correction(frequency: u32) -> i16 {
    match frequency {
        0..=107_999_999 => -15,
        108_000_000..=136_999_999 => -16,
        137_000_000..=173_999_999 => -10,
        174_000_000..=349_999_999 => -4,
        350_000_000..=399_999_999 => -7,
        400_000_000..=469_999_999 => -6,
        _ => -1,
    }
}

/// Arithmetic remains signed until the nonnegative excess is established. Threshold equality belongs to the higher S-unit. The raw reading is bounded before conversion to avoid narrowing arbitrary integer inputs.
#[inline(never)]
const fn convert(frequency: u32, raw: u32) -> Reading {
    let raw = if raw > 511 { 511 } else { raw };
    let dbm = (raw / 2) as i16 - 160 + correction(frequency);

    let level = if dbm >= -93 {
        9
    } else if dbm < -141 {
        0
    } else {
        ((dbm + 147) / 6) as u8
    };

    let excess = if dbm <= -93 {
        0
    } else if dbm >= -53 {
        40
    } else {
        (dbm + 93) as u8
    };

    Reading { dbm, level, excess }
}

impl Reading {
    /// A fixed five-cell label fits the compact CW and Dual Watch regions. A single-digit excess uses no leading zero.
    const fn label(self) -> [u8; 5] {
        let mut text = [b'S', b'0' + self.level, b' ', b' ', b' '];

        if self.excess != 0 {
            text[2] = b'+';

            if self.excess < 10 {
                text[3] = b'0' + self.excess;
            } else {
                text[3] = b'0' + self.excess / 10;
                text[4] = b'0' + self.excess % 10;
            }
        }

        text
    }

    const fn bars(self) -> u8 {
        self.level + self.excess / 10
    }
}

/// One compact five-cell indication without a second signal scale. The caller establishes receiver settling and profile identity.
#[inline(never)]
pub(super) fn compact(
    frame: &mut Frame,
    x: i16,
    y: i16,
    frequency: u32,
    raw: Option<u32>,
) {
    if let Some(raw) = raw {
        frame.text_size(x, y, &convert(frequency, raw).label(), Size::Small);
    } else {
        frame.text_size(x, y, b"--", Size::Small);
    }
}

/// Compose one six-pixel Home row. The five-cell designation occupies columns 2..21, the dBm field 22..55, and the segment scale 60..123. A larger gap before the first over-S9 segment separates the two scales. Empty segments retain a baseline; missing samples draw no baseline.
#[inline(never)]
pub(super) fn render(
    frame: &mut Frame,
    y: i16,
    frequency: u32,
    raw: Option<u32>,
) {
    let reading = match raw {
        Some(raw) => convert(frequency, raw),
        None => {
            frame.text_size(2, y, b"S--   ---DBM", Size::Small);
            return;
        }
    };

    frame.text_size(2, y, &reading.label(), Size::Small);

    let dbm = if reading.dbm > -53 {
        frame.text_size(22, y, b">", Size::Small);
        -53
    } else {
        reading.dbm
    };

    frame.text_size(26, y, b"-", Size::Small);
    widgets::number(frame, 30, y, (-dbm) as u32, Size::Small);
    frame.text_size(44, y, b"DBM", Size::Small);

    let bars = reading.bars();

    for index in 0..13u8 {
        let x = 60 + index as i16 * 5
            + if index >= 9 { 1 } else { 0 };

        if index < bars {
            frame.fill(x, y, 4, 5, true);
        } else {
            frame.fill(x, y + 4, 4, 1, true);
        }
    }
}

const fn expect(frequency: u32, dbm: i16, level: u8, excess: u8) {
    let raw = (dbm + 160 - correction(frequency)) as u32 * 2;
    let value = convert(frequency, raw);

    assert!(value.dbm == dbm);
    assert!(value.level == level);
    assert!(value.excess == excess);
    assert!(value.bars() == level + excess / 10);

    let odd = convert(frequency, raw + 1);
    assert!(odd.dbm == dbm);
    assert!(odd.level == level);
    assert!(odd.excess == excess);
}

const _: () = {
    assert!(core::mem::size_of::<Reading>() == 4);

    assert!(correction(50_000_000) == -15);
    assert!(correction(107_999_990) == -15);
    assert!(correction(108_000_000) == -16);
    assert!(correction(136_999_990) == -16);
    assert!(correction(137_000_000) == -10);
    assert!(correction(173_999_990) == -10);
    assert!(correction(174_000_000) == -4);
    assert!(correction(350_000_000) == -7);
    assert!(correction(400_000_000) == -6);
    assert!(correction(446_081_250) == -6);
    assert!(correction(470_000_000) == -1);
    assert!(correction(1_300_000_000) == -1);

    let frequencies = [
        50_000_000, 118_000_000, 145_500_000,
        220_000_000, 370_000_000, 433_500_000, 500_000_000,
    ];

    let mut band = 0;

    while band < frequencies.len() {
        let frequency = frequencies[band];

        expect(frequency, -142, 0, 0);

        let mut level = 1u8;

        while level <= 9 {
            let threshold = -147 + level as i16 * 6;
            expect(frequency, threshold, level, 0);
            expect(frequency, threshold - 1, level - 1, 0);
            level += 1;
        }

        expect(frequency, -92, 9, 1);
        expect(frequency, -84, 9, 9);
        expect(frequency, -83, 9, 10);
        expect(frequency, -73, 9, 20);
        expect(frequency, -63, 9, 30);
        expect(frequency, -53, 9, 40);
        expect(frequency, -52, 9, 40);

        let mut raw = 0;
        let mut previous = 0;

        while raw <= 511 {
            let reading = convert(frequency, raw);

            assert!(reading.level <= 9);
            assert!(reading.excess <= 40);
            assert!(reading.bars() <= 13);
            assert!(reading.bars() >= previous);

            previous = reading.bars();
            raw += 1;
        }

        band += 1;
    }

    // Explicit raw thresholds independently check the sign of each correction, not just conversion against its own inverse.
    assert!(convert(145_500_000, 154).dbm == -93);
    assert!(convert(433_500_000, 146).dbm == -93);
    assert!(convert(433_500_000, 145).level == 8);

    let strong = convert(433_500_000, 186);
    let label = strong.label();

    assert!(label[0] == b'S' && label[1] == b'9');
    assert!(label[2] == b'+');
    assert!(label[3] == b'2' && label[4] == b'0');

    assert!(60 + 12 * 5 + 1 + 4 <= 128);
};