//! Settings record admission, serialization, and recovery selection.
//! Each sector contains a 512-byte record followed by erased bytes. The header stores TKD1, format, payload length, and generation. Payload starts at byte 32. CRC32 at 504 covers bytes 0..503; TOK1 at 508 commits the record. Unassigned header and trailing body bytes must be FF.
//! Format 33 assigns global word five bits 8..23 to the common station number, bits 24..25 to the transmit identification selection, and bit 26 to TID16 receive enable. Bits 27..31 remain reserved. The low byte retains squelch level 0..9 independently of identification choices.
//! A zero extension selects an unassigned station with both identification paths disabled. The station number is not a channel attribute. Received identifiers, validity deadlines and pending packets are never serialized. Neither the logical Snapshot nor the packed journal payload grows.
//! Format 32 admits Roger indices 15..20 and Permit indices 14..18. Format 31 admits Roger indices 11..14, Permit indices 10..13 and the S-meter display choice. Format 30 covers extended tuning without these selections. Format 29 covers the remaining current settings.
//! The writer selects the lowest applicable contract among formats 29..33. All five use the same 448-byte packed payload and 148-word Snapshot. A sound selection occupies its existing byte without extending the journal workspace, channel representation or application baseline. Sound selection bytes and the two-bit meter field retain their positions. Historical formats reject unassigned values independently of CRC validity. profile_layout maps global settings, VFOs, and channel profiles.
//! Format 30 assigns route-word bits 29..31 to the high three tuning-step bits for both VFOs and all populated channels. The standalone route fields in Snapshot remain unchanged. Global word 21 retains TOT in bits 0..7 and stores independent CW step choices in bits 8..12 and 13..17. Bits 18..31 are reserved. Zero CW fields select 100 Hz. Spectrum spacing uses the same checked persistent step vocabulary. Earlier formats reject every extension even with a matching CRC.
//! Accepted input contracts: Format  Payload  Profile layout and admitted signaling 1       256 B    Linear fields; unnamed twelve-byte simplex channels 2..4    384 B    Linear fields; twenty-byte named simplex channels 5       432 B    Linear fields including scan and autosave preferences 6..7    448 B    Linear fields including presentation choices 8       448 B    Packed simplex profiles; signaling words zero 9       448 B    Packed VFO routes; channel routes and signaling zero 10      448 B    Packed VFO and channel routes; signaling zero 11      448 B    TX CTCSS; RX signaling zero 12      448 B    Independent RX/TX CTCSS 13      448 B    TX CTCSS/DCS; RX CTCSS 14..15  448 B    Independent RX/TX CTCSS/DCS 16      448 B    AM selector and 108..136 MHz receive extension 17      448 B    RX coverage 50 MHz through 629999990 Hz 18      448 B    Upper RX interval; packed frequency bit 26 in bit 30 19      448 B    SlopeCast settings above the saved DW bit 20      448 B    VFO CW, CW choices, and independent Home rows 21      448 B    QSK disable and 50/100/200-tick break-in choices 22      448 B    Decoder threshold, RX gain, tone volume, Seven actions 23      448 B    VOX enable, raw amplitude threshold, and 1..10 s hold 24..25  448 B    TX compression and microphone AGC choices
//! Format 29 extends Roger indices to 0..10 and local permit indices to 0..9. Formats before 29 retain their own narrower sound vocabulary, independently of CRC validity. Existing indices and zero defaults keep their meanings. Snapshot, packed payload, and record sizes are unchanged.
//! Format 28 extends Roger indices to 0..8 and local permit indices to 0..7 in their existing byte fields. Earlier formats retain Roger 0..4 and permit 0..3 even with a recomputed CRC. Off remains zero, and every existing sound index retains its meaning. Startup sound is selected by the existing boot boolean, not by another persistent field. Snapshot, packed payload, and complete record sizes remain unchanged.
//! Format 27 admits CW speeds from 5 through 35 WPM in the existing five-bit speed field. Indices 0..30 are assigned; index 31 is reserved. Earlier record formats retain their 5..25 WPM vocabulary even with a recomputed CRC. Zero settings still select 15 WPM. Snapshot, payload, and record sizes remain unchanged; no keyer deadline is serialized.
//! Format 26 assigns sound word six bits 26..30 to the checked local CW sidetone-tail word. Defaults are LINEAR and two release ticks. Bit 31 remains reserved. Earlier formats require the entire extension zero, independently of CRC validity. No Snapshot, payload, or record grows; active fades, oscillator state, and measured turnaround are not stored.
//! Format 25 assigns global word seven bits 29..31 to the CW break-in choice. Zero retains semi-break-in. Nonzero choices enable experimental receiver windows within a bounded CW session. Earlier formats require those bits zero even with a matching CRC. Snapshot and payload sizes stay unchanged; no active T/R state, permission, deadline, or captured register is stored.
//! Format 24 assigns sound word six bits 24..25 to voice::Settings. Compression defaults Off and MIC AGC On. Bits 26..31 remain reserved; formats before 24 require the entire upper byte zero, independently of CRC validity. Snapshot and packed payload lengths remain unchanged. Runtime gain state, active processing ownership, and captured restoration registers are not saved.
//! Format 23 retains HAM disable in global word 22 bit zero and assigns bits 1..21 to vox's checked twenty-one-bit choice word. Bits 22..31 remain reserved. Earlier formats require every bit above HAM zero, even with a matching CRC. Old records therefore load VOX Off and its default threshold/hold without a write. Snapshot remains 148 words, the packed payload 448 bytes, and the complete record 512 bytes. Runtime observations, silence qualification, attack, hang deadlines, and transmission requests are not serialized.
//! Format 22 retains power index in the low nibble of global word seven. Bits 4..28 contain cw_controls's checked twenty-five-bit word. Bits 29..31 remain reserved. Earlier formats require the extension zero. Default controls therefore load from old records without a write.
//! Format 21 assigns the final bit of shared global word 23 to CW QSK disable and assigns CW hang codes 13..15 to 50, 100, and 200 ticks. Earlier contracts reserve those encodings even with a correct CRC.
//! Format 20 assigns bit 31 of each packed VFO tuning word to CW. Channel tuning words retain their reserved bit. Shared global word 23 stores DW in bit zero and SlopeCast in 1..12. CW uses bits 13..30 in format 20; format 21 additionally assigns bit 31 to QSK disable. The upper presentation fields store three Home row choices. Earlier formats cannot acquire those meanings through a recomputed CRC. No Snapshot, journal workspace, or channel slot is enlarged.
//! Additional field constraints apply independently of payload length: sound word 6 is zero in formats 1..2; power word 7 is zero in 1..3 and limited to Low1..Low5 in 4..6. Format 6 requires timeout word 109 zero. The application supplies 30-second TOT when the input has no assigned TOT. Unassigned preferences use checked defaults; unnamed channels receive spaces.
//! Saved HAM is admitted by packed formats 8 and later; linear inputs enable the filter. Saved DW is admitted by formats 15 and later. Its global word 23 bit zero stores DW. Format 19 stores checked SlopeCast settings in bits 1..12. Earlier packed formats reserve those higher bits. Formats 6..14 reserve the complete DW word. Zero SlopeCast bits select disabled, lower-side, 5.0 kHz, wide TX defaults without a migration write. Runtime RX, monitor, scan position, receiver ownership, live deadlines, and pending confirmation steps are outside the persistent representation.
//! Field restrictions are checked even when a record has a matching CRC. A recognized incomplete record is reclaimable, but cannot become the selected saved state without commit and complete validation. Unknown formats are not reclaimed. Equal generations with differing CRCs and half-range generation ambiguity are errors, not sector-order tie breakers.

const MAGIC: u32 = 0x3144_4B54;
pub(crate) const COMMIT: u32 = 0x314B_4F54;

#[derive(Clone, Copy)]
pub(crate) struct Snapshot {
    /// Words 0..111 retain the application settings representation. Words 112 and 113 encode VFO A and B transmit routes. Words 114..129 encode the sixteen channel routes; empty slots use zero. Words 130..131 store VFO tone pairs, 132..147 channel tone pairs. Each RAM word has TX in its low half and RX in its high half, each encoded as CTCSS tenths of a hertz or tagged DCS. Empty channels require a zero pair. Width words use bit zero for narrow and bit one for AM. VFO words additionally use bit two for CW; AM plus CW is invalid. Channel width words retain only bits 0..1.
    pub(crate) words: [u32; 148],
}

const fn band(value: u32) -> u32 {
    match crate::profile::Band::receive(value) {
        Some(crate::profile::Band::Vhf) => 1,
        Some(crate::profile::Band::Uhf) => 2,
        None => 0,
    }
}

const fn step(value: u32) -> bool {
    crate::steps::valid(value)
}

const fn printable(word: u32) -> bool {
    let bytes = word.to_le_bytes();
    let mut index = 0;
    while index < 4 {
        if bytes[index] < 32 || bytes[index] > 126 {
            return false;
        }
        index += 1;
    }
    true
}

/// Frequency vocabulary for admitted historical record formats. The current format is handled before this helper is called.
#[inline(never)]
const fn historical_frequency(frequency: u32, version: u32) -> bool {
    match version {
        1..=15 => crate::profile::Band::of(frequency).is_some(),
        16 => crate::profile::Band::receive_v16(frequency).is_some(),
        17 => crate::profile::Band::receive_v17(frequency).is_some(),
        _ => false,
    }
}

impl Snapshot {
    /// Only the two sound-selection bytes participate in this restriction. Boot audio, microphone processing and CW tail fields occupy other positions in the same word and cannot select a sound catalog.
    const fn extended_cues(&self) -> bool {
        let sound = self.words[6];

        (sound & 255) >= 15 || ((sound >> 8) & 255) >= 14
    }

    /// Sound indices and the receive meter occupy existing checked fields. This predicate selects their minimum writer contract only; it does not authorize hardware playback or change the receiver settings.
    const fn extended_audio_display(&self) -> bool {
        let sound = self.words[6];
        let appearance = self.words[108];

        sound & 255 > 10
            || (sound >> 8) & 255 > 9
            || (appearance >> 6) & 3 == 3
    }

    /// The logical representation contains frequency increments in hertz. Empty slots have zero fields and do not require a step code. This predicate selects the minimum current writer contract and prevents a recalculated CRC from extending a historical record.
    #[inline(never)]
    const fn extended_steps(&self) -> bool {
        let w = &self.words;

        if w[109] >> 8 != 0 || w[104] > 2
            || !crate::steps::legacy(w[10])
            || !crate::steps::legacy(w[14])
        {
            return true;
        }

        let mut index = 16;
        while index < 96 {
            if w[index] != 0 && !crate::steps::legacy(w[index + 1]) {
                return true;
            }

            index += 5;
        }

        false
    }

    /// Additional historical restrictions, not complete Snapshot validation. The record decoder calls this only after validating the current field representation. Format 18 needs no narrower historical vocabulary.
    /// Older formats validate both positions of each VFO, every populated channel, and both scan bounds. Formats before 16 additionally forbid the AM flag. Empty-slot shape and all nonfrequency settings belong to Snapshot::valid and cannot be admitted by this helper alone.
    #[inline(never)]
    const fn compatible(&self, version: u32) -> bool {
        let w = &self.words;

        if version < 33 && w[5] >> 8 != 0 {
            return false;
        }

        if version < 32 && self.extended_cues() {
            return false;
        }

        if version < 31 && self.extended_audio_display() {
            return false;
        }

        if version < 30 && self.extended_steps() {
            return false;
        }

        if version < 29
            && ((w[6] & 255) > 8 || ((w[6] >> 8) & 255) > 7)
        {
            return false;
        }
        if version < 28
            && ((w[6] & 255) > 4 || ((w[6] >> 8) & 255) > 3)
        {
            return false;
        }
        if version < 27 && !crate::cw::Settings::speed25(w[111] >> 13) {
            return false;
        }
        if version < 26 && w[6] >> 26 != 0 {
            return false;
        }
        if version < 25 && w[7] & 0xE000_0000 != 0 {
            return false;
        }
        if (version < 24 && w[6] >> 24 != 0) || (version < 23 && w[110] & !1 != 0) || (version < 22 && w[7] & !15 != 0) {
            return false;
        }

        if version < 21 && !crate::cw::Settings::legacy(w[111] >> 13) {
            return false;
        }

        if version < 20
            && (w[11] & 4 != 0 || w[15] & 4 != 0
                || w[111] & !0x1FFF != 0
                || w[108] & !0x1FFFF != 0)
        {
            return false;
        }

        if version >= 18 {
            return true;
        }
        let mut at = 8;
        while at < 16 {
            if !historical_frequency(w[at], version)
                || !historical_frequency(w[at + 1], version)
                || (version < 16 && w[at + 3] > 1)
            {
                return false;
            }
            at += 4;
        }

        while at < 96 {
            if w[at] != 0
                && (!historical_frequency(w[at], version)
                    || (version < 16 && w[at + 2] > 1))
            {
                return false;
            }
            at += 5;
        }

        historical_frequency(w[100], version)
            && historical_frequency(w[101], version)
    }

    /// Format 17 has no upper RX interval. All frequency-bearing regions are checked without constructing another Snapshot-sized object.
    #[inline(never)]
    pub(crate) const fn rx17(&self) -> bool {
        self.compatible(17)
    }

    /// Format 16 admits AM but retains its original RX intervals. Check both VFO positions, populated channels, and scan bounds. Width and signaling restrictions are checked by the other validators.
    #[inline(never)]
    pub(crate) const fn rx16(&self) -> bool {
        self.compatible(16)
    }

    /// Historical records have neither AM nor aviation RX. Check their vocabulary separately from the current logical representation so a recomputed CRC cannot extend an older format's field meanings.
    #[inline(never)]
    pub(crate) const fn legacy(&self) -> bool {
        self.compatible(15)
    }

    /// Complete logical admission shared by restoration, journal writing, and payload conversion. The borrowed Snapshot is neither copied nor changed. Constant fixtures exercise the same field constraints.
    #[inline(never)]
    pub(crate) const fn valid(&self) -> bool {
        let w = &self.words;
        if w[0] > 1 || !matches!(w[1], 125 | 250 | 500)
            || w[2] > 1 || w[3] > 15 || w[4] > 1
            || (w[5] & 255) > 9
            || crate::ptt_id::Settings::decode(w[5] >> 8).is_none()
            || crate::app::sound::Settings::decode(w[6]).is_none()
            || w[7] & 15 >= crate::app::tx_options::POWER_COUNT as u32
            || crate::cw_controls::Controls::decode(w[7] >> 4).is_none()
        {
            return false;
        }

        let mut tone = 130;
        while tone < 148 {
            if !crate::ctcss::pair_valid(w[tone]) { return false; }
            tone += 1;
        }

        let mut index = 8;
        while index < 16 {
            let current = band(w[index]);
            let other = band(w[index + 1]);
            if current == 0 || other == 0 || current == other
                || !step(w[index + 2]) || w[index + 3] > 5
                || w[index + 3] & 6 == 6
            {
                return false;
            }
            index += 4;
        }

        while index < 96 {
            let route = w[114 + (index - 16) / 5];
            if crate::profile::Tx::decode(route).is_err()
                || (w[index] == 0
                    && (route != 0 || w[132 + (index - 16) / 5] != 0))
            {
                return false;
            }
            if w[index] == 0 {
                if w[index + 1] != 0 || w[index + 2] != 0
                    || w[index + 3] != 0 || w[index + 4] != 0
                {
                    return false;
                }
            } else if band(w[index]) == 0 || !step(w[index + 1])
                || w[index + 2] > 3
                || !printable(w[index + 3]) || !printable(w[index + 4])
            {
                return false;
            }
            index += 5;
        }
        crate::app::preferences::Preferences::read(w).is_some()
            && crate::app::appearance::Settings::decode(w[108]).is_some()
            && (w[109] & 255) < crate::app::tx_options::timeout_count()
            && w[109] >> 18 == 0
            && crate::steps::cw_decode((w[109] >> 8) & 31).is_some()
            && crate::steps::cw_decode((w[109] >> 13) & 31).is_some()
            && crate::vox::Settings::decode(w[110] >> 1).is_some()
            && crate::slope::Settings::decode((w[111] >> 1) & 0xFFF).is_some()
            && crate::cw::Settings::decode(w[111] >> 13).is_some()
            && crate::profile::Tx::decode(w[112]).is_ok()
            && crate::profile::Tx::decode(w[113]).is_ok()
    }
}

pub(crate) const fn word(bytes: &[u8; 512], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3],
    ])
}

pub(crate) const fn put(bytes: &mut [u8; 512], offset: usize, value: u32) {
    let encoded = value.to_le_bytes();
    let mut index = 0;
    while index < 4 {
        bytes[offset + index] = encoded[index];
        index += 1;
    }
}

/// Header and body occupy bytes 0..503. The stored CRC and independent commit word are outside that range. Borrowing the prefix creates no record-sized temporary and does not change format-specific CRC coverage.
const fn checksum(bytes: &[u8; 512]) -> u32 {
    super::calibration::crc32(bytes.split_at(504).0)
}

const _: () = {
    let original = [0xA5u8; 512];
    let expected = checksum(&original);

    // Neither CRC storage nor commit storage participates in the checksum.
    let mut metadata = original;
    let mut index = 504;
    while index < metadata.len() {
        metadata[index] ^= 0xFF;
        index += 1;
    }
    assert!(checksum(&metadata) == expected);

    // Both ends of the covered region participate.
    let mut first = original;
    first[0] ^= 1;
    assert!(checksum(&first) != expected);

    let mut last = original;
    last[503] ^= 1;
    assert!(checksum(&last) != expected);
};

pub(crate) const fn owned(bytes: &[u8; 512]) -> bool {
    word(bytes, 0) == MAGIC
        && ((word(bytes, 4) == 1 && word(bytes, 8) == 256)
            || (matches!(word(bytes, 4), 2 | 3 | 4) && word(bytes, 8) == 384)
            || (word(bytes, 4) == 5 && word(bytes, 8) == 432)
            || (matches!(word(bytes, 4), 6..=33) && word(bytes, 8) == 448))
}

/// Decodes a recognized body into the current RAM shape. Callers must validate commit, CRC, padding, and field constraints before applying it.
#[inline(never)]
pub(crate) const fn snapshot(bytes: &[u8; 512]) -> Snapshot {
    assert!(owned(bytes));

    if matches!(word(bytes, 4), 8..=33) {
        let payload = bytes.split_at(32).1
            .split_at(super::profile_layout::PAYLOAD_BYTES).0;
        return match super::profile_layout::unpack(payload) {
            Some(state) => state,
            None => panic!("invalid packed snapshot"),
        };
    }

    let mut state = Snapshot { words: [0; 148] };
    crate::app::preferences::Preferences::new().write(&mut state.words);
    state.words[108] = crate::app::appearance::Settings::new().word();
    state.words[109] = crate::app::tx_options::DEFAULT_TOT as u32;

    let mut index = 0;
    while index < 16 {
        state.words[index] = word(bytes, 32 + index * 4);
        index += 1;
    }

    if word(bytes, 4) >= 2 {
        let count = if word(bytes, 4) >= 6 {
            112
        } else if word(bytes, 4) >= 5 {
            108
        } else {
            96
        };

        while index < count {
            state.words[index] = word(bytes, 32 + index * 4);
            index += 1;
        }
    } else {
        let mut slot = 0;
        while slot < 16 {
            let source = 32 + (16 + slot * 3) * 4;
            let target = 16 + slot * 5;
            state.words[target] = word(bytes, source);
            state.words[target + 1] = word(bytes, source + 4);
            state.words[target + 2] = word(bytes, source + 8);

            if state.words[target] != 0 {
                state.words[target + 3] = 0x2020_2020;
                state.words[target + 4] = 0x2020_2020;
            }
            slot += 1;
        }
    }

    if word(bytes, 4) < 7 {
        state.words[109] = crate::app::tx_options::DEFAULT_TOT as u32;
    }

    state
}

/// Writes the selected packed contract into caller-owned journal storage. The payload borrows its exact region without a second payload array. Commit remains erased until the independent commit operation.
#[inline(never)]
pub(crate) const fn encode_into(
    bytes: &mut [u8; 512],
    state: &Snapshot,
    generation: u32,
) {
    assert!(state.valid());

    let mut index = 0;
    while index < bytes.len() {
        bytes[index] = 255;
        index += 1;
    }

    put(bytes, 0, MAGIC);
    let version = if state.words[5] >> 8 != 0 {
        33
    } else if state.extended_cues() {
        32
    } else if state.extended_audio_display() {
        31
    } else if state.extended_steps() {
        30
    } else {
        29
    };

    put(bytes, 4, version);
    put(bytes, 8, super::profile_layout::PAYLOAD_BYTES as u32);
    put(bytes, 12, generation);

    let payload = bytes.split_at_mut(32).1
        .split_at_mut(super::profile_layout::PAYLOAD_BYTES).0;
    assert!(super::profile_layout::pack(state, payload));

    let crc = checksum(bytes);
    put(bytes, 504, crc);
}

/// Value-returning form used by compiler-evaluated format tests.
pub(crate) const fn encode(state: Snapshot, generation: u32) -> [u8; 512] {
    let mut bytes = [255u8; 512];
    encode_into(&mut bytes, &state, generation);
    bytes
}

pub(crate) const fn erased(bytes: &[u8; 512]) -> bool {
    let mut index = 0;
    while index < 512 {
        if bytes[index] != 255 { return false; }
        index += 1;
    }
    true
}

/// Validate the complete borrowed record, including format restrictions, padding, checksum, and the requested commit state. Runtime journal checkpoints share this entry; no record-sized staging copy is created.
#[inline(never)]
pub(crate) const fn valid(bytes: &[u8; 512], committed: bool) -> bool {
    if !owned(bytes)
        || word(bytes, 508) != if committed { COMMIT } else { u32::MAX }
    {
        return false;
    }

    if word(bytes, 4) < 3 && word(bytes, 56) != 0 {
        return false;
    }
    if word(bytes, 4) < 4 && word(bytes, 60) != 0 {
        return false;
    }

    let mut index = 16;
    while index < 32 {
        if bytes[index] != 255 { return false; }
        index += 1;
    }

    index = 32 + word(bytes, 8) as usize;
    while index < 504 {
        if bytes[index] != 255 { return false; }
        index += 1;
    }

    // Format-specific reserved fields remain reserved even when the record CRC is recalculated. Field admission is separate from checksum integrity.
    if word(bytes, 4) < 7 && word(bytes, 60) > 4 {
        return false;
    }

    if word(bytes, 4) == 6 && word(bytes, 468) != 0 {
        return false;
    }

    // Linear formats 6 and 7 reserve their HAM and DW words. Both must be zero; migration initializes the corresponding saved choices from defaults.
    if matches!(word(bytes, 4), 6 | 7)
        && (word(bytes, 472) != 0 || word(bytes, 476) != 0
            || word(bytes, 464) & !0x1FFFF != 0)
    {
        return false;
    }

    if word(bytes, 504) != checksum(bytes) {
        return false;
    }

    if matches!(word(bytes, 4), 8..=33) {
        let version = word(bytes, 4);

        // Formats 14 and later use the complete current route/signaling vocabulary. Earlier formats inspect each profile once for all additional restrictions before current Snapshot admission.
        if version < 14 {
            let mut index = 0;
            while index < 18 {
                let at = if index < 2 {
                    32 + super::profile_layout::VFO_START + index * 16
                } else {
                    32 + super::profile_layout::CHANNEL_START
                        + (index - 2) * super::profile_layout::CHANNEL_BYTES
                };

                let route_reserved = if index < 2 {
                    version < 9
                } else {
                    version < 10
                };
                if route_reserved && word(bytes, at + 4) != 0 {
                    return false;
                }

                let signal = word(bytes, at + 8);
                if (version < 11 && signal != 0)
                    || (version == 11 && signal & 65535 != 0)
                    || (version < 13 && !crate::ctcss::valid(signal >> 16))
                    || (version < 14 && !crate::ctcss::valid(signal & 65535))
                {
                    return false;
                }

                index += 1;
            }
        }

        // Only format 19 assigns the higher bits of the shared DW word.
        if word(bytes, 4) < 19 && word(bytes, 124) & !1 != 0 {
            return false;
        }

        // Packed formats without saved DW require global word 23 to be zero.
        if word(bytes, 4) < 15 && word(bytes, 32 + 92) != 0 {
            return false;
        }

        let payload = bytes.split_at(32).1
            .split_at(super::profile_layout::PAYLOAD_BYTES).0;
        match super::profile_layout::unpack(payload) {
            Some(state) => state.compatible(word(bytes, 4)),
            None => false,
        }
    } else {
        let state = snapshot(bytes);
        state.valid() && state.legacy()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Meta {
    pub(crate) erased: bool,
    pub(crate) owned: bool,
    pub(crate) valid: bool,
    pub(crate) generation: u32,
    pub(crate) crc: u32,
    pub(crate) version: u32,
}

impl Meta {
    pub(crate) const fn unknown() -> Self {
        Self {
            erased: false, owned: false, valid: false,
            generation: 0, crc: 0, version: 0,
        }
    }

    pub(crate) const fn inspect(bytes: &[u8; 512]) -> Self {
        Self {
            erased: erased(bytes),
            owned: owned(bytes),
            valid: valid(bytes, true),
            generation: word(bytes, 12),
            crc: word(bytes, 504),
            version: if owned(bytes) { word(bytes, 4) } else { 0 },
        }
    }

    pub(crate) const fn reclaimable(self) -> bool {
        self.erased || self.owned
    }
}

pub(crate) const fn choose(a: Meta, b: Meta) -> Result<Option<usize>, u32> {
    if !a.valid && !b.valid { return Ok(None); }
    if a.valid && !b.valid { return Ok(Some(0)); }
    if !a.valid && b.valid { return Ok(Some(1)); }

    let distance = b.generation.wrapping_sub(a.generation);
    if distance == 0 {
        if a.crc != b.crc { return Err(604); }
        return Ok(Some(0));
    }
    if distance == 0x8000_0000 { return Err(604); }
    Ok(Some(if distance < 0x8000_0000 { 1 } else { 0 }))
}

const fn fixture() -> Snapshot {
    let mut state = Snapshot { words: [0; 148] };
    crate::app::preferences::Preferences::new().write(&mut state.words);
    state.words[108] = crate::app::appearance::Settings::new().word();
    state.words[109] = crate::app::tx_options::DEFAULT_TOT as u32;
    state.words[0] = 1;
    state.words[1] = 250;
    state.words[5] = 3;
    state.words[8] = 145_500_000;
    state.words[9] = 433_500_000;
    state.words[10] = 12_500;
    state.words[12] = 433_500_000;
    state.words[13] = 145_500_000;
    state.words[14] = 12_500;

    state.words[16] = 145_500_000;
    state.words[17] = 12_500;
    state.words[18] = 0;
    state.words[19] = u32::from_le_bytes(*b"VHF ");
    state.words[20] = u32::from_le_bytes(*b"    ");

    state.words[21] = 433_500_000;
    state.words[22] = 25_000;
    state.words[23] = 1;
    state.words[24] = u32::from_le_bytes(*b"UHF ");
    state.words[25] = u32::from_le_bytes(*b"    ");
    state
}

/// Check a field at its first admitted packed format and at the preceding format. Both records have a correct CRC and commit. Only the field vocabulary changes; checksum validity cannot grant a reserved meaning.
const fn check_profile_boundary(version: u32, offset: usize, value: u32) {
    let mut bytes = encode(fixture(), 700);
    put(&mut bytes, 4, version);
    put(&mut bytes, offset, value);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));

    put(&mut bytes, 4, version - 1);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));
}

// The default speed index is 10. Index 30 selects 35 WPM; XOR coding changes only the speed field in shared global word 23 at byte 124.
const _: () = check_profile_boundary(
    27, 124, (30u32 ^ 10) << 16,
);
const _: () = check_profile_boundary(
    28, 56, 5,
);
const _: () = check_profile_boundary(
    28, 56, 4 << 8,
);
const _: () = check_profile_boundary(
    29, 56, 9,
);
const _: () = check_profile_boundary(
    29, 56, 8 << 8,
);

const _: () = check_profile_boundary(
    31, 56, 11,
);

const _: () = check_profile_boundary(
    31, 56, 10 << 8,
);

const _: () = check_profile_boundary(
    32, 56, 15,
);

const _: () = check_profile_boundary(
    32, 56, 14 << 8,
);

// Global word five occupies record bytes 52..55.
const _: () = check_profile_boundary(
    33, 52, 3 | (1234 << 8),
);

const _: () = check_profile_boundary(
    33, 52, 3 | (1 << 26),
);

const _: () = {
    let mut settings = crate::ptt_id::Settings::new();
    settings.set_number(65535);
    assert!(settings.set_transmit(crate::ptt_id::TID));
    settings.receive = true;

    let mut state = fixture();
    state.words[5] = 9 | (settings.word() << 8);
    state.words[6] = 20 | (18 << 8);
    state.words[10] = 6_250;
    state.words[14] = 500_000;

    let mut appearance = crate::app::appearance::Settings::new();
    appearance.meter = 3;
    state.words[108] = appearance.word();

    assert!(state.valid());

    let mut bytes = encode(state, 1800);
    assert!(word(&bytes, 4) == 33);
    assert!(word(&bytes, 8) == 448);
    assert!(valid(&bytes, false));

    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));

    let loaded = snapshot(&bytes);

    let mut index = 0;
    while index < state.words.len() {
        assert!(loaded.words[index] == state.words[index]);
        index += 1;
    }

    let restored = match crate::ptt_id::Settings::decode(
        loaded.words[5] >> 8,
    ) {
        Some(value) => value,
        None => panic!("station identification rejected"),
    };

    assert!(restored.number == 65535);
    assert!(restored.transmit == crate::ptt_id::TID);
    assert!(restored.receive);
    assert!(loaded.words[5] & 255 == 9);

    put(&mut bytes, 4, 32);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    let mut invalid = state;

    invalid.words[5] = 10 | (settings.word() << 8);
    assert!(!invalid.valid());

    invalid.words[5] = 3 | (1 << 27);
    assert!(!invalid.valid());

    invalid.words[5] = 3 | (3 << 24);
    assert!(!invalid.valid());

    invalid.words[5] = 3 | (1 << 24);
    assert!(!invalid.valid());

    invalid.words[5] = 3 | (2 << 24);
    assert!(!invalid.valid());

    let mut compatible = fixture();
    compatible.words[6] = 20 | (18 << 8);

    let ordinary = encode(compatible, 1801);
    assert!(word(&ordinary, 4) == 32);
};

const _: () = {
    let mut state = fixture();

    // The highest assigned pair must coexist with extended tuning, S-meter presentation and independent microphone selections.
    state.words[6] = 20 | (18 << 8) | (3 << 24);
    state.words[10] = 6_250;
    state.words[14] = 500_000;

    let mut appearance = crate::app::appearance::Settings::new();
    appearance.meter = 3;
    state.words[108] = appearance.word();

    assert!(state.valid());
    assert!(state.extended_cues());

    let mut bytes = encode(state, 1700);

    assert!(word(&bytes, 4) == 32);
    assert!(word(&bytes, 8) == 448);
    assert!(valid(&bytes, false));

    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));

    let restored = snapshot(&bytes);
    let mut index = 0;

    while index < state.words.len() {
        assert!(restored.words[index] == state.words[index]);
        index += 1;
    }

    let sounds = match crate::app::sound::Settings::decode(
        restored.words[6],
    ) {
        Some(value) => value,
        None => panic!("extended sound selections rejected"),
    };

    assert!(sounds.roger == 20);
    assert!(sounds.permit == 18);

    // A matching CRC does not extend the format-31 sound fields.
    put(&mut bytes, 4, 31);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);

    assert!(!valid(&bytes, true));

    let mut compatible = fixture();
    compatible.words[6] = 14 | (13 << 8);

    assert!(compatible.valid());
    assert!(!compatible.extended_cues());

    let encoded = encode(compatible, 1701);
    assert!(word(&encoded, 4) == 31);
};

// Appearance is global packed word twenty at record byte 112.
const _: () = check_profile_boundary(
    31, 112, 3 << 6,
);

const _: () = {
    let mut state = fixture();

    let mut appearance = crate::app::appearance::Settings::new();
    appearance.meter = 3;

    state.words[108] = appearance.word();
    state.words[6] = 14 | (13 << 8);
    state.words[10] = 6_250;
    state.words[14] = 500_000;

    assert!(state.valid());
    assert!(state.extended_steps());
    assert!(state.extended_audio_display());

    let mut bytes = encode(state, 1600);

    assert!(word(&bytes, 4) == 31);
    assert!(word(&bytes, 8) == 448);
    assert!(valid(&bytes, false));

    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));

    let restored = snapshot(&bytes);

    let mut index = 0;
    while index < state.words.len() {
        assert!(restored.words[index] == state.words[index]);
        index += 1;
    }

    // A valid checksum cannot give format 30 a new sound vocabulary.
    put(&mut bytes, 4, 30);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    let mut before = fixture();
    before.words[6] = 10 | (9 << 8);
    assert!(!before.extended_audio_display());

    let ordinary = encode(before, 1601);
    assert!(word(&ordinary, 4) == 29);

    before.words[10] = 6_250;
    let extended = encode(before, 1602);
    assert!(word(&extended, 4) == 30);
};
const _: () = check_profile_boundary(
    26, 56, 1 << 26,
);
const _: () = check_profile_boundary(
    25, 60, 1 << 29,
);
const _: () = check_profile_boundary(
    9, 32 + super::profile_layout::VFO_START + 4, 4 << 26,
);
const _: () = check_profile_boundary(
    10, 32 + super::profile_layout::CHANNEL_START + 4, 4 << 26,
);
const _: () = check_profile_boundary(
    11, 32 + super::profile_layout::VFO_START + 8, 1000 << 16,
);
const _: () = check_profile_boundary(
    11, 32 + super::profile_layout::CHANNEL_START + 8, 1000 << 16,
);
const _: () = check_profile_boundary(
    12, 32 + super::profile_layout::VFO_START + 8, 885,
);
const _: () = check_profile_boundary(
    12, 32 + super::profile_layout::CHANNEL_START + 8, 885,
);
const _: () = check_profile_boundary(
    13, 32 + super::profile_layout::VFO_START + 8, 0x8013_0000,
);
const _: () = check_profile_boundary(
    13, 32 + super::profile_layout::CHANNEL_START + 8, 0x8013_0000,
);
const _: () = check_profile_boundary(
    14, 32 + super::profile_layout::VFO_START + 8, 0xC015,
);
const _: () = check_profile_boundary(
    14, 32 + super::profile_layout::CHANNEL_START + 8, 0xC015,
);

/// Compiler fixtures exercise format-specific field admission and complete record validation, including required zeroes in reserved positions.
const _: () = {
    use crate::profile::Tx;

    // With zero routes the packed payload is a genuine v8 payload.
    let mut old = encode(fixture(), 80);
    put(&mut old, 4, 8);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));

    let mut state = snapshot(&old);
    assert!(state.words[112] == 0 && state.words[113] == 0);

    state.words[112] = match Tx::Minus(600_000).word() {
        Ok(word) => word,
        Err(_) => panic!("VFO A route rejected"),
    };
    state.words[113] = match Tx::Split(145_700_000).word() {
        Ok(word) => word,
        Err(_) => panic!("VFO B route rejected"),
    };
    state.words[110] = 1;
    assert!(state.valid());

    let mut next = encode(state, 81);
    assert!(valid(&next, false));
    assert!(matches!(choose(Meta::inspect(&old), Meta::inspect(&next)), Ok(Some(0))));
    put(&mut next, 508, COMMIT);
    assert!(valid(&next, true));
    assert!(matches!(choose(Meta::inspect(&old), Meta::inspect(&next)), Ok(Some(1))));

    let restored = snapshot(&next);
    let mut index = 0;
    while index < state.words.len() {
        assert!(state.words[index] == restored.words[index]);
        index += 1;
    }

    // Recomputed CRC cannot give v8 a non-simplex VFO meaning.
    let mut disguised = next;
    put(&mut disguised, 4, 8);
    let crc = checksum(&disguised);
    put(&mut disguised, 504, crc);
    assert!(!valid(&disguised, true));

    state.words[112] = match Tx::ReceiveOnly.word() {
        Ok(word) => word,
        Err(_) => panic!("RX-only route rejected"),
    };
    let encoded = encode(state, 82);
    assert!(valid(&encoded, false));
    assert!(matches!(
        Tx::decode(snapshot(&encoded).words[112]),
        Ok(Tx::ReceiveOnly),
    ));

    // Invalid effective TX remains stored; transmission must reject it.
    state.words[8] = 174_000_000;
    state.words[112] = match Tx::Plus(600_000).word() {
        Ok(word) => word,
        Err(_) => panic!("blocked offset rejected as data"),
    };
    assert!(state.valid());
    let encoded = encode(state, 83);
    assert!(valid(&encoded, false));
    assert!(snapshot(&encoded).words[112] == state.words[112]);

    state.words[112] = 7 << 26;
    assert!(!state.valid());
};

const _: () = {
    use crate::profile::Tx;

    let mut state = fixture();
    let mut old = encode(state, 90);
    put(&mut old, 4, 9);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));
    let migrated = snapshot(&old);
    let mut slot = 0;
    while slot < 16 {
        assert!(migrated.words[114 + slot] == 0);
        slot += 1;
    }

    let routes = [
        Tx::Simplex, Tx::Plus(600_000), Tx::Minus(600_000),
        Tx::Split(433_700_000), Tx::ReceiveOnly,
    ];
    slot = 0;
    while slot < 16 {
        let at = 16 + slot * 5;
        state.words[at] = 145_700_000;
        state.words[at + 1] = 12_500;
        state.words[at + 2] = (slot & 1) as u32;
        state.words[at + 3] = u32::from_le_bytes(*b"ROUTE   ".split_at(4).0.first_chunk::<4>().unwrap());
        state.words[at + 4] = u32::from_le_bytes(*b"    ");
        state.words[114 + slot] = match routes[slot % routes.len()].word() {
            Ok(word) => word,
            Err(_) => panic!("channel route fixture rejected"),
        };
        slot += 1;
    }
    assert!(state.valid());

    let mut saved = encode(state, 91);
    assert!(valid(&saved, false));
    assert!(matches!(choose(Meta::inspect(&old), Meta::inspect(&saved)), Ok(Some(0))));
    put(&mut saved, 508, COMMIT);
    assert!(valid(&saved, true));
    let restored = snapshot(&saved);
    let mut index = 0;
    while index < state.words.len() {
        assert!(state.words[index] == restored.words[index]);
        index += 1;
    }

    // Format-specific labels cannot acquire routed channels through a new CRC.
    let mut version = 8;
    while version <= 9 {
        let mut disguised = saved;
        put(&mut disguised, 4, version);
        let crc = checksum(&disguised);
        put(&mut disguised, 504, crc);
        assert!(!valid(&disguised, true));
        version += 1;
    }

    // Empty slots cannot carry a hidden route.
    let mut empty = fixture();
    empty.words[114 + 15] = 4 << 26;
    assert!(!empty.valid());
};

const _: () = {
    // A zero-signaling payload is a genuine v10 payload.
    let mut old = encode(fixture(), 110);
    put(&mut old, 4, 10);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));

    let mut state = snapshot(&old);
    let mut index = 130;
    while index < 148 {
        assert!(state.words[index] == 0);
        index += 1;
    }

    state.words[130] = 670;
    state.words[131] = 2541;
    state.words[132] = 1000;
    state.words[133] = 885;
    assert!(state.valid());

    let mut saved = encode(state, 111);
    assert!(valid(&saved, false));
    assert!(matches!(choose(Meta::inspect(&old), Meta::inspect(&saved)), Ok(Some(0))));
    put(&mut saved, 508, COMMIT);
    assert!(valid(&saved, true));
    let loaded = snapshot(&saved);
    index = 0;
    while index < state.words.len() {
        assert!(loaded.words[index] == state.words[index]);
        index += 1;
    }

    let mut disguised = saved;
    put(&mut disguised, 4, 10);
    let crc = checksum(&disguised);
    put(&mut disguised, 504, crc);
    assert!(!valid(&disguised, true));

    state.words[130] = 1001;
    assert!(!state.valid());
    state.words[130] = 1000;
    state.words[147] = 1000;
    assert!(!state.valid());

    let mut bad = saved;
    put(&mut bad, 32 + super::profile_layout::VFO_START + 8, 1);
    let crc = checksum(&bad);
    put(&mut bad, 504, crc);
    assert!(!valid(&bad, true));
};

const _: () = {
    let mut state = fixture();
    state.words[130] = 1000;
    state.words[132] = 885;

    let mut old = encode(state, 120);
    put(&mut old, 4, 11);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));

    let migrated = snapshot(&old);
    assert!(migrated.words[130] == 1000);
    assert!(migrated.words[132] == 885);

    state.words[130] = crate::ctcss::pair(1000, 885);
    state.words[131] = crate::ctcss::pair(0, 670);
    state.words[132] = crate::ctcss::pair(885, 1000);
    state.words[133] = crate::ctcss::pair(2541, 0);
    assert!(state.valid());

    let mut saved = encode(state, 121);
    assert!(valid(&saved, false));
    put(&mut saved, 508, COMMIT);
    assert!(valid(&saved, true));
    let loaded = snapshot(&saved);
    let mut index = 0;
    while index < state.words.len() {
        assert!(loaded.words[index] == state.words[index]);
        index += 1;
    }

    let mut disguised = saved;
    put(&mut disguised, 4, 11);
    let crc = checksum(&disguised);
    put(&mut disguised, 504, crc);
    assert!(!valid(&disguised, true));

    state.words[130] = 1 << 16;
    assert!(!state.valid());
    state.words[130] = 0;
    state.words[147] = crate::ctcss::pair(0, 1000);
    assert!(!state.valid());
};

const _: () = {
    let mut state = fixture();
    state.words[130] = crate::ctcss::pair(1000, 885);
    state.words[132] = crate::ctcss::pair(670, 1000);
    let mut old = encode(state, 130);
    put(&mut old, 4, 12);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));

    let restored = snapshot(&old);
    assert!(restored.words[130] == state.words[130]);
    assert!(restored.words[132] == state.words[132]);

    state.words[130] = crate::ctcss::pair(0x8013, 885);
    state.words[131] = crate::ctcss::pair(0xC013, 0);
    state.words[132] = crate::ctcss::pair(0xC015, 1000);
    state.words[133] = crate::ctcss::pair(1000, 670);
    assert!(state.valid());

    let mut saved = encode(state, 131);
    assert!(valid(&saved, false));
    assert!(matches!(choose(Meta::inspect(&old), Meta::inspect(&saved)), Ok(Some(0))));
    put(&mut saved, 508, COMMIT);
    assert!(valid(&saved, true));
    let loaded = snapshot(&saved);
    let mut index = 0;
    while index < state.words.len() {
        assert!(state.words[index] == loaded.words[index]);
        index += 1;
    }

    let mut disguised = saved;
    put(&mut disguised, 4, 12);
    let crc = checksum(&disguised);
    put(&mut disguised, 504, crc);
    assert!(!valid(&disguised, true));

    state.words[130] = 0x8213_0000;
    assert!(!state.valid());
    state.words[130] = 0x8213;
    assert!(!state.valid());
};

const _: () = {
    let mut state = fixture();
    state.words[130] = crate::ctcss::pair(0x8013, 885);
    state.words[132] = crate::ctcss::pair(0xC015, 1000);

    let mut old = encode(state, 140);
    put(&mut old, 4, 13);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));

    let previous = snapshot(&old);
    assert!(previous.words[130] == state.words[130]);
    assert!(previous.words[132] == state.words[132]);

    state.words[130] = crate::ctcss::pair(0x8013, 0xC015);
    state.words[131] = crate::ctcss::pair(0, 0x8013);
    state.words[132] = crate::ctcss::pair(1000, 0x8013);
    state.words[133] = crate::ctcss::pair(0xC015, 885);
    assert!(state.valid());

    let mut saved = encode(state, 141);
    assert!(valid(&saved, false));
    assert!(matches!(choose(Meta::inspect(&old), Meta::inspect(&saved)), Ok(Some(0))));
    put(&mut saved, 508, COMMIT);
    assert!(valid(&saved, true));
    let loaded = snapshot(&saved);
    let mut index = 0;
    while index < state.words.len() {
        assert!(loaded.words[index] == state.words[index]);
        index += 1;
    }

    let mut disguised = saved;
    put(&mut disguised, 4, 13);
    let crc = checksum(&disguised);
    put(&mut disguised, 504, crc);
    assert!(!valid(&disguised, true));

    state.words[130] = 0x8213_0000;
    assert!(!state.valid());
    state.words[130] = 0;
    state.words[147] = crate::ctcss::pair(0, 0x8013);
    assert!(!state.valid());
};

const _: () = {
    let mut state = fixture();
    let mut settings = crate::cw::Settings::new();
    settings.change(6, false);
    settings.change(2, true);
    settings.change(5, true);
    state.words[11] = 4;
    state.words[15] = 5;
    state.words[111] = settings.word() << 13;

    let mut appearance = crate::app::appearance::Settings::new();
    appearance.rows = [10, 11, 12];
    state.words[108] = appearance.word();
    assert!(state.valid());

    let mut bytes = encode(state, 901);
    assert!(valid(&bytes, false));
    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));
    assert!(word(&bytes, 4) == 29 && word(&bytes, 8) == 448);

    let loaded = snapshot(&bytes);
    let mut index = 0;
    while index < state.words.len() {
        assert!(loaded.words[index] == state.words[index]);
        index += 1;
    }

    let cw = match crate::cw::Settings::decode(loaded.words[111] >> 13) {
        Some(value) => value,
        None => panic!("saved CW settings rejected"),
    };
    assert!(cw.input == 2 && cw.gated && cw.wpm == 16);

    // A correct CRC cannot assign format-20 fields to a format-19 record.
    put(&mut bytes, 4, 19);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    let mut invalid = state;
    invalid.words[11] = 6;
    assert!(!invalid.valid());
    invalid = state;
    invalid.words[18] = 4;
    assert!(!invalid.valid());
    invalid = state;
    invalid.words[111] |= 3 << 29;
    assert!(!invalid.valid());

    // A genuine format-19 record loads with CW and Auto rows at defaults.
    let mut old = encode(fixture(), 900);
    put(&mut old, 4, 19);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));
    let old = snapshot(&old);
    assert!(old.words[11] & 4 == 0 && old.words[15] & 4 == 0);
    assert!(old.words[111] >> 13 == 0);
    assert!(old.words[108] & !0x1FFFF == 0);
};

const _: () = {
    let mut state = fixture();
    let mut settings = crate::cw::Settings::new();
    settings.qsk = false;
    settings.hang = 50;
    state.words[111] = settings.word() << 13;
    assert!(state.valid());

    let mut bytes = encode(state, 1001);
    assert!(valid(&bytes, false));
    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));
    let loaded = snapshot(&bytes);
    let restored = match crate::cw::Settings::decode(loaded.words[111] >> 13) {
        Some(value) => value,
        None => panic!("practice settings rejected"),
    };
    assert!(!restored.qsk && restored.hang == 50);

    put(&mut bytes, 4, 20);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    settings.qsk = true;
    settings.hang = 100;
    state.words[111] = settings.word() << 13;
    let mut short = encode(state, 1002);
    put(&mut short, 4, 20);
    let crc = checksum(&short);
    put(&mut short, 504, crc);
    put(&mut short, 508, COMMIT);
    assert!(!valid(&short, true));

    // A genuine format-20 record remains readable without a migration write.
    let mut old = encode(fixture(), 1000);
    put(&mut old, 4, 20);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));
    let old = snapshot(&old);
    let old = match crate::cw::Settings::decode(old.words[111] >> 13) {
        Some(value) => value,
        None => panic!("historical CW settings rejected"),
    };
    assert!(old.qsk && old.hang == 700);
};

const _: () = {
    let mut state = fixture();
    let mut controls = crate::cw_controls::Controls::new();
    controls.threshold = 105;
    controls.gain = 3;
    controls.volume = 12;
    controls.tap = 3;
    controls.hold = 1;
    state.words[7] = 13 | (controls.word() << 4);
    assert!(state.valid());

    let mut bytes = encode(state, 1101);
    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));
    let loaded = snapshot(&bytes);
    assert!(loaded.words[7] & 15 == 13);
    let restored = match crate::cw_controls::Controls::decode(loaded.words[7] >> 4) {
        Some(value) => value,
        None => panic!("saved CW receive controls rejected"),
    };
    assert!(restored.word() == controls.word());

    put(&mut bytes, 4, 21);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    let mut invalid = state;
    invalid.words[7] |= 6 << 13;
    assert!(!invalid.valid());

    let mut old = encode(fixture(), 1100);
    put(&mut old, 4, 21);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));
    assert!(snapshot(&old).words[7] >> 4 == 0);
};

const _: () = {
    let mut state = fixture();
    state.words[10] = 6_250;
    state.words[14] = 10;
    state.words[17] = 500_000;
    state.words[22] = crate::steps::THIRD;
    state.words[109] = 5
        | (crate::steps::cw_encode(9) << 8)
        | (crate::steps::cw_encode(23) << 13);

    state.words[112] = match crate::profile::Tx::Minus(600_000).word() {
        Ok(word) => word,
        Err(_) => panic!("route fixture rejected"),
    };

    assert!(state.valid());
    assert!(state.extended_steps());

    let mut bytes = encode(state, 1500);
    assert!(word(&bytes, 4) == 30);
    assert!(word(&bytes, 8) == 448);
    assert!(valid(&bytes, false));

    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));

    let restored = snapshot(&bytes);
    let mut index = 0;

    while index < state.words.len() {
        assert!(restored.words[index] == state.words[index]);
        index += 1;
    }

    put(&mut bytes, 4, 29);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    let mut bad = fixture();
    bad.words[109] |= 1 << 18;
    assert!(!bad.valid());

    bad = fixture();
    bad.words[109] |= 31 << 8;
    assert!(!bad.valid());

    bad = fixture();
    bad.words[109] |= 31 << 13;
    assert!(!bad.valid());

    let mut ordinary = fixture();
    ordinary.words[10] = 25_000;
    assert!(!ordinary.extended_steps());
    let standard = encode(ordinary, 1501);
    assert!(word(&standard, 4) == 29);

    let mut choice = 0;
    while choice < crate::steps::COUNT {
        let mut selected = fixture();
        selected.words[10] = crate::steps::at(choice);
        selected.words[17] = crate::steps::at(choice);

        let encoded = encode(selected, choice);
        let decoded = snapshot(&encoded);

        assert!(decoded.words[10] == selected.words[10]);
        assert!(decoded.words[17] == selected.words[17]);

        choice += 1;
    }
};

const fn historical_fixture(
    state: Snapshot,
    version: u32,
    generation: u32,
) -> [u8; 512] {
    assert!(version >= 2 && version <= 7);

    let length = if version <= 4 {
        384
    } else if version == 5 {
        432
    } else {
        448
    };

    let mut bytes = [255u8; 512];
    put(&mut bytes, 0, MAGIC);
    put(&mut bytes, 4, version);
    put(&mut bytes, 8, length);
    put(&mut bytes, 12, generation);

    let mut index = 0;
    while index < length as usize / 4 {
        let value = if (index == 6 && version < 3)
            || (index == 7 && version < 4)
            || (index == 109 && version < 7)
            || index >= 110
        {
            0
        } else {
            state.words[index]
        };

        put(&mut bytes, 32 + index * 4, value);
        index += 1;
    }

    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    put(&mut bytes, 508, COMMIT);
    bytes
}

/// Construct the format-1 header and its 256-byte linear payload explicitly: sixteen global words followed by sixteen unnamed twelve-byte channels. The CRC and commit occupy their fixed record locations.
const fn legacy_fixture(generation: u32) -> [u8; 512] {
    let state = fixture();
    let mut bytes = [255u8; 512];
    put(&mut bytes, 0, MAGIC);
    put(&mut bytes, 4, 1);
    put(&mut bytes, 8, 256);
    put(&mut bytes, 12, generation);

    let mut index = 0;
    while index < 16 {
        put(&mut bytes, 32 + index * 4, state.words[index]);
        index += 1;
    }

    let mut slot = 0;
    while slot < 16 {
        let source = 16 + slot * 5;
        let target = 32 + (16 + slot * 3) * 4;
        put(&mut bytes, target, state.words[source]);
        put(&mut bytes, target + 4, state.words[source + 1]);
        put(&mut bytes, target + 8, state.words[source + 2]);
        slot += 1;
    }

    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    put(&mut bytes, 508, COMMIT);
    bytes
}

// The same record checks run with and without the Spectrum implementation. A missing runtime module must not change the persistent field vocabulary.
const _: () = {
    let mut state = fixture();
    let mut preferences = crate::app::preferences::Preferences::new();
    preferences.spectrum = true;
    preferences.spectrum_step = 2;
    preferences.spectrum_rssi = 304;
    preferences.spectrum_noise = 48;
    preferences.write(&mut state.words);

    let mut saved = encode(state, 123);
    put(&mut saved, 508, COMMIT);
    assert!(valid(&saved, true));
    assert!(word(&saved, 4) == 29 && word(&saved, 8) == 448);

    let loaded = snapshot(&saved);
    let mut index = 0;
    while index < state.words.len() {
        assert!(loaded.words[index] == state.words[index]);
        index += 1;
    }

    let checked = match crate::app::preferences::Preferences::read(&loaded.words) {
        Some(value) => value,
        None => panic!("retained Spectrum preferences rejected"),
    };
    assert!(checked.spectrum);
    assert!(checked.spectrum_step == 2);
    assert!(checked.spectrum_rssi == 304);
    assert!(checked.spectrum_noise == 48);

    let mut resaved = encode(loaded, 123);
    put(&mut resaved, 508, COMMIT);
    index = 0;
    while index < saved.len() {
        assert!(resaved[index] == saved[index]);
        index += 1;
    }
};

// Payload conversion is exercised against the current RAM field rules and the complete committed journal record.
const _: () = {
    use super::profile_layout::{
        pack, unpack, CHANNEL_BYTES, CHANNEL_START, PAYLOAD_BYTES, VFO_START,
    };
    use crate::profile::{Profile, Tune, Tx};

    let mut state = fixture();
    state.words[7] = 13;
    state.words[109] = 5;
    state.words[104] = 2;
    state.words[105] = 304;
    state.words[106] = 48;
    state.words[107] = 1;
    state.words[11] = 1;
    state.words[14] = 100_000;

    let mut slot = 0;
    while slot < 16 {
        let at = 16 + slot * 5;
        state.words[at] = if slot & 1 == 0 {
            145_500_000 + slot as u32 * 12_500
        } else {
            433_500_000 + slot as u32 * 12_500
        };
        state.words[at + 1] = if slot % 3 == 0 { 25_000 } else { 12_500 };
        state.words[at + 2] = (slot & 1) as u32;
        state.words[at + 3] = u32::from_le_bytes(*b"PACK");
        state.words[at + 4] = u32::from_le_bytes([
            b'A' + slot as u8, b' ', b' ', b' ',
        ]);
        slot += 1;
    }
    assert!(state.valid());

    let mut packed = [0xA5u8; PAYLOAD_BYTES];
    assert!(pack(&state, &mut packed));
    let restored = match unpack(&packed) {
        Some(value) => value,
        None => panic!("packed full bank rejected"),
    };

    let mut index = 0;
    while index < state.words.len() {
        assert!(restored.words[index] == state.words[index]);
        index += 1;
    }

    let mut repeated = [0u8; PAYLOAD_BYTES];
    assert!(pack(&restored, &mut repeated));
    index = 0;
    while index < PAYLOAD_BYTES {
        assert!(repeated[index] == packed[index]);
        index += 1;
    }

    // The journal wraps the packed payload with its independent commit.
    let mut record = encode(restored, 123);
    put(&mut record, 508, COMMIT);
    assert!(word(&record, 4) == 29);
    assert!(word(&record, 8) == 448);
    assert!(valid(&record, true));

    let loaded = snapshot(&record);
    assert!(pack(&loaded, &mut repeated));
    index = 0;
    while index < PAYLOAD_BYTES {
        assert!(repeated[index] == packed[index]);
        index += 1;
    }

    // Invalid input leaves the caller's output buffer unchanged.
    let mut invalid = state;
    invalid.words[8] = 630_000_000;
    let mut untouched = [0xA5u8; PAYLOAD_BYTES];
    assert!(!pack(&invalid, &mut untouched));
    index = 0;
    while index < PAYLOAD_BYTES {
        assert!(untouched[index] == 0xA5);
        index += 1;
    }

    let mut bad = packed;
    bad[0] = 2;
    assert!(unpack(&bad).is_none());

    bad = packed;
    bad[VFO_START + 3] |= 0xA0;
    assert!(unpack(&bad).is_none());

    bad = packed;
    bad[CHANNEL_START + 12] = 0;
    assert!(unpack(&bad).is_none());

    bad = packed;
    bad[CHANNEL_START + 8] = 1;
    assert!(unpack(&bad).is_none());

    // Packed channel conversion preserves each checked route value, including split and RX-only, without reducing it to a receive-only tuning tuple.
    let routes = [
        Tx::Plus(600_000),
        Tx::Minus(600_000),
        Tx::Split(433_500_000),
        Tx::ReceiveOnly,
    ];
    let mut route = 0;
    while route < routes.len() {
        let profile = Profile {
            tune: Tune {
                frequency: state.words[16],
                step: state.words[17],
                am: false, narrow: state.words[18] != 0,
            },
            transmit: routes[route],
        };
        let words = match profile.encode() {
            Ok(words) => words,
            Err(_) => panic!("extended channel fixture rejected"),
        };

        bad = packed;
        let mut word_index = 0;
        while word_index < words.len() {
            let bytes = words[word_index].to_le_bytes();
            let mut byte = 0;
            while byte < 4 {
                bad[CHANNEL_START + word_index * 4 + byte] = bytes[byte];
                byte += 1;
            }
            word_index += 1;
        }
        let decoded = match unpack(&bad) {
            Some(state) => state,
            None => panic!("packed channel route rejected"),
        };
        assert!(decoded.words[114] == words[1]);
        route += 1;
    }

    // Empty slots must be entirely zero, including their name bytes.
    let mut empty = state;
    index = 16;
    while index < 96 {
        empty.words[index] = 0;
        index += 1;
    }
    assert!(pack(&empty, &mut repeated));
    assert!(unpack(&repeated).is_some());

    slot = 0;
    while slot < 16 {
        let mut byte = 0;
        while byte < CHANNEL_BYTES {
            assert!(repeated[CHANNEL_START + slot * CHANNEL_BYTES + byte] == 0);
            byte += 1;
        }
        slot += 1;
    }

    repeated[PAYLOAD_BYTES - 1] = b' ';
    assert!(unpack(&repeated).is_none());
};

const _: () = {
    // Every admitted old format migrates with HAM enabled. Migration is representational only: the original record stays unchanged.
    let mut source = fixture();
    source.words[6] = 0x010304;
    source.words[7] = 4;
    source.words[109] = 5;

    let mut version = 1;
    while version <= 7 {
        let old = if version == 1 {
            legacy_fixture(100 + version)
        } else {
            historical_fixture(source, version, 100 + version)
        };

        assert!(valid(&old, true));
        assert!(Meta::inspect(&old).version == version);

        let loaded = snapshot(&old);
        assert!(loaded.valid());
        assert!(loaded.words[110] == 0);

        let mut current = encode(loaded, 200 + version);
        assert!(valid(&current, false));
        assert!(!valid(&current, true));
        put(&mut current, 508, COMMIT);
        assert!(valid(&current, true));
        assert!(Meta::inspect(&current).version == 29);

        let restored = snapshot(&current);
        let mut index = 0;
        while index < loaded.words.len() {
            assert!(loaded.words[index] == restored.words[index]);
            index += 1;
        }
        assert!(valid(&old, true));
        version += 1;
    }

    let old = historical_fixture(fixture(), 7, 40);
    let previous = Meta::inspect(&old);
    let mut disabled = snapshot(&old);
    disabled.words[110] = 1;
    assert!(disabled.valid());

    let mut saved = encode(disabled, 41);
    assert!(valid(&saved, false));
    assert!(matches!(choose(previous, Meta::inspect(&saved)), Ok(Some(0))));

    put(&mut saved, 508, COMMIT);
    assert!(valid(&saved, true));
    assert!(matches!(choose(previous, Meta::inspect(&saved)), Ok(Some(1))));
    assert!(snapshot(&saved).words[110] == 1);
    assert!(snapshot(&old).words[110] == 0);

    // HAM disable is global word 22 at payload byte 88, not the old linear Snapshot offset. It remains inside the payload CRC.
    assert!(word(&saved, 32 + 88) == 1);

    let mut enabled = snapshot(&saved);
    enabled.words[110] = 0;
    assert!(enabled.valid());
    let mut reenabled = encode(enabled, 42);
    put(&mut reenabled, 508, COMMIT);
    assert!(valid(&reenabled, true));
    assert!(snapshot(&reenabled).words[110] == 0);

    let mut invalid = disabled;
    invalid.words[110] |= 1 << 22;
    assert!(!invalid.valid());

    // Global word 22 assigns HAM bit zero and VOX bits 1..21. A recomputed CRC cannot admit reserved bits 22..31.
    let mut bad = saved;
    put(&mut bad, 32 + 88, disabled.words[110] | (1 << 22));
    let crc = checksum(&bad);
    put(&mut bad, 504, crc);
    assert!(!valid(&bad, true));

    // The linear-format validator rejects nonzero reserved global words even when the CRC matches the modified body.
    version = 6;
    while version <= 7 {
        bad = historical_fixture(fixture(), version, 50);
        put(&mut bad, 472, 1);
        let crc = checksum(&bad);
        put(&mut bad, 504, crc);
        assert!(!valid(&bad, true));
        version += 1;
    }

    // Current records accept the checked channel route. Relabeling the payload as format 9 must fail because that contract requires simplex channels.
    bad = saved;
    put(
        &mut bad,
        32 + super::profile_layout::CHANNEL_START + 4,
        4 << 26,
    );
    let crc = checksum(&bad);
    put(&mut bad, 504, crc);
    assert!(valid(&bad, true));

    put(&mut bad, 4, 9);
    let crc = checksum(&bad);
    put(&mut bad, 504, crc);
    assert!(!valid(&bad, true));

    bad = saved;
    put(
        &mut bad,
        32 + super::profile_layout::CHANNEL_START + 8,
        1,
    );
    let crc = checksum(&bad);
    put(&mut bad, 504, crc);
    assert!(!valid(&bad, true));

    // Exact payload length is checked before reading or changing bytes.
    let mut short = [0xA5u8; 447];
    let mut long = [0xA5u8; 449];
    assert!(!super::profile_layout::pack(&disabled, &mut short));
    assert!(!super::profile_layout::pack(&disabled, &mut long));
    assert!(super::profile_layout::unpack(&short).is_none());
    assert!(super::profile_layout::unpack(&long).is_none());

    let mut index = 0;
    while index < short.len() {
        assert!(short[index] == 0xA5);
        index += 1;
    }
    index = 0;
    while index < long.len() {
        assert!(long[index] == 0xA5);
        index += 1;
    }
};

const _: () = {
    assert!(core::mem::size_of::<Snapshot>() == 592);
    assert!(super::profile_layout::PAYLOAD_BYTES == 448);
    assert!(32 + super::profile_layout::PAYLOAD_BYTES <= 504);

    let state = fixture();
    assert!(state.valid());

    let mut direct = [0u8; 512];
    encode_into(&mut direct, &state, 42);
    let returned = encode(state, 42);
    let mut index = 0;
    while index < 512 {
        assert!(direct[index] == returned[index]);
        index += 1;
    }
    assert!(word(&direct, 4) == 29);
    assert!(word(&direct, 8) == 448);
    assert!(valid(&direct, false));
    assert!(!valid(&direct, true));

    let legacy = legacy_fixture(7);
    assert!(owned(&legacy));
    assert!(valid(&legacy, true));
    assert!(Meta::inspect(&legacy).version == 1);

    let migrated = snapshot(&legacy);
    assert!(migrated.valid());
    assert!(migrated.words[16] == 145_500_000);
    assert!(migrated.words[21] == 433_500_000);
    assert!(migrated.words[23] == 1);
    assert!(migrated.words[19] == 0x2020_2020);
    assert!(migrated.words[20] == 0x2020_2020);
    assert!(migrated.words[24] == 0x2020_2020);
    assert!(migrated.words[26] == 0);
    assert!(migrated.words[29] == 0);

    let mut next = encode(migrated, 8);
    let previous = Meta::inspect(&legacy);
    assert!(matches!(choose(previous, Meta::inspect(&next)), Ok(Some(0))));
    put(&mut next, 508, COMMIT);
    assert!(valid(&next, true));
    assert!(Meta::inspect(&next).version == 29);
    assert!(matches!(choose(previous, Meta::inspect(&next)), Ok(Some(1))));

    let roundtrip = snapshot(&next);
    index = 0;
    while index < 96 {
        assert!(roundtrip.words[index] == migrated.words[index]);
        index += 1;
    }

    let named = encode(state, 9);
    let restored_names = snapshot(&named);
    assert!(restored_names.words[19] == state.words[19]);
    assert!(restored_names.words[24] == state.words[24]);

    let v2 = historical_fixture(state, 2, 10);
    assert!(valid(&v2, true));
    assert!(Meta::inspect(&v2).version == 2);
    let v2_state = snapshot(&v2);
    assert!(v2_state.words[6] == 0);
    assert!(matches!(
        crate::app::sound::Settings::decode(v2_state.words[6]),
        Some(crate::app::sound::Settings { roger: 0, permit: 0, boot: true }),
    ));

    let mut audio_state = state;
    audio_state.words[6] = 0x010304;
    assert!(audio_state.valid());
    let mut audio_record = encode(audio_state, 11);
    put(&mut audio_record, 508, COMMIT);
    assert!(valid(&audio_record, true));
    assert!(snapshot(&audio_record).words[6] == 0x010304);

    let mut invalid_audio = audio_state;
    invalid_audio.words[6] = crate::app::sound::ROGER_COUNT;
    assert!(!invalid_audio.valid());

    invalid_audio.words[6] = crate::app::sound::PERMIT_COUNT << 8;
    assert!(!invalid_audio.valid());

    put(&mut audio_record, 4, 2);
    let wrong_crc = checksum(&audio_record);
    put(&mut audio_record, 504, wrong_crc);
    assert!(!valid(&audio_record, true));

    let v3 = historical_fixture(state, 3, 12);
    assert!(valid(&v3, true));
    assert!(Meta::inspect(&v3).version == 3);
    assert!(snapshot(&v3).words[7] == 0);

    let mut powered = state;
    powered.words[7] = 4;
    assert!(powered.valid());
    let mut powered_record = encode(powered, 13);
    put(&mut powered_record, 508, COMMIT);
    assert!(valid(&powered_record, true));
    assert!(snapshot(&powered_record).words[7] == 4);

    put(&mut powered_record, 4, 3);
    let old_version_crc = checksum(&powered_record);
    put(&mut powered_record, 504, old_version_crc);
    assert!(!valid(&powered_record, true));
    powered.words[7] = 14;
    assert!(!powered.valid());

    let v5 = historical_fixture(state, 5, 14);
    assert!(valid(&v5, true));
    assert!(Meta::inspect(&v5).version == 5);

    let v5_loaded = snapshot(&v5);
    assert!(v5_loaded.words[108] == crate::app::appearance::Settings::new().word());

    let mut customized = state;
    let mut appearance = crate::app::appearance::Settings::new();
    appearance.tx_visual = 2;
    appearance.beeps = 3;
    customized.words[108] = appearance.word();

    let mut customized_record = encode(customized, 15);
    put(&mut customized_record, 508, COMMIT);
    assert!(valid(&customized_record, true));
    assert!(snapshot(&customized_record).words[108] == appearance.word());

    customized.words[109] = 6;
    assert!(!customized.valid());

    // Format 6 requires payload word 109 to be zero.
    let v6 = historical_fixture(state, 6, 16);

    assert!(valid(&v6, true));
    assert!(Meta::inspect(&v6).version == 6);
    assert!(snapshot(&v6).words[109] == 1);

    let mut options = state;
    options.words[7] = 13;
    options.words[109] = 5;

    assert!(options.valid());

    let mut options_record = encode(options, 17);
    put(&mut options_record, 508, COMMIT);

    assert!(valid(&options_record, true));
    assert!(Meta::inspect(&options_record).version == 29);
    assert!(snapshot(&options_record).words[7] == 13);
    assert!(snapshot(&options_record).words[109] == 5);

    // Format 6 requires its timeout position to be zero, regardless of CRC.
    let mut disguised = options_record;
    put(&mut disguised, 4, 6);
    let disguised_crc = checksum(&disguised);
    put(&mut disguised, 504, disguised_crc);
    assert!(!valid(&disguised, true));

    options.words[7] = 14;
    assert!(!options.valid());

    options.words[7] = 0;
    options.words[109] = 6;
    assert!(!options.valid());

    let mut unknown = legacy;
    put(&mut unknown, 4, 34);
    assert!(!owned(&unknown));
    assert!(!Meta::inspect(&unknown).reclaimable());
    assert!(!valid(&unknown, true));

    let mut wrong_length = legacy;
    put(&mut wrong_length, 8, 384);
    assert!(!owned(&wrong_length));

    let mut invalid = state;
    invalid.words[19] = 0;
    assert!(!invalid.valid());
    invalid = state;
    invalid.words[19] = 0x8080_8080;
    assert!(!invalid.valid());
    invalid = state;
    invalid.words[29] = 0x2020_2020;
    assert!(!invalid.valid());
    invalid = state;
    invalid.words[0] = 2;
    assert!(!invalid.valid());
    invalid = state;
    invalid.words[9] = 146_000_000;
    assert!(!invalid.valid());

    let prepared = encode(migrated, 8);
    let mut prefix = [255u8; 512];
    index = 0;
    while index < 508 {
        prefix[index] = prepared[index];
        assert!(!valid(&prefix, true));
        assert!(matches!(choose(previous, Meta::inspect(&prefix)), Ok(Some(0))));
        index += 1;
    }
    assert!(valid(&prefix, false));

    let marker = COMMIT.to_le_bytes();
    index = 0;
    while index < 3 {
        prefix[508 + index] = marker[index];
        assert!(!valid(&prefix, true));
        assert!(matches!(choose(previous, Meta::inspect(&prefix)), Ok(Some(0))));
        index += 1;
    }
    prefix[511] = marker[3];
    assert!(valid(&prefix, true));
    assert!(matches!(choose(previous, Meta::inspect(&prefix)), Ok(Some(1))));

    let mut corrupted = next;
    corrupted[32] ^= 1;
    assert!(owned(&corrupted));
    assert!(!valid(&corrupted, true));
    assert!(matches!(choose(previous, Meta::inspect(&corrupted)), Ok(Some(0))));

    let mut erase_interrupted = next;
    index = 0;
    while index < 512 {
        erase_interrupted[index] = 255;
        assert!(matches!(choose(previous, Meta::inspect(&erase_interrupted)), Ok(Some(0))));
        index += 1;
    }
    assert!(Meta::inspect(&erase_interrupted).reclaimable());

    let mut last = encode(state, u32::MAX);
    put(&mut last, 508, COMMIT);
    let mut wrapped = encode(state, 0);
    put(&mut wrapped, 508, COMMIT);
    assert!(matches!(choose(Meta::inspect(&last), Meta::inspect(&wrapped)), Ok(Some(1))));

    let a = Meta { valid: true, generation: 1, crc: 10, ..Meta::unknown() };
    let b = Meta { valid: true, generation: 1, crc: 11, ..Meta::unknown() };
    assert!(matches!(choose(a, b), Err(604)));
    let half = Meta { generation: 0x8000_0001, ..b };
    assert!(matches!(choose(a, half), Err(604)));
};

/// Exercise saved DW, compatibility defaults, and reserved-field rejection.
const fn check_saved_dual_watch() {
    let mut version = 1;
    while version <= 14 {
        let mut bytes = if version == 1 {
            legacy_fixture(200 + version)
        } else if version <= 7 {
            historical_fixture(fixture(), version, 200 + version)
        } else {
            let mut packed = encode(fixture(), 200 + version);
            put(&mut packed, 4, version);
            let crc = checksum(&packed);
            put(&mut packed, 504, crc);
            put(&mut packed, 508, COMMIT);
            packed
        };

        assert!(valid(&bytes, true));
        let loaded = snapshot(&bytes);
        assert!(loaded.words[111] == 0);

        // Assigned fields cannot be introduced into a stricter format merely by recalculating its CRC.
        if version >= 6 {
            let selection_at = if version <= 7 { 476 } else { 124 };
            put(&mut bytes, selection_at, 1);
            let crc = checksum(&bytes);
            put(&mut bytes, 504, crc);
            assert!(!valid(&bytes, true));
        }

        version += 1;
    }

    let mut state = fixture();
    state.words[110] = 1;
    state.words[111] = 1;
    state.words[130] = crate::ctcss::pair(0x8013, 0xC015);
    state.words[132] = crate::ctcss::pair(1000, 885);
    assert!(state.valid());

    let mut off = encode(fixture(), 300);
    put(&mut off, 508, COMMIT);
    let previous = Meta::inspect(&off);

    let mut on = encode(state, 301);
    assert!(valid(&on, false));
    assert!(!valid(&on, true));
    assert!(matches!(choose(previous, Meta::inspect(&on)), Ok(Some(0))));

    put(&mut on, 508, COMMIT);
    assert!(valid(&on, true));
    assert!(word(&on, 4) == 29);
    assert!(word(&on, 8) == 448);
    assert!(word(&on, 124) == 1);
    assert!(matches!(choose(previous, Meta::inspect(&on)), Ok(Some(1))));

    let loaded = snapshot(&on);
    let mut index = 0;
    while index < state.words.len() {
        assert!(loaded.words[index] == state.words[index]);
        index += 1;
    }

    let mut disabled = loaded;
    disabled.words[111] = 0;
    let encoded = encode(disabled, 302);
    assert!(valid(&encoded, false));
    assert!(snapshot(&encoded).words[111] == 0);
    assert!(snapshot(&encoded).words[110] == 1);

    state.words[111] = 0x6000_0000;
    assert!(!state.valid());

    let mut malformed = on;
    put(&mut malformed, 124, 0x6000_0000);
    let crc = checksum(&malformed);
    put(&mut malformed, 504, crc);
    assert!(!valid(&malformed, true));
}

const _: () = check_saved_dual_watch();

const _: () = {
    let mut selection = 0;
    while selection < 4 {
        let voice = match crate::voice::Settings::decode(selection) {
            Some(value) => value,
            None => panic!("voice settings fixture rejected"),
        };
        let mut state = fixture();
        state.words[6] |= voice.word() << 24;
        assert!(state.valid());

        let mut bytes = encode(state, 1300 + selection);
        assert!(word(&bytes, 4) == 29 && word(&bytes, 8) == 448);
        put(&mut bytes, 508, COMMIT);
        assert!(valid(&bytes, true));
        let loaded = snapshot(&bytes);
        assert!(loaded.words[6] == state.words[6]);

        put(&mut bytes, 4, 23);
        let crc = checksum(&bytes);
        put(&mut bytes, 504, crc);
        assert!(valid(&bytes, true) == (selection == 0));

        selection += 1;
    }

    let mut reserved = fixture();
    reserved.words[6] |= 1 << 31;
    assert!(!reserved.valid());
};

const _: () = {
    let mut choices = crate::vox::Settings::new();
    assert!(choices.word() == 0);
    choices.enabled = true;
    choices.threshold = 37;
    choices.hang = 10;

    let mut state = fixture();
    state.words[110] = 1 | (choices.word() << 1);
    assert!(state.valid());

    let mut bytes = encode(state, 1201);
    assert!(word(&bytes, 4) == 29 && word(&bytes, 8) == 448);
    assert!(valid(&bytes, false));
    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));
    let loaded = snapshot(&bytes);
    assert!(loaded.words[110] & 1 == 1);
    let restored = match crate::vox::Settings::decode(loaded.words[110] >> 1) {
        Some(value) => value,
        None => panic!("saved VOX choices rejected"),
    };
    assert!(restored.enabled && restored.threshold == 37 && restored.hang == 10);

    // A current checked extension cannot be assigned to format 22 by CRC.
    put(&mut bytes, 4, 22);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    // Both historical HAM states retain independent VOX defaults.
    let mut ham = 0;
    while ham < 2 {
        let mut old_state = fixture();
        old_state.words[110] = ham;
        let mut old = encode(old_state, 1200);
        put(&mut old, 4, 22);
        let crc = checksum(&old);
        put(&mut old, 504, crc);
        put(&mut old, 508, COMMIT);
        assert!(valid(&old, true));
        let old = snapshot(&old);
        assert!(old.words[110] & 1 == ham);
        let vox = match crate::vox::Settings::decode(old.words[110] >> 1) {
            Some(value) => value,
            None => panic!("historical VOX defaults rejected"),
        };
        assert!(!vox.enabled && vox.threshold == 128 && vox.hang == 3);
        ham += 1;
    }

    let mut reserved = state;
    reserved.words[110] |= 1 << 22;
    assert!(!reserved.valid());

    // Choice restoration is data only, not a retained automatic TX request.
    let session = crate::vox::Session::new();
    assert!(!session.qualified() && !session.requested(0));
};

const _: () = {
    let mut state = fixture();
    state.words[8] = 118_025_000;
    state.words[11] = 3;
    state.words[16] = 118_025_000;
    state.words[18] = 2;
    state.words[130] = crate::ctcss::pair(0x8013, 885);
    assert!(state.valid());
    assert!(!state.legacy());

    let mut bytes = encode(state, 401);
    assert!(valid(&bytes, false));
    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));
    let loaded = snapshot(&bytes);
    let mut index = 0;
    while index < state.words.len() {
        assert!(loaded.words[index] == state.words[index]);
        index += 1;
    }

    // Correct CRC does not grant AM or extended RX to a format-15 record.
    put(&mut bytes, 4, 15);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    let mut old = encode(fixture(), 400);
    put(&mut old, 4, 15);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));
    assert!(snapshot(&old).legacy());

    // CW alone is valid. AM and CW cannot share one VFO modulation.
    state.words[11] = 4;
    assert!(state.valid());
    state.words[11] = 5;
    assert!(state.valid());
    state.words[11] = 6;
    assert!(!state.valid());
    state.words[11] = 7;
    assert!(!state.valid());

    // Bit three remains outside the assigned VFO flag vocabulary.
    state.words[11] = 8;
    assert!(!state.valid());
};

const _: () = {
    let mut state = fixture();
    state.words[8] = 50_000_000;
    state.words[11] = 2;
    state.words[12] = 629_999_990;
    state.words[13] = 250_000_000;
    state.words[15] = 3;
    state.words[16] = 350_000_000;
    state.words[18] = 1;
    state.words[100] = 280_000_000;
    state.words[101] = 629_999_990;
    assert!(state.valid());
    assert!(!state.rx16());
    assert!(!state.legacy());

    let mut saved = encode(state, 501);
    assert!(valid(&saved, false));
    put(&mut saved, 508, COMMIT);
    assert!(valid(&saved, true));
    assert!(word(&saved, 4) == 29);

    let restored = snapshot(&saved);
    let mut index = 0;
    while index < state.words.len() {
        assert!(restored.words[index] == state.words[index]);
        index += 1;
    }

    let mut disguised = saved;
    put(&mut disguised, 4, 16);
    let crc = checksum(&disguised);
    put(&mut disguised, 504, crc);
    assert!(!valid(&disguised, true));

    // A genuine format-16 AM record remains readable without a migration write.
    let mut old_state = fixture();
    old_state.words[8] = 118_025_000;
    old_state.words[11] = 3;
    assert!(old_state.rx16());
    let mut old = encode(old_state, 500);
    put(&mut old, 4, 16);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));
    assert!(snapshot(&old).words[11] == 3);

    // Each frequency-bearing region participates in format-16 admission.
    let positions = [8usize, 9, 12, 13, 16, 21, 100, 101];
    index = 0;
    while index < positions.len() {
        let mut altered = old_state;
        altered.words[positions[index]] = 500_000_000;
        assert!(!altered.rx16());
        index += 1;
    }
};

const _: () = {
    let mut state = fixture();
    state.words[8] = 1_000_000_000;
    state.words[9] = 145_500_000;
    state.words[11] = 3;
    state.words[16] = 1_300_000_000;
    state.words[18] = 2;
    state.words[100] = 840_000_000;
    state.words[101] = 1_300_000_000;
    assert!(state.valid());
    assert!(!state.rx17());

    let mut bytes = encode(state, 601);
    assert!(valid(&bytes, false));
    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));
    let restored = snapshot(&bytes);
    let mut index = 0;
    while index < state.words.len() {
        assert!(restored.words[index] == state.words[index]);
        index += 1;
    }

    // A correct CRC cannot extend a historical record's RX vocabulary.
    put(&mut bytes, 4, 17);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    let mut old_state = fixture();
    old_state.words[8] = 250_000_000;
    old_state.words[11] = 2;
    let mut old = encode(old_state, 600);
    put(&mut old, 4, 17);
    let crc = checksum(&old);
    put(&mut old, 504, crc);
    put(&mut old, 508, COMMIT);
    assert!(valid(&old, true));
    assert!(snapshot(&old).words[8] == 250_000_000);
    assert!(snapshot(&old).words[11] == 2);
};

const _: () = {
    let mut settings = crate::slope::Settings::new();
    settings.enabled = true;
    settings.upper = true;
    settings.delta = 40;
    settings.narrow = true;

    let mut state = fixture();
    state.words[11] = 2;
    state.words[111] = 1 | ((settings.word() as u32) << 1);
    assert!(state.valid());

    let mut bytes = encode(state, 801);
    assert!(valid(&bytes, false));
    put(&mut bytes, 508, COMMIT);
    assert!(valid(&bytes, true));
    let loaded = snapshot(&bytes);
    let mut index = 0;
    while index < state.words.len() {
        assert!(state.words[index] == loaded.words[index]);
        index += 1;
    }
    assert!(loaded.words[111] & 1 == 1);

    let restored = match crate::slope::Settings::decode(loaded.words[111] >> 1) {
        Some(value) => value,
        None => panic!("saved SlopeCast rejected"),
    };
    assert!(restored.enabled && restored.upper && restored.narrow);
    assert!(restored.delta == 40);

    put(&mut bytes, 4, 18);
    let crc = checksum(&bytes);
    put(&mut bytes, 504, crc);
    assert!(!valid(&bytes, true));

    // Both historical DW states load with SlopeCast disabled.
    let mut dual = 0;
    while dual < 2 {
        let mut old_state = fixture();
        old_state.words[111] = dual;
        let mut old = encode(old_state, 800);
        put(&mut old, 4, 18);
        let crc = checksum(&old);
        put(&mut old, 504, crc);
        put(&mut old, 508, COMMIT);
        assert!(valid(&old, true));
        let old = snapshot(&old);
        let settings = match crate::slope::Settings::decode(old.words[111] >> 1) {
            Some(value) => value,
            None => panic!("historical SlopeCast defaults rejected"),
        };
        assert!(!settings.enabled && settings.delta == 50);
        assert!(old.words[111] & 1 == dual);
        dual += 1;
    }
};

