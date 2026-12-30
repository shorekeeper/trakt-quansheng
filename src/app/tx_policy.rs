//! Technical TX envelope, separate from receiver tuning and calibration.
//! HAM mode admits the existing amateur ranges with occupied-frequency margins. The additional analog PMR446 exception requires an exact grid center, the narrow FM preset, LOW1, and an eligible manual voice context. A frequency between adjacent PMR centers never qualifies by proximity.
//! The RF owner supplies the voice-context decision separately from the frequency check. CW, FSK, automatic voice, shifted AM, and unequal RX/TX frequencies cannot obtain the PMR exception. Ordinary amateur operation keeps its independent route and power choices.
//! LPD centers overlap the amateur allocation. Their diagnostic labels do not imply low-power service compliance. LOW1 is a calibrated PA-code selection, not a measured ERP limit. Firmware cannot establish antenna conformity, regulatory authorization, or actual occupied bandwidth.
//! Disabling HAM removes this allocation filter only. Frequency remains inside the existing VHF/UHF hardware envelope, with an edge margin. FM margins are conservative tuning guards, not measured occupied bandwidth. RX never consults this module.

const HAM_RANGES: [(u32, u32); 2] = [
    (144_000_000, 146_000_000),
    (433_000_000, 440_000_000),
];

const HARDWARE_RANGES: [(u32, u32); 2] = [
    (136_000_000, 174_000_000),
    (400_000_000, 470_000_000),
];

use super::grid::{lpd, pmr};

const fn contains(frequency: u32, margin: u32, ranges: &[(u32, u32)]) -> bool {
    let mut index = 0;
    while index < ranges.len() {
        let (lower, upper) = ranges[index];
        if frequency >= lower + margin && frequency <= upper - margin {
            return true;
        }
        index += 1;
    }
    false
}

/// Diagnostic classification is independent of the admission result.
pub(crate) const fn service(frequency: u32) -> &'static [u8] {
    if pmr(frequency).is_some() {
        b"PMR: NFM LOW1 VOICE SIMPLEX"
    } else if lpd(frequency).is_some() {
        b"LPD GRID / POWER UNMEASURED"
    } else {
        b"VERIFY SERVICE AUTHORIZATION"
    }
}

/// The ordinary allocation check cannot admit a PMR exception without the transmitter owner's separate manual-voice context.
pub(crate) const fn check(
    frequency: u32,
    narrow: bool,
    ham: bool,
    power: u8,
) -> Result<(), u32> {
    check_mode(frequency, narrow, ham, power, false)
}

/// Hardware bounds and ten-hertz representation apply regardless of HAM. The narrow PMR exception cannot enlarge the hardware envelope. LOW1 identifies index zero in tx_options, not a guaranteed radiated power.
#[inline(never)]
pub(crate) const fn check_mode(
    frequency: u32,
    narrow: bool,
    ham: bool,
    power: u8,
    manual_voice: bool,
) -> Result<(), u32> {
    if power >= crate::app::tx_options::POWER_COUNT {
        return Err(0x7604);
    }
    if frequency % 10 != 0 {
        return Err(0x7602);
    }

    let margin = if narrow { 6_250 } else { 12_500 };
    if !contains(frequency, margin, &HARDWARE_RANGES) {
        return Err(0x7602);
    }
    if ham && !contains(frequency, margin, &HAM_RANGES) {
        if !manual_voice || !narrow || power != 0 || pmr(frequency).is_none() {
            return Err(0x7601);
        }
    }
    Ok(())
}

/// Exact center classification for the admitted transmitter's tail policy. The caller remains responsible for the complete allocation check.
pub(crate) const fn pmr_center(frequency: u32) -> bool {
    pmr(frequency).is_some()
}

pub(crate) const fn power_name(power: u8) -> &'static [u8] {
    crate::app::tx_options::power_name(power)
}

pub(crate) const fn reason(error: u32) -> &'static [u8] {
    match error {
        0x7601 => b"HAM FILTER / RX UNAFFECTED",
        0x7602 => b"OUTSIDE HARDWARE TX ENVELOPE",
        0x7604 => b"INVALID POWER PROFILE",
        0x7001 => b"CHECK RX / MONITOR / SCAN",
        0x7003 => b"WAIT FOR RECEIVER SETTLING",
        0x7004 => b"BATTERY DATA OR LIMIT",
        0x7005 => b"BUSY CHANNEL",
        0x7006 => b"TX TIME LIMIT",
        0x7009 => b"RELEASE PTT BEFORE RETRY",
        0x700A => b"INVALID TX TIME LIMIT",
        0x700B => b"TX ROUTE OUT OF BAND",
        0x700C => b"RX ONLY PROFILE",
        0x700D => b"INVALID TX SIGNAL",
        0x700E => b"SELECTED RX CHECK TIMEOUT",
        0x700F => b"AM PROFILE / RECEIVE ONLY",
        // Codes produced only by optional modules are guarded, so an absent module carries no reason text. 0x7A05 reports the absence itself.
        0x7010 if cfg!(feature = "fam") => b"INVALID SLOPECAST SETTINGS",
        0x7011 if cfg!(feature = "fam") => b"SC-FM REQUIRES SIMPLEX",
        0x7012 if cfg!(feature = "fam") => b"SC-FM SHIFT OUT OF TX BAND",
        0x7013 if cfg!(feature = "fam") => b"SC-FM REQUEST MISMATCH",
        0x7810 if cfg!(feature = "ptt-id") => b"ID MODEM CONFLICT",
        0x7811 if cfg!(feature = "ptt-id") => b"ID RX CHECK FAILED",
        0x7812 if cfg!(feature = "ptt-id") => b"INVALID STATION ID",
        0x7813 if cfg!(feature = "ptt-id") => b"ID TX TIMEOUT",
        0x7814 if cfg!(feature = "ptt-id") => b"ID TX CHECK FAILED",
        0x7801 if cfg!(feature = "fsk") => b"FSK: NFM SIMPLEX REQUIRED",
        0x7802 if cfg!(feature = "fsk") => b"FSK RESOURCE OWNER CONFLICT",
        0x7803 if cfg!(feature = "fsk") => b"FSK LOCAL TX TIMEOUT",
        0x7900..=0x79FF if cfg!(feature = "fsk") => b"FSK REGISTER CHECK FAILED",
        0x7A01 if cfg!(feature = "cw") => b"CW: FM SIMPLEX / RX SHIFT",
        0x7A02 if cfg!(feature = "cw") => b"CW RECEIVE CHECK FAILED",
        0x7A03 if cfg!(feature = "cw") && cfg!(feature = "fsk") => {
            b"CW AND FSK OWNER CONFLICT"
        }
        0x7A04 if cfg!(feature = "cw") => b"CW MODULATION CHECK FAILED",
        0x7A05 => b"CW NOT IN THIS IMAGE",
        0x7D01 => b"MIC PROCESSING OWNER CONFLICT",
        0x7D19 | 0x7D29 | 0x7D31 => b"MIC PROCESSING CHECK FAILED",
        0x7C01 => b"VOX THRESHOLD OUT OF RANGE",
        0x7C02 => b"VOX RESOURCE OWNER CONFLICT",
        0x7C31 | 0x7C3F | 0x7C46 | 0x7C79 | 0x7C7A => {
            b"VOX REGISTER CHECK FAILED"
        }
        0x7A06 if cfg!(feature = "cw") => b"CW LOCAL AUDIO CHECK FAILED",
        0x7E00..=0x7EFF if cfg!(feature = "cw") => b"CW BREAK-IN CHECK FAILED",
        0x7B50_0000..=0x7B50_FFFF if cfg!(feature = "cw") => b"CW REG50 READBACK",
        0x7B58_0000..=0x7B58_FFFF if cfg!(feature = "cw") => b"CW REG58 READBACK",
        0x7B59_0000..=0x7B59_FFFF if cfg!(feature = "cw") => b"CW REG59 READBACK",
        0x7B3F_0000..=0x7B3F_FFFF if cfg!(feature = "cw") => b"CW REG3F READBACK",
        _ => b"TX CHECK FAILED",
    }
}

const _: () = {
    assert!(check(145_500_000, false, true, 0).is_ok());
    assert!(check(433_500_000, false, true, 4).is_ok());
    assert!(check(144_006_250, true, true, 0).is_ok());
    assert!(matches!(
        check(144_006_250, false, true, 0), Err(0x7601),
    ));
    assert!(matches!(check(146_000_000, true, true, 0), Err(0x7601)));
    assert!(matches!(check(432_500_000, true, true, 0), Err(0x7601)));
    assert!(matches!(check(446_006_250, true, true, 0), Err(0x7601)));
    assert!(matches!(check(150_000_000, true, true, 0), Err(0x7601)));

    assert!(check(150_000_000, true, false, 0).is_ok());
    assert!(check(446_006_250, true, false, 0).is_ok());
    assert!(matches!(check(280_000_000, true, false, 0), Err(0x7602)));
    assert!(matches!(check(136_000_000, true, false, 0), Err(0x7602)));
    assert!(matches!(check(470_000_000, true, false, 0), Err(0x7602)));
    assert!(matches!(check(433_500_001, true, false, 0), Err(0x7602)));
    assert!(check(433_500_000, true, false, 13).is_ok());
    assert!(matches!(check(433_500_000, true, false, 14), Err(0x7604)));

    let mut channel = 0;
    while channel < 16 {
        let frequency = 446_006_250 + channel * 12_500;

        assert!(check_mode(frequency, true, true, 0, true).is_ok());
        assert!(matches!(
            check_mode(frequency, false, true, 0, true), Err(0x7601),
        ));
        assert!(matches!(
            check_mode(frequency, true, true, 0, false), Err(0x7601),
        ));
        assert!(matches!(
            check_mode(frequency - 10, true, true, 0, true), Err(0x7601),
        ));
        assert!(matches!(
            check_mode(frequency + 10, true, true, 0, true), Err(0x7601),
        ));

        let mut power = 1;
        while power < crate::app::tx_options::POWER_COUNT {
            assert!(matches!(
                check_mode(frequency, true, true, power, true), Err(0x7601),
            ));
            power += 1;
        }

        channel += 1;
    }

    assert!(matches!(
        check_mode(446_000_000, true, true, 0, true), Err(0x7601),
    ));
    assert!(matches!(
        check_mode(446_100_000, true, true, 0, true), Err(0x7601),
    ));
    assert!(matches!(
        check_mode(446_200_000, true, true, 0, true), Err(0x7601),
    ));
    assert!(matches!(
        check_mode(446_006_251, true, true, 0, true), Err(0x7602),
    ));
    assert!(matches!(
        check_mode(446_006_250, true, true, 14, true), Err(0x7604),
    ));

    // Amateur operation retains its existing width and power vocabulary.
    assert!(check_mode(145_500_000, false, true, 13, false).is_ok());
    assert!(check_mode(433_500_000, false, true, 13, false).is_ok());
};
