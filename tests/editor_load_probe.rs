#![deny(warnings)]

//! Host tests of the production editor transfer state machine.
//! The transport model supplies indexed bytes, pending polls, incomplete transactions, and explicit failures. The actual calibration CRC32 code checks the resulting image. No target instruction is executed.

#[path = "../src/storage/calibration.rs"]
mod calibration;

#[path = "../src/storage/editor_load.rs"]
mod editor_load;

mod drivers {
    pub(crate) mod py25q16 {
        pub(crate) const CAPACITY: u32 = 2 * 1024 * 1024;

        pub(crate) enum Query {
            Read { address: u32, length: u16 },
        }

        pub(crate) enum Reply {
            Pending,
            Byte { index: usize, value: u8 },
            Done,
        }

        pub(crate) struct Flash {
            pub(crate) source: Vec<u8>,
            pub(crate) base: u32,
            pub(crate) requests: Vec<(u32, u16)>,
            pub(crate) disabled: bool,
            pub(crate) stall: bool,
            pub(crate) short: bool,
            pub(crate) wrong_index: bool,
            pub(crate) error: u32,
            pub(crate) polls: usize,
            position: usize,
            first: usize,
            length: usize,
            active: bool,
        }

        impl Flash {
            pub(crate) fn new(source: Vec<u8>, base: u32) -> Self {
                Self {
                    source, base,
                    requests: Vec::new(),
                    disabled: false,
                    stall: false,
                    short: false,
                    wrong_index: false,
                    error: 0,
                    polls: 0,
                    position: 0,
                    first: 0,
                    length: 0,
                    active: false,
                }
            }

            pub(crate) fn start(
                &mut self, query: Query, _now: u32,
            ) -> Result<(), u32> {
                if self.active || self.disabled {
                    return Err(302);
                }

                let Query::Read { address, length } = query;
                assert!(length > 0 && length <= 512);
                assert!(address >= self.base);

                self.first = (address - self.base) as usize;
                self.length = length as usize;
                assert!(self.first + self.length <= self.source.len());

                self.requests.push((address, length));
                self.position = 0;
                self.active = true;
                Ok(())
            }

            pub(crate) fn poll(&mut self, _now: u32) -> Result<Reply, u32> {
                assert!(self.active && !self.disabled);
                self.polls += 1;

                if self.error != 0 {
                    self.disable();
                    return Err(self.error);
                }
                if self.stall {
                    return Ok(Reply::Pending);
                }

                if self.position == self.length
                    || (self.short && self.position + 1 == self.length)
                {
                    self.active = false;
                    return Ok(Reply::Done);
                }

                let index = self.position;
                let value = self.source[self.first + index];
                self.position += 1;

                Ok(Reply::Byte {
                    index: if self.wrong_index { index + 1 } else { index },
                    value,
                })
            }

            pub(crate) fn disable(&mut self) {
                self.active = false;
                self.disabled = true;
            }
        }
    }
}

use drivers::py25q16::{Flash, CAPACITY};
use editor_load::{Image, Loader, WINDOW_BYTES};

const BASE: u32 = 0x10000;

fn fixture(length: usize) -> (Flash, Image) {
    let bytes: Vec<u8> = (0..length)
        .map(|index| {
            (index as u8).wrapping_mul(73)
                ^ ((index >> 8) as u8).wrapping_mul(31)
                ^ 0xA5
        })
        .collect();

    let image = Image {
        id: 1,
        address: BASE,
        length: length as u16,
        crc: calibration::crc32(&bytes),
    };

    (Flash::new(bytes, BASE), image)
}

fn finish(loader: &mut Loader<'_>, flash: &mut Flash, start: u32) {
    let mut tick = start;

    for _ in 0..100 {
        if !loader.busy() {
            return;
        }

        let before = flash.polls;
        loader.pump(flash, tick);
        assert!(flash.polls - before <= 128);

        tick = tick.wrapping_add(1);
    }

    panic!("transfer did not terminate");
}

/// The loader shares the production CRC32 implementation with calibration decoding. Verify that the checksum covers the complete physical block and that both audio fields retain their independent byte positions.
#[test]
fn calibration_fields_and_checksum() {
    let mut bytes = [0u8; 512];
    bytes[0x18E] = 55;
    bytes[0x18F] = 14;

    let summary = calibration::decode(&bytes);
    assert_eq!(summary.volume, 55);
    assert_eq!(summary.dac, 14);
    assert_eq!(summary.crc32, calibration::crc32(&bytes));

    bytes[511] ^= 1;
    let changed = calibration::decode(&bytes);
    assert_ne!(changed.crc32, summary.crc32);
    assert_eq!(changed.volume, summary.volume);
    assert_eq!(changed.dac, summary.dac);
}

#[test]
fn exact_window_and_descriptor_bounds() {
    assert_eq!(WINDOW_BYTES, 2624);
    assert_eq!(calibration::Summary::empty().flags, 0);

    let (_, valid) = fixture(WINDOW_BYTES);
    assert!(valid.valid());

    let mut window = [0u8; WINDOW_BYTES];
    let mut loader = Loader::new(&mut window);

    for bad in [
        Image { id: 0, ..valid },
        Image { id: 6, ..valid },
        Image { length: 0, ..valid },
        Image { length: 3, ..valid },
        Image { length: 2628, ..valid },
        Image { address: BASE + 1, ..valid },
        Image { address: CAPACITY, ..valid },
        Image { address: CAPACITY - 4, ..valid },
        Image { address: u32::MAX, ..valid },
    ] {
        assert!(!bad.valid());
        assert!(!loader.request(bad, 0));
        assert!(!loader.busy());
        assert!(!loader.ready(bad));
    }

    assert!(Image {
        address: CAPACITY - WINDOW_BYTES as u32,
        ..valid
    }.valid());
}

#[test]
fn measured_editor_lengths_and_chunk_boundaries() {
    for length in [
        4, 508, 512, 516, 1024, 1056, 1376, 1404, 2084, 2472, 2624,
    ] {
        let (mut flash, image) = fixture(length);
        let mut window = [0xCCu8; WINDOW_BYTES];

        {
            let mut loader = Loader::new(&mut window);
            assert!(loader.request(image, 0));
            assert!(!loader.ready(image));

            finish(&mut loader, &mut flash, 0);

            assert!(loader.ready(image));
            assert_eq!(loader.error(), 0);
            assert!(!flash.disabled);
            assert_eq!(flash.requests.len(), (length + 511) / 512);

            let mut expected = BASE;
            for &(address, count) in &flash.requests {
                assert_eq!(address, expected);
                assert!(count > 0 && count <= 512);
                expected += count as u32;
            }
            assert_eq!(expected, BASE + length as u32);
        }

        assert_eq!(&window[..length], &flash.source);
        assert!(window[length..].iter().all(|&value| value == 0xCC));
    }
}

#[test]
fn valid_cache_requires_complete_descriptor_identity() {
    let (mut flash, image) = fixture(1404);
    let mut window = [0u8; WINDOW_BYTES];
    let mut loader = Loader::new(&mut window);

    assert!(loader.request(image, 0));
    finish(&mut loader, &mut flash, 0);
    assert!(loader.ready(image));

    let reads = flash.requests.len();
    assert!(loader.request(image, 100));
    assert!(!loader.busy());

    loader.pump(&mut flash, 101);
    assert_eq!(flash.requests.len(), reads);

    for other in [
        Image { id: 2, ..image },
        Image { address: BASE + 4, ..image },
        Image { length: 1400, ..image },
        Image { crc: image.crc ^ 1, ..image },
    ] {
        assert!(!loader.ready(other));
    }

    let next = Image { id: 3, ..image };
    assert!(loader.request(next, 102));
    assert!(!loader.ready(image));
    assert!(!loader.ready(next));
    assert!(!loader.request(image, 103));

    finish(&mut loader, &mut flash, 104);
    assert!(loader.ready(next));
    assert!(!loader.ready(image));
    assert_eq!(flash.requests.len(), reads * 2);
}

#[test]
fn corruption_cannot_publish_a_module() {
    for at in [0, 511, 512, 1023, 2048, 2471] {
        let (mut flash, image) = fixture(2472);
        flash.source[at] ^= 1;

        let mut window = [0u8; WINDOW_BYTES];
        let mut loader = Loader::new(&mut window);

        assert!(loader.request(image, 0));
        finish(&mut loader, &mut flash, 0);

        assert_eq!(loader.error(), 0x8104);
        assert!(!loader.ready(image));
        assert!(!loader.busy());
        assert!(!flash.disabled);
    }
}

#[test]
fn incomplete_and_malformed_replies_are_rejected() {
    for kind in 0..3 {
        let (mut flash, image) = fixture(1056);
        let mut window = [0u8; WINDOW_BYTES];
        let mut loader = Loader::new(&mut window);

        let expected = match kind {
            0 => {
                flash.short = true;
                0x8103
            }
            1 => {
                flash.wrong_index = true;
                0x8102
            }
            _ => {
                flash.error = 203;
                203
            }
        };

        assert!(loader.request(image, 0));
        finish(&mut loader, &mut flash, 0);

        assert_eq!(loader.error(), expected);
        assert!(!loader.ready(image));
        assert!(!loader.busy());
        assert_eq!(flash.disabled, kind != 0);
    }
}

#[test]
fn absolute_timeout_crosses_tick_wrap() {
    let (mut flash, image) = fixture(2472);
    flash.stall = true;

    let mut window = [0u8; WINDOW_BYTES];
    let mut loader = Loader::new(&mut window);
    let start = u32::MAX - 100;

    assert!(loader.request(image, start));
    loader.pump(&mut flash, start);
    loader.pump(&mut flash, start.wrapping_add(1999));

    assert!(loader.busy());
    assert!(!loader.ready(image));
    assert_eq!(flash.polls, 128);

    loader.pump(&mut flash, start.wrapping_add(2000));

    assert_eq!(loader.error(), 0x8101);
    assert!(!loader.ready(image));
    assert!(!loader.busy());
    assert!(flash.disabled);
}

#[test]
fn publication_requires_separate_verification_pass() {
    let (mut flash, image) = fixture(4);
    let mut window = [0u8; WINDOW_BYTES];
    let mut loader = Loader::new(&mut window);

    assert!(loader.request(image, 0));
    loader.pump(&mut flash, 0);
    loader.pump(&mut flash, 1);

    assert!(loader.busy());
    assert!(!loader.ready(image));

    loader.pump(&mut flash, 2);

    assert!(loader.ready(image));
    assert!(!loader.busy());
}