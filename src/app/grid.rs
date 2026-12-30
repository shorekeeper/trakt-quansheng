//! Exact channel-grid identification from nominal integer hertz.
//! PMR446 uses sixteen analog centers beginning at 446006250 Hz with 12500 Hz spacing. LPD433 uses sixty-nine centers beginning at 433075000 Hz with 25000 Hz spacing. Both number their first channel one.
//! Amateur designators follow the IARU Region 1 VHF Handbook channel designation system. V00 starts at 145000000 Hz and U000 at 430000000 Hz. Both increment every 12500 Hz. The R prefix identifies an output segment, not a detected repeater, a selected offset, or an active transmission.
//! The 145 MHz projection covers V00 through V64. RV46 through RV63 identify the repeater-output segment. UHF projection is restricted to the explicitly selected FM channel segments rather than assigning a channel number to every frequency between 430 and 440 MHz.
//! LPD takes display precedence where its centers overlap UHF amateur channels. Frequency alone cannot determine the operator's service. A separate amateur lookup preserves the overlapping designation.
//! Every lookup requires an exact center. An adjacent ten-hertz position is not rounded to a channel. The selected tuning increment, modulation, receiver pitch, signal strength, and squelch have no role in recognition.
//! UI callers supply the nominal displayed frequency. CW receiver offsets and temporary synthesizer destinations are deliberately excluded. Classification owns no mutable storage and performs no peripheral access.

pub(super) const PMR_FIRST: u32 = 446_006_250;
pub(super) const PMR_STEP: u32 = 12_500;
pub(super) const PMR_COUNT: u32 = 16;

const LPD_FIRST: u32 = 433_075_000;
const LPD_STEP: u32 = 25_000;
const LPD_COUNT: u32 = 69;

const V_BASE: u32 = 145_000_000;
const U_BASE: u32 = 430_000_000;
const HAM_STEP: u32 = 12_500;

/// Return a zero-based position only for an exact center inside the grid. Subtraction follows the lower-bound check. No frequency addition or channel-count multiplication is needed to reject an excessive input.
const fn position(
    frequency: u32, first: u32, spacing: u32, count: u32,
) -> Option<u32> {
    if frequency < first {
        return None;
    }

    let delta = frequency - first;
    let index = delta / spacing;

    if index < count && index * spacing == delta {
        Some(index)
    } else {
        None
    }
}

/// One-based analog PMR446 channel number. This helper does not admit TX.
#[inline(never)]
pub(crate) const fn pmr(frequency: u32) -> Option<u8> {
    match position(frequency, PMR_FIRST, PMR_STEP, PMR_COUNT) {
        Some(index) => Some(index as u8 + 1),
        None => None,
    }
}

/// One-based LPD433 channel number, independent of amateur allocation.
#[inline(never)]
pub(crate) const fn lpd(frequency: u32) -> Option<u8> {
    match position(frequency, LPD_FIRST, LPD_STEP, LPD_COUNT) {
        Some(index) => Some(index as u8 + 1),
        None => None,
    }
}

const fn two(value: u8) -> [u8; 2] {
    [
        b'0' + value / 10,
        b'0' + value % 10,
    ]
}

/// Five opaque Small cells. Trailing spaces retain fixed geometry for shorter VHF and UHF labels without a string table or temporary formatter.
#[inline(never)]
pub(super) const fn amateur(frequency: u32) -> Option<[u8; 5]> {
    if frequency >= V_BASE && frequency <= 145_800_000 {
        let index = match position(frequency, V_BASE, HAM_STEP, 65) {
            Some(index) => index as u8,
            None => return None,
        };
        let digits = two(index);

        return Some(if index >= 46 && index <= 63 {
            [b'R', b'V', digits[0], digits[1], b' ']
        } else {
            [b'V', digits[0], digits[1], b' ', b' ']
        });
    }

    let repeater = match frequency {
        430_025_000..=430_375_000 => true,
        433_400_000..=433_575_000 => false,
        434_600_000..=434_987_500 => true,
        438_650_000..=439_425_000 => true,
        _ => return None,
    };

    let index = match position(frequency, U_BASE, HAM_STEP, 800) {
        Some(index) => index,
        None => return None,
    };

    let hundreds = b'0' + (index / 100) as u8;
    let digits = two((index % 100) as u8);

    Some(if repeater {
        [b'R', b'U', hundreds, digits[0], digits[1]]
    } else {
        [b'U', hundreds, digits[0], digits[1], b' ']
    })
}

/// Preferred display label. The fixed result contains no pointer into another owner's state and can be consumed immediately by Frame.
#[inline(never)]
pub(super) const fn label(frequency: u32) -> Option<[u8; 5]> {
    if let Some(channel) = pmr(frequency) {
        let digits = two(channel);
        return Some([b'P', b'M', b'R', digits[0], digits[1]]);
    }

    if let Some(channel) = lpd(frequency) {
        let digits = two(channel);
        return Some([b'L', b'P', b'D', digits[0], digits[1]]);
    }

    amateur(frequency)
}

const fn expect(frequency: u32, expected: &[u8; 5]) {
    let actual = match label(frequency) {
        Some(value) => value,
        None => panic!("expected channel label missing"),
    };

    let mut index = 0;
    while index < 5 {
        assert!(actual[index] == expected[index]);
        index += 1;
    }
}

const _: () = {
    expect(145_000_000, b"V00  ");
    expect(145_200_000, b"V16  ");
    expect(145_500_000, b"V40  ");
    expect(145_562_500, b"V45  ");
    expect(145_575_000, b"RV46 ");
    expect(145_600_000, b"RV48 ");
    expect(145_700_000, b"RV56 ");
    expect(145_787_500, b"RV63 ");
    expect(145_800_000, b"V64  ");

    expect(430_025_000, b"RU002");
    expect(433_512_500, b"U281 ");
    expect(438_650_000, b"RU692");

    expect(433_075_000, b"LPD01");
    expect(433_500_000, b"LPD18");
    expect(434_775_000, b"LPD69");

    expect(446_006_250, b"PMR01");
    expect(446_093_750, b"PMR08");
    expect(446_106_250, b"PMR09");
    expect(446_193_750, b"PMR16");

    let overlapping = match amateur(433_500_000) {
        Some(value) => value,
        None => panic!("overlapping amateur channel missing"),
    };
    assert!(overlapping[0] == b'U');
    assert!(overlapping[1] == b'2');
    assert!(overlapping[2] == b'8');
    assert!(overlapping[3] == b'0');

    assert!(label(0).is_none());
    assert!(label(u32::MAX).is_none());
    assert!(label(144_800_000).is_none());
    assert!(label(145_500_010).is_none());
    assert!(label(145_499_990).is_none());
    assert!(label(145_812_500).is_none());
    assert!(label(432_200_000).is_none());
    assert!(label(446_000_000).is_none());
    assert!(label(446_012_500).is_none());
    assert!(label(446_100_000).is_none());
    assert!(label(446_200_000).is_none());

    let mut index = 0;
    while index < PMR_COUNT {
        let frequency = PMR_FIRST + index * PMR_STEP;
        assert!(matches!(pmr(frequency), Some(n) if n as u32 == index + 1));
        assert!(pmr(frequency - 10).is_none());
        assert!(pmr(frequency + 10).is_none());
        assert!(pmr(frequency + 6_250).is_none());
        index += 1;
    }

    index = 0;
    while index < LPD_COUNT {
        let frequency = LPD_FIRST + index * LPD_STEP;
        assert!(matches!(lpd(frequency), Some(n) if n as u32 == index + 1));
        assert!(lpd(frequency - 10).is_none());
        assert!(lpd(frequency + 10).is_none());
        assert!(lpd(frequency + 12_500).is_none());
        index += 1;
    }

    assert!(pmr(PMR_FIRST - PMR_STEP).is_none());
    assert!(pmr(PMR_FIRST + PMR_COUNT * PMR_STEP).is_none());
    assert!(lpd(LPD_FIRST - LPD_STEP).is_none());
    assert!(lpd(LPD_FIRST + LPD_COUNT * LPD_STEP).is_none());
};