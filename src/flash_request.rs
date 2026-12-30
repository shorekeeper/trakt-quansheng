//! Fixed read-only Flash inspection request framing.
//! A request contains four ASCII magic bytes TKRD, a little-endian selector, and its sixteen-bit complement. The selector names a physical 512-byte block or a 4096-byte sector map. No request contains an arbitrary command, destination address, transfer length, or writable payload.
//! Selectors 0000..0FFF address the 4096 physical blocks. Selectors 8000..81FF address the 512 sectors. All other values are rejected. The sector bitmap has one bit per 512-byte block, low address first. A set bit means at least one byte differs from FF.
//! Framing uses an eight-byte sliding window. A malformed or truncated request cannot permanently displace subsequent valid requests. The caller controls local inspection entry and transport ownership.

#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub(crate) selector: u16,
}

impl Request {
    pub(crate) const fn decode(selector: u16) -> Option<Self> {
        if selector < 4096 || (selector >= 0x8000 && selector < 0x8200) {
            Some(Self { selector })
        } else {
            None
        }
    }

    pub(crate) const fn mapping(self) -> bool {
        self.selector & 0x8000 != 0
    }

    pub(crate) const fn address(self) -> u32 {
        if self.mapping() {
            (self.selector as u32 & 511) * 4096
        } else {
            self.selector as u32 * 512
        }
    }

    pub(crate) const fn blocks(self) -> u32 {
        if self.mapping() { 8 } else { 1 }
    }

    pub(crate) const fn response_length(self) -> usize {
        if self.mapping() { 1 } else { 512 }
    }
}

pub(crate) struct Parser {
    bytes: [u8; 8],
}

impl Parser {
    pub(crate) const fn new() -> Self {
        Self { bytes: [0; 8] }
    }

    pub(crate) const fn byte(&mut self, byte: u8) -> Option<Request> {
        let mut index = 0;
        while index < 7 {
            self.bytes[index] = self.bytes[index + 1];
            index += 1;
        }
        self.bytes[7] = byte;

        if self.bytes[0] != b'T' || self.bytes[1] != b'K'
            || self.bytes[2] != b'R' || self.bytes[3] != b'D'
            || self.bytes[4] ^ self.bytes[6] != 255
            || self.bytes[5] ^ self.bytes[7] != 255
        {
            return None;
        }

        let selector = u16::from_le_bytes([self.bytes[4], self.bytes[5]]);
        self.bytes = [0; 8];
        Request::decode(selector)
    }
}

const _: () = {
    let mut index = 0u16;
    while index < 4096 {
        let request = match Request::decode(index) {
            Some(value) => value,
            None => panic!("physical block rejected"),
        };
        assert!(!request.mapping());
        assert!(request.blocks() == 1);
        assert!(request.address() == index as u32 * 512);
        assert!(request.address() + 512 <= 2_097_152);
        assert!(request.response_length() == 512);
        index += 1;
    }

    index = 0;
    while index < 512 {
        let request = match Request::decode(0x8000 | index) {
            Some(value) => value,
            None => panic!("physical sector rejected"),
        };
        assert!(request.mapping());
        assert!(request.blocks() == 8);
        assert!(request.address() == index as u32 * 4096);
        assert!(request.address() + 4096 <= 2_097_152);
        assert!(request.response_length() == 1);
        index += 1;
    }

    assert!(Request::decode(4096).is_none());
    assert!(Request::decode(0x7FFF).is_none());
    assert!(Request::decode(0x8200).is_none());
    assert!(Request::decode(65535).is_none());

    let mut parser = Parser::new();
    let bytes = [b'T', b'K', b'R', b'D', 0xFF, 0x81, 0x00, 0x7E];

    let mut at = 0;
    while at < 7 {
        assert!(parser.byte(bytes[at]).is_none());
        at += 1;
    }

    let request = match parser.byte(bytes[7]) {
        Some(value) => value,
        None => panic!("valid inspection frame rejected"),
    };
    assert!(request.selector == 0x81FF);
    assert!(request.address() == 0x1FF000);
};

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(selector: u16) -> [u8; 8] {
        let bytes = selector.to_le_bytes();
        [
            b'T', b'K', b'R', b'D',
            bytes[0], bytes[1], !bytes[0], !bytes[1],
        ]
    }

    #[test]
    fn every_selector_has_exact_physical_admission() {
        for selector in 0..=u16::MAX {
            let expected = selector < 4096
                || (0x8000..0x8200).contains(&selector);

            let mut parser = Parser::new();
            let mut result = None;

            for byte in frame(selector) {
                result = parser.byte(byte);
            }

            assert_eq!(result.is_some(), expected);

            if let Some(request) = result {
                assert_eq!(request.selector, selector);
                assert!(request.address() + request.blocks() * 512 <= 2_097_152);
                assert_eq!(
                    request.response_length(),
                    if request.mapping() { 1 } else { 512 },
                );
            }
        }
    }

    #[test]
    fn single_bit_corruption_cannot_select_another_address() {
        for selector in [0, 1, 4095, 0x8000, 0x81FF] {
            for bit in 0..64 {
                let mut bytes = frame(selector);
                bytes[bit / 8] ^= 1 << (bit % 8);
                let mut parser = Parser::new();

                for byte in bytes {
                    assert!(parser.byte(byte).is_none());
                }
            }
        }
    }

    #[test]
    fn partial_and_noisy_frames_recover() {
        let request = frame(0x8197);

        for length in 0..8 {
            let mut parser = Parser::new();

            for &byte in &request[..length] {
                assert!(parser.byte(byte).is_none());
            }

            for &byte in b"TKSS\nTKCE\nnoise" {
                assert!(parser.byte(byte).is_none());
            }

            let mut result = None;
            for byte in request {
                result = parser.byte(byte);
            }

            assert_eq!(result.unwrap().address(), 0x197000);
        }
    }
}