//! Bounded editor image transfer into one caller-owned SRAM window.
//! The window occupies 2624 bytes at the placement address selected by the firmware linker. The transfer engine borrows it rather than owning another image buffer. Module descriptors belong to the resident image; external payload bytes cannot supply their own length or expected CRC.
//! The foreground storage owner provides exclusive access to the existing PY25Q16 transport from the first request through completion or failure. Calibration acquisition and journal transactions must not overlap it. No erase, program, status-register modification, or write-enable command is issued by this loader.
//! A request invalidates the previous image before the first read. Each transaction transfers at most 512 payload bytes. At most 128 transport polls execute in one foreground call. A completed transaction yields before another transaction begins.
//! The complete destination is checked against the resident CRC32 before publication. An incomplete transfer, malformed reply, elapsed deadline, or checksum mismatch cannot expose an executable image. CRC32 detects corruption and mismatched builds; it does not authenticate code.
//! The loader does not invoke the image. The resident dispatcher must separately establish module identity, placement, and instruction synchronization before entering an approved module. No editor stack frame may remain active when another transfer starts.

use crate::drivers::py25q16::CAPACITY;

#[cfg(not(feature = "editor-bench"))]
use crate::drivers::py25q16::{Flash, Query, Reply};

#[cfg(feature = "editor-bench")]
use crate::app::overlay::bench::{Flash, Query, Reply};

use super::calibration::crc32;

pub(crate) const WINDOW_BYTES: usize = 2624;

const CHUNK_BYTES: usize = 512;
const POLL_BUDGET: usize = 128;
const TRANSFER_TICKS: u32 = 2_000;

#[derive(Clone, Copy)]
pub(crate) struct Image {
    pub(crate) id: u8,
    pub(crate) address: u32,
    pub(crate) length: u16,
    pub(crate) crc: u32,
}

impl Image {
    /// Physical source bounds are checked before issuing a request. Allocation ownership belongs to the resident module directory. The source extent cannot wrap around the end of the SPI device.
    pub(crate) const fn valid(self) -> bool {
        self.id >= 1 && self.id <= 5
            && self.length != 0
            && self.length as usize <= WINDOW_BYTES
            && self.length & 3 == 0
            && self.address & 3 == 0
            && self.address < CAPACITY
            && self.length as u32 <= CAPACITY - self.address
    }
}

#[derive(Clone, Copy)]
enum Phase {
    Empty,
    Start,
    Read,
    Verify,
    Ready,
    Failed,
}

pub(crate) struct Loader<'a> {
    window: &'a mut [u8; WINDOW_BYTES],
    image: Image,
    phase: Phase,
    completed: u16,
    received: u16,
    chunk: u16,
    started: u32,
    error: u32,
}

impl<'a> Loader<'a> {
    /// The caller supplies the sole module window. Existing bytes are untrusted until a complete requested transfer passes verification.
    pub(crate) fn new(window: &'a mut [u8; WINDOW_BYTES]) -> Self {
        Self {
            window,
            image: Image { id: 0, address: 0, length: 0, crc: 0 },
            phase: Phase::Empty,
            completed: 0,
            received: 0,
            chunk: 0,
            started: 0,
            error: 0,
        }
    }

    pub(crate) const fn busy(&self) -> bool {
        matches!(self.phase, Phase::Start | Phase::Read | Phase::Verify)
    }

    pub(crate) const fn error(&self) -> u32 {
        self.error
    }

    /// A ready image is identified by its complete resident descriptor. Matching only the numeric slot would permit a different build to reuse the previously transferred bytes.
    pub(crate) const fn ready(&self, image: Image) -> bool {
        matches!(self.phase, Phase::Ready)
            && self.image.id == image.id
            && self.image.address == image.address
            && self.image.length == image.length
            && self.image.crc == image.crc
    }

    /// Reject replacement during an active operation. Invalid descriptors cannot invalidate a valid cached image or initiate a bus transaction.
    pub(crate) fn request(&mut self, image: Image, now: u32) -> bool {
        if self.busy() || !image.valid() {
            return false;
        }

        if self.ready(image) {
            return true;
        }

        self.phase = Phase::Start;
        self.image = image;
        self.completed = 0;
        self.received = 0;
        self.chunk = 0;
        self.started = now;
        self.error = 0;
        true
    }

    fn fail(&mut self, error: u32) {
        self.error = error;
        self.phase = Phase::Failed;
    }

    /// Service one bounded storage interval. Transport failure disables the shared SPI owner through its existing failure path. A checksum failure occurs after the final transaction has already drained.
    #[inline(never)]
    pub(crate) fn pump(&mut self, flash: &mut Flash, now: u32) {
        if !self.busy() {
            return;
        }

        if now.wrapping_sub(self.started) >= TRANSFER_TICKS {
            if matches!(self.phase, Phase::Read) {
                flash.disable();
            }
            self.fail(0x8101);
            return;
        }

        match self.phase {
            Phase::Start => {
                let remaining = self.image.length - self.completed;
                self.chunk = remaining.min(CHUNK_BYTES as u16);
                self.received = 0;

                let query = Query::Read {
                    address: self.image.address + self.completed as u32,
                    length: self.chunk,
                };

                match flash.start(query, now) {
                    Ok(()) => self.phase = Phase::Read,
                    Err(error) => self.fail(error),
                }
            }
            Phase::Read => {
                for _ in 0..POLL_BUDGET {
                    match flash.poll(now) {
                        Ok(Reply::Pending) => {}
                        Ok(Reply::Byte { index, value }) => {
                            if index != self.received as usize
                                || self.received >= self.chunk
                            {
                                flash.disable();
                                self.fail(0x8102);
                                return;
                            }

                            let position = self.completed + self.received;
                            self.window[position as usize] = value;
                            self.received += 1;
                        }
                        Ok(Reply::Done) => {
                            if self.received != self.chunk {
                                self.fail(0x8103);
                                return;
                            }

                            self.completed += self.chunk;
                            self.phase = if self.completed == self.image.length {
                                Phase::Verify
                            } else {
                                Phase::Start
                            };
                            return;
                        }
                        Err(error) => {
                            self.fail(error);
                            return;
                        }
                    }
                }
            }
            Phase::Verify => {
                let length = self.image.length as usize;
                if self.completed != self.image.length
                    || crc32(&self.window[..length]) != self.image.crc
                {
                    self.fail(0x8104);
                    return;
                }

                self.phase = Phase::Ready;
            }
            Phase::Empty | Phase::Ready | Phase::Failed => {}
        }
    }
}