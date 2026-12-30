//! Station identification settings and short packet encoders.
//! The identification number is an unsigned sixteen-bit value shared by the MDC1200 and Trakt formats. Zero denotes an unassigned station and cannot produce an identification packet. The complete numeric range 1..65535 is independent of decimal display formatting.
//! Identification is an optional end-of-transmission voice selection. It does not replace the stored Roger preference. The transmitter owns selection between the two tails, remaining timeout admission, physical release qualification and final RF shutdown.
//! The compact TID16 body contains two FIFO words. Word zero is the station number. Word one is the reflected CRC16 of a fixed protocol discriminator and the little-endian station number. The discriminator is implicit and consumes no additional transmitted payload bytes. A dedicated hardware synchronization word separates this format from the longer message and status transports.
//! MDC1200 uses a single ANI codeword with operation 01, argument 00, a big-endian unit number, little-endian reflected CRC16 and zero status. Seven information bytes and seven convolutional parity bytes are interleaved into 112 bits before differential line encoding.
//! All packet construction uses fixed arrays and integer operations. No waveform samples, allocation, hardware register access, automatic acknowledgement or retransmission state belongs to this module.

pub(crate) const OFF: u8 = 0;
pub(crate) const MDC: u8 = 1;
pub(crate) const TID: u8 = 2;

pub(crate) const TID_SYNC: [u16; 2] = [0xD391, 0x6CA5];

pub(crate) const MDC_BYTES: usize = 22;
pub(crate) const MDC_WORDS: usize = MDC_BYTES / 2;

/// Snapshot word five retains the squelch value in its low byte. The upper fields store the station number in bits 8..23, transmit selection in bits 24..25 and TID16 reception enable in bit 26. Bits 27..31 remain reserved. All-zero extension disables both paths.
/// These are preferences only. Neither loading settings nor accepting a received station number may create a transmit request.
#[derive(Clone, Copy)]
pub(crate) struct Settings {
    pub(crate) number: u16,
    pub(crate) transmit: u8,
    pub(crate) receive: bool,
}

impl Settings {
    pub(crate) const fn new() -> Self {
        Self {
            number: 0,
            transmit: OFF,
            receive: false,
        }
    }

    pub(crate) const fn valid(self) -> bool {
        self.transmit <= TID
            && (self.transmit == OFF || self.number != 0)
    }

    /// An unassigned number clears transmission selection without changing the independent receive preference.
    pub(crate) const fn set_number(&mut self, number: u16) {
        self.number = number;

        if number == 0 {
            self.transmit = OFF;
        }
    }

    pub(crate) const fn set_transmit(&mut self, selection: u8) -> bool {
        if selection > TID || (selection != OFF && self.number == 0) {
            return false;
        }

        self.transmit = selection;
        true
    }

    /// Return the nineteen-bit extension before placement above SQL.
    pub(crate) const fn word(self) -> u32 {
        assert!(self.valid());

        self.number as u32
            | ((self.transmit as u32) << 16)
            | ((self.receive as u32) << 18)
    }

    #[inline(never)]
    pub(crate) const fn decode(word: u32) -> Option<Self> {
        if word >> 19 != 0 {
            return None;
        }

        let settings = Self {
            number: word as u16,
            transmit: ((word >> 16) & 3) as u8,
            receive: word & (1 << 18) != 0,
        };

        if settings.valid() {
            Some(settings)
        } else {
            None
        }
    }
}

pub(crate) const fn name(selection: u8) -> &'static [u8] {
    match selection {
        OFF => b"OFF",
        MDC => b"MDC1200",
        TID => b"TID16",
        _ => b"INVALID",
    }
}

/// Four-byte reflected CRC16 with polynomial 8408, initial state zero and final inversion. The low byte of the input word is consumed first. The fixed iteration count avoids a table and a general slice walker.
#[inline(never)]
const fn crc32bits(mut data: u32) -> u16 {
    let mut crc = 0u16;
    let mut remaining = 32;

    while remaining != 0 {
        let feedback = (crc ^ data as u16) & 1;

        crc >>= 1;

        if feedback != 0 {
            crc ^= 0x8408;
        }

        data >>= 1;
        remaining -= 1;
    }

    !crc
}

/// The implicit discriminator is ASCII TI in little-endian byte order. The hardware synchronization registers carry the independent format marker. The checksum covers the discriminator followed by the ID.
pub(crate) const fn tid_crc(number: u16) -> u16 {
    crc32bits(0x4954 | ((number as u32) << 16))
}

pub(crate) const fn tid_encode(number: u16) -> Option<[u16; 2]> {
    if number == 0 {
        None
    } else {
        Some([number, tid_crc(number)])
    }
}

/// A valid checksum establishes packet integrity, not station identity. No received identifier is interpreted as a local command.
pub(crate) const fn tid_decode(words: [u16; 2]) -> Option<u16> {
    let number = words[0];

    if number != 0 && words[1] == tid_crc(number) {
        Some(number)
    } else {
        None
    }
}

/// Information and systematic parity for a single MDC1200 ANI codeword.
/// For each bit n the parity generator combines data positions n, n-2, n-5 and n-6. Bits enter least-significant first within each information byte. The seven-bit history starts cleared and spans byte boundaries. The zero status byte also passes through the parity generator.
const fn mdc_codeword(number: u16) -> [u8; 14] {
    let id = number.to_be_bytes();

    let data = u32::from_le_bytes([0x01, 0x00, id[0], id[1]]);
    let crc = crc32bits(data).to_le_bytes();

    let mut bytes = [
        0x01, 0x00, id[0], id[1], crc[0], crc[1], 0,
        0, 0, 0, 0, 0, 0, 0,
    ];

    let mut history = 0u8;
    let mut index = 0;

    while index < 7 {
        let value = bytes[index];
        let mut bit = 0;
        let mut parity = 0u8;

        while bit < 8 {
            history = (history << 1) | ((value >> bit) & 1);

            let encoded = (history
                ^ (history >> 2)
                ^ (history >> 5)
                ^ (history >> 6)) & 1;

            parity |= encoded << bit;
            bit += 1;
        }

        bytes[7 + index] = parity;
        index += 1;
    }

    bytes
}

/// Map seven consecutive source bits into positions separated by sixteen transmitted bits. The destination contains fourteen packed bytes rather than a temporary array of 112 single-bit elements.
/// For source position n the destination is (n % 7) * 16 + n / 7. The two bounded loops express that permutation directly without division or modulo in the inner loop.
const fn interleave(source: &[u8; 14]) -> [u8; 14] {
    let mut output = [0u8; 14];

    let mut column = 0usize;
    let mut input = 0usize;

    while column < 16 {
        let mut row = 0usize;

        while row < 7 {
            let bit = (source[input >> 3] >> (input & 7)) & 1;
            let destination = row * 16 + column;

            output[destination >> 3] |=
                bit << (7 - (destination & 7));

            input += 1;
            row += 1;
        }

        column += 1;
    }

    output
}

/// Construct a 176-bit software frame, including its three-byte leader and forty-bit synchronization sequence. The BK4829 hardware framing allowance is separate from this byte count.
/// Differential encoding compares adjacent source bits in transmission order. The inverted representation selects the modem polarity used by the Quansheng FFSK encoding convention. The first source bit is compared with zero; history is continuous across byte boundaries.
/// FIFO words use the first encoded byte in the low half. The transport owner is responsible for the physical modem configuration and timing.
#[inline(never)]
pub(crate) const fn mdc_encode(number: u16) -> Option<[u16; MDC_WORDS]> {
    if number == 0 {
        return None;
    }

    let payload = interleave(&mdc_codeword(number));

    let prefix = [
        0x00u8, 0x00, 0x00,
        0x07, 0x09, 0x2A, 0x44, 0x6F,
    ];

    let mut words = [0u16; MDC_WORDS];
    let mut previous = 0u8;
    let mut index = 0;

    while index < MDC_BYTES {
        let byte = if index < prefix.len() {
            prefix[index]
        } else {
            payload[index - prefix.len()]
        };

        let encoded = !(byte ^ (byte >> 1) ^ (previous << 7));

        words[index >> 1] |=
            (encoded as u16) << ((index & 1) * 8);

        previous = byte & 1;
        index += 1;
    }

    Some(words)
}

const _: () = {
    assert!(core::mem::size_of::<Settings>() == 4);
    assert!(core::mem::size_of::<[u16; MDC_WORDS]>() == 22);

    let defaults = Settings::new();

    assert!(defaults.valid());
    assert!(defaults.word() == 0);
    assert!(Settings::decode(0).is_some());
    assert!(Settings::decode(1 << 19).is_none());
    assert!(Settings::decode(3 << 16).is_none());
    assert!(Settings::decode(1 << 16).is_none());
    assert!(Settings::decode(2 << 16).is_none());
    assert!(Settings::decode(u32::MAX).is_none());

    let mut settings = Settings::new();

    assert!(!settings.set_transmit(MDC));
    assert!(!settings.set_transmit(TID));

    settings.set_number(1234);
    assert!(settings.set_transmit(MDC));
    assert!(settings.set_transmit(TID));
    assert!(!settings.set_transmit(3));

    settings.receive = true;

    let decoded = match Settings::decode(settings.word()) {
        Some(value) => value,
        None => panic!("identification choice rejected"),
    };

    assert!(decoded.number == 1234);
    assert!(decoded.transmit == TID);
    assert!(decoded.receive);

    settings.set_number(0);
    assert!(settings.transmit == OFF);
    assert!(settings.receive);

    assert!(!name(OFF).is_empty());
    assert!(!name(MDC).is_empty());
    assert!(!name(TID).is_empty());

    assert!(TID_SYNC[0] != TID_SYNC[1]);
    assert!(TID_SYNC[0] != 0x85CF);
    assert!(TID_SYNC[1] != 0xAB45);

    assert!(tid_encode(0).is_none());
    assert!(tid_decode([0, tid_crc(0)]).is_none());
    assert!(mdc_encode(0).is_none());

    let compact = match tid_encode(1234) {
        Some(words) => words,
        None => panic!("TID16 fixture rejected"),
    };

    assert!(matches!(tid_decode(compact), Some(1234)));

    let mut bit = 0;
    while bit < 32 {
        let mut damaged = compact;
        damaged[bit / 16] ^= 1 << (bit & 15);
        assert!(tid_decode(damaged).is_none());
        bit += 1;
    }

    // Independent MDC1200 reference vectors exercise checksum byte order and the systematic convolutional parity before interleaving.
    assert!(crc32bits(0x3412_8001) == 0x3E2E);
    assert!(crc32bits(0x2300_0001) == 0xF0DD);

    let expected = [
        0x01, 0x00, 0x00, 0x23, 0xDD, 0xF0, 0x00,
        0x65, 0x00, 0x00, 0x0F, 0x45, 0x1F, 0x21,
    ];

    let codeword = mdc_codeword(0x0023);
    let mut index = 0;

    while index < expected.len() {
        assert!(codeword[index] == expected[index]);
        index += 1;
    }

    let frame = match mdc_encode(0x0023) {
        Some(words) => words,
        None => panic!("MDC ANI fixture rejected"),
    };

    // Differential leader and synchronization bytes are independent of the station number and the parity generator.
    assert!(frame[0] == 0xFFFF);
    assert!(frame[1] == 0xFBFF);
    assert!(frame[2] == 0x4072);
    assert!(frame[3] == 0xA799);
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent MSB-first polynomial implementation with explicit input reflection and output reflection.
    fn reference_crc(bytes: [u8; 4]) -> u16 {
        let mut crc = 0u16;

        for byte in bytes {
            crc ^= (byte.reverse_bits() as u16) << 8;

            for _ in 0..8 {
                let high = crc & 0x8000 != 0;
                crc <<= 1;

                if high {
                    crc ^= 0x1021;
                }
            }
        }

        !crc.reverse_bits()
    }

    /// Reverse the differential representation one bit at a time. This deliberately does not use the encoder's byte equations.
    fn recover_frame(words: &[u16; MDC_WORDS]) -> [u8; MDC_BYTES] {
        let mut bytes = [0u8; MDC_BYTES];
        let mut previous = 0u8;

        for index in 0..MDC_BYTES {
            let encoded = words[index / 2].to_le_bytes()[index & 1];

            for bit in (0..8).rev() {
                let changed = 1 ^ ((encoded >> bit) & 1);
                let current = previous ^ changed;

                bytes[index] |= current << bit;
                previous = current;
            }
        }

        bytes
    }

    /// Read the transmitted matrix in row-major order and reconstruct the original least-significant-first information and parity bytes.
    fn recover_codeword(frame: &[u8; MDC_BYTES]) -> [u8; 14] {
        let mut decoded = [0u8; 14];

        for transmitted in 0..112 {
            let source = (transmitted % 16) * 7 + transmitted / 16;

            let bit = (frame[8 + transmitted / 8]
                >> (7 - transmitted % 8)) & 1;

            decoded[source / 8] |= bit << (source % 8);
        }

        decoded
    }

    /// Evaluate each parity position from the preceding information bits directly, without a running shift-register implementation.
    fn parity_valid(bytes: &[u8; 14]) -> bool {
        for index in 0..56usize {
            let mut expected = 0;

            for delay in [0usize, 2, 5, 6] {
                if index >= delay {
                    let source = index - delay;
                    expected ^= (bytes[source / 8] >> (source % 8)) & 1;
                }
            }

            let actual = (bytes[7 + index / 8] >> (index % 8)) & 1;

            if actual != expected {
                return false;
            }
        }

        true
    }

    #[test]
    fn every_station_number_roundtrips_through_tid16() {
        for number in 1..=u16::MAX {
            let words = tid_encode(number).unwrap();
            let id = number.to_le_bytes();

            assert_eq!(words[0], number);

            assert_eq!(
                words[1],
                reference_crc([b'T', b'I', id[0], id[1]]),
            );

            assert_eq!(tid_decode(words), Some(number));
        }

        assert!(tid_encode(0).is_none());
        assert!(tid_decode([0, tid_crc(0)]).is_none());
    }

    #[test]
    fn every_mdc_ani_number_survives_independent_decoding() {
        for number in 1..=u16::MAX {
            let words = mdc_encode(number).unwrap();
            let frame = recover_frame(&words);

            assert_eq!(
                &frame[..8],
                &[0, 0, 0, 0x07, 0x09, 0x2A, 0x44, 0x6F],
            );

            let decoded = recover_codeword(&frame);
            let id = number.to_be_bytes();

            assert_eq!(&decoded[..4], &[1, 0, id[0], id[1]]);

            let expected = reference_crc([1, 0, id[0], id[1]]);

            assert_eq!(
                u16::from_le_bytes([decoded[4], decoded[5]]),
                expected,
            );

            assert_eq!(decoded[6], 0);
            assert!(parity_valid(&decoded));
        }

        assert!(mdc_encode(0).is_none());
    }

    #[test]
    fn compact_packet_rejects_every_single_bit_change() {
        for number in [1, 2, 23, 1234, 0x1234, 0x8000, 65535] {
            let original = tid_encode(number).unwrap();

            for bit in 0..32 {
                let mut changed = original;
                changed[bit / 16] ^= 1 << (bit % 16);

                assert!(tid_decode(changed).is_none());
            }
        }
    }

    #[test]
    fn interleaver_is_an_exact_permutation() {
        for position in 0..112 {
            let mut input = [0u8; 14];
            input[position / 8] = 1 << (position % 8);

            let encoded = interleave(&input);
            let expected = (position % 7) * 16 + position / 7;

            for index in 0..112 {
                let bit = (encoded[index / 8] >> (7 - index % 8)) & 1;
                assert_eq!(bit, (index == expected) as u8);
            }
        }
    }

    #[test]
    fn settings_admit_only_canonical_identification_words() {
        for word in 0..=0x7FFFFu32 {
            let selection = (word >> 16) & 3;
            let number = word & 65535;

            let expected = selection < 3
                && (selection == 0 || number != 0);

            let decoded = Settings::decode(word);

            assert_eq!(decoded.is_some(), expected);

            if let Some(settings) = decoded {
                assert_eq!(settings.word(), word);
                assert!(settings.valid());
            }
        }

        assert!(Settings::decode(0x80000).is_none());
        assert!(Settings::decode(u32::MAX).is_none());
    }

    #[test]
    fn receive_selection_is_independent_of_transmit_identity() {
        let mut settings = Settings::new();
        settings.receive = true;

        assert!(settings.valid());
        assert!(!settings.set_transmit(MDC));
        assert!(!settings.set_transmit(TID));

        settings.set_number(65535);
        assert!(settings.set_transmit(MDC));
        assert_eq!(settings.number, 65535);
        assert!(settings.receive);

        assert!(settings.set_transmit(TID));
        assert_eq!(settings.number, 65535);

        settings.set_number(0);
        assert_eq!(settings.transmit, OFF);
        assert!(settings.receive);
    }
}