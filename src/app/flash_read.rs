//! Exclusive read-only inspection of the two-MiB serial Flash.
//! Entry requires a local action on About, completed boot acquisition, an idle settings journal, released PTT, and idle UART output. The foreground parks the receiver before handing the transport to this loop. No normal UI or transmitter dispatch occurs until restart.
//! The existing UART capture buffer supplies temporary storage for the first read of each 512-byte block. A second independent read compares each byte against that buffer before any response can be transmitted. Map requests combine eight checked blocks into one occupancy byte.
//! An erased block means all observed bytes are FF. It does not establish ownership of the containing sector. Calibration storage, settings records, and unrecognized external layouts remain outside write admission.
//! Each pass advances one state with at most 128 SPI polls. USART output advances through its ordinary bounded executor. The inspection loop deliberately runs between ticks to keep the serial wire supplied. The stack observer and watchdog guard run once per observed tick.
//! Only Query::Read is issued. Serial inspection terminates through the common shutdown path on transport failure or read disagreement. Autonomous inspection displays the failure and stops issuing reads. No address supplied by the host is used as a memory pointer.
//! Autonomous mapping visits all 512 physical sectors in ascending order. Each sector contains eight independently compared 512-byte blocks. The result occupies sixteen u32 words, one bit per physical sector. One means at least one byte differs from FF. Zero means both complete observations agreed on erased contents. Unvisited sectors are not shown as verified erased storage.
//! Calibration and the two settings sectors participate in observation, but never contribute to an erased allocation candidate. The largest contiguous erased extent is reported with inclusive byte addresses. Equal-length extents prefer the lower address.
//! Local mapping reuses the idle UART capture buffer as comparison storage. It does not require a connected serial cable, consume UART input, or transmit inspection packets. LCD composition and SPI Flash reading use independent peripheral owners. The result remains visible until reset.

use super::bench::Guard;
use crate::drivers::{
    py25q16::{Flash, Query, Reply},
    st7565::Display,
    uart::Tx,
};
use crate::flash_request::{Parser, Request};
use crate::ui::{font::Size, widgets, Frame};
use crate::{debug::Monitor, mcu, startup};

#[derive(Clone, Copy)]
enum Phase {
    Idle,
    Start,
    Read,
    Send,
}

struct Reader {
    parser: Parser,
    request: Request,
    phase: Phase,
    local: bool,
    block: u32,
    position: usize,
    second: bool,
    occupied: u8,
    started: u32,
}

impl Reader {
    const fn new() -> Self {
        Self {
            parser: Parser::new(),
            request: Request { selector: 0 },
            phase: Phase::Idle,
            local: false,
            block: 0,
            position: 0,
            second: false,
            occupied: 0,
            started: 0,
        }
    }

    fn begin(&mut self, request: Request, now: u32) {
        self.request = request;
        self.block = 0;
        self.position = 0;
        self.second = false;
        self.occupied = 0;
        self.started = now;
        self.phase = Phase::Start;
    }

    /// A block becomes observable only after two complete equal reads. The first eight capture bytes are reserved for response framing.
    fn byte(
        &mut self,
        bytes: &mut [u8; 1044],
        index: usize,
        value: u8,
    ) -> Result<(), u32> {
        if index != self.position || index >= 512 {
            return Err(0x8301);
        }

        if self.second {
            if bytes[8 + index] != value {
                return Err(0x8302);
            }
            if value != 255 {
                self.occupied |= 1u8 << self.block;
            }
        } else {
            bytes[8 + index] = value;
        }

        self.position += 1;
        Ok(())
    }

    fn complete(&mut self, uart: &mut Tx, now: u32) -> Result<(), u32> {
        if self.position != 512 {
            return Err(0x8303);
        }

        if !self.second {
            self.second = true;
            self.phase = Phase::Start;
            return Ok(());
        }

        self.second = false;
        self.block += 1;

        if self.block < self.request.blocks() {
            self.phase = Phase::Start;
            return Ok(());
        }

        if self.local {
            // The local owner consumes occupied before issuing the next sector request. No packet header or UART transfer is created.
            self.phase = Phase::Idle;
            return Ok(());
        }

        if self.request.mapping() {
            uart.inspection_buffer()[8] = self.occupied;
        }

        uart.inspection_send(now, self.request);
        self.phase = Phase::Send;
        Ok(())
    }

    #[inline(never)]
    fn pump(
        &mut self,
        now: u32,
        flash: &mut Flash,
        uart: &mut Tx,
    ) -> Result<(), u32> {
        if !matches!(self.phase, Phase::Idle)
            && now.wrapping_sub(self.started) >= 5_000
        {
            return Err(0x8304);
        }

        match self.phase {
            Phase::Idle => {
                for _ in 0..16 {
                    match uart.inspection_byte()? {
                        Some(byte) => {
                            if let Some(request) = self.parser.byte(byte) {
                                self.begin(request, now);
                                break;
                            }
                        }
                        None => break,
                    }
                }
            }
            Phase::Start => {
                self.position = 0;
                flash.start(Query::Read {
                    address: self.request.address() + self.block * 512,
                    length: 512,
                }, now)?;
                self.phase = Phase::Read;
            }
            Phase::Read => {
                for _ in 0..128 {
                    match flash.poll(now)? {
                        Reply::Pending => {}
                        Reply::Byte { index, value } => {
                            self.byte(uart.inspection_buffer(), index, value)?;
                        }
                        Reply::Done => {
                            self.complete(uart, now)?;
                            break;
                        }
                    }
                }
            }
            Phase::Send => {
                if !uart.inspection_output(now)? {
                    self.phase = Phase::Idle;
                }
            }
        }

        Ok(())
    }
}

const SECTORS: u32 = 512;
const SECTOR_BYTES: u32 = 4096;

/// Sector occupancy occupies exactly 64 bytes. Within each word the lowest physical address corresponds to the most significant bit, matching the left-to-right order used by the hexadecimal display.
struct SectorMap {
    words: [u32; 16],
}

impl SectorMap {
    const fn new() -> Self {
        Self { words: [0; 16] }
    }

    const fn record(&mut self, sector: u32, occupied: bool) {
        assert!(sector < SECTORS);

        let word = (sector >> 5) as usize;
        let mask = 1u32 << (31 - (sector & 31));

        if occupied {
            self.words[word] |= mask;
        } else {
            self.words[word] &= !mask;
        }
    }

    const fn occupied(&self, sector: u32) -> bool {
        assert!(sector < SECTORS);

        let word = self.words[(sector >> 5) as usize];
        word & (1u32 << (31 - (sector & 31))) != 0
    }

    /// These physical regions have explicit resident owners. Their erased state cannot turn them into candidates for external editor storage.
    const fn reserved(sector: u32) -> bool {
        let address = sector * SECTOR_BYTES;
        address == 0x010000
            || address == crate::drivers::py25q16::RECORD_SECTORS[0]
            || address == crate::drivers::py25q16::RECORD_SECTORS[1]
    }

    /// Return the first sector and sector count of the largest erased run. Inspect only the completed prefix, never an unobserved zero bit.
    const fn largest(&self, completed: u32) -> (u32, u32) {
        assert!(completed <= SECTORS);

        let mut sector = 0;
        let mut start = 0;
        let mut count = 0;
        let mut best_start = 0;
        let mut best_count = 0;

        while sector < completed {
            if Self::reserved(sector) || self.occupied(sector) {
                count = 0;
            } else {
                if count == 0 {
                    start = sector;
                }

                count += 1;

                if count > best_count {
                    best_start = start;
                    best_count = count;
                }
            }

            sector += 1;
        }

        (best_start, best_count)
    }

    /// Eight rows describe 64 sectors each. Each hexadecimal digit covers four consecutive sectors. The left column is the physical byte address of the first sector on that row. The footer gives the largest erased extent in inclusive byte addresses, followed by its size in KiB.
    #[inline(never)]
    fn render(&self, frame: &mut Frame) {
        frame.clear();
        frame.text_size(2, 0, b"FLASH MAP / 1 DATA / 0 FF", Size::Small);
        frame.fill(0, 6, 128, 1, true);

        for row in 0..8usize {
            let y = 8 + row as i16 * 6;

            widgets::hex(
                frame, 2, y, row as u32 * 64 * SECTOR_BYTES,
                Size::Small,
            );

            widgets::hex(
                frame, 42, y, self.words[row * 2],
                Size::Small,
            );

            widgets::hex(
                frame, 78, y, self.words[row * 2 + 1],
                Size::Small,
            );
        }

        frame.fill(0, 56, 128, 1, true);

        let (first, count) = self.largest(SECTORS);

        if count == 0 {
            frame.text_size(2, 58, b"NO ERASED SECTORS", Size::Small);
            return;
        }

        widgets::hex(frame, 2, 58, first * SECTOR_BYTES, Size::Small);
        frame.text_size(35, 58, b"-", Size::Small);

        widgets::hex(
            frame, 40, 58,
            (first + count) * SECTOR_BYTES - 1,
            Size::Small,
        );

        widgets::number(frame, 80, 58, count * 4, Size::Small);
        frame.text_size(100, 58, b"KIB", Size::Small);
    }
}

fn progress(frame: &mut Frame, completed: u32) {
    frame.clear();
    frame.text(2, 1, b"FLASH MAP");
    frame.fill(0, 10, 128, 1, true);

    frame.text_size(2, 16, b"2 MIB / DOUBLE READ", Size::Small);
    widgets::number(frame, 14, 26, completed, Size::Normal);
    frame.text(42, 26, b"/ 512");

    widgets::bar(frame, 2, 37, 124, 8, completed, SECTORS);

    frame.text_size(2, 49, b"READ ONLY / RF OFF", Size::Small);
    frame.text_size(2, 58, b"NO SERIAL CABLE REQUIRED", Size::Small);
}

fn failure(frame: &mut Frame, sector: u32, error: u32) {
    frame.clear();
    frame.text(2, 1, b"FLASH READ ERROR");
    frame.fill(0, 10, 128, 1, true);

    frame.text_size(2, 19, b"ADDRESS", Size::Small);
    widgets::hex(frame, 42, 19, sector * SECTOR_BYTES, Size::Small);

    frame.text_size(2, 29, b"ERROR", Size::Small);
    widgets::hex(frame, 42, 29, error, Size::Small);

    frame.text_size(2, 43, b"INCOMPLETE MAP DISCARDED", Size::Small);
    frame.text_size(2, 58, b"POWER CYCLE TO EXIT", Size::Small);
}

/// Exclusive autonomous acquisition. The existing Reader supplies the complete two-pass comparison and transaction deadlines. Its Idle phase is consumed locally; the serial command parser is never entered.
/// LCD progress is coalesced while its previous transfer drains. Final composition waits for the same framebuffer ownership boundary. A failed acquisition disables SPI2, retains the error screen, and continues watchdog service without attempting a transport recovery.
#[inline(never)]
fn local_map(
    flash: &mut Flash,
    uart: &mut Tx,
    display: &mut Display,
    frame: &mut Frame,
    guard: &mut Guard,
    diagnostics: &mut Monitor,
) -> ! {
    let mut reader = Reader::new();
    reader.local = true;

    let mut map = SectorMap::new();
    let mut completed = 0u32;
    let mut previous = mcu::tick::snapshot();
    let mut refresh_at = previous;
    let mut error = 0u32;
    let mut final_drawn = false;

    loop {
        let now = mcu::tick::snapshot();

        if now != previous {
            previous = now;

            display.pump(now, frame);
            display.backlight(true);

            if display.ready() && !final_drawn {
                if error != 0 {
                    failure(frame, completed, error);
                    final_drawn = display.request();
                } else if completed == SECTORS {
                    map.render(frame);
                    final_drawn = display.request();
                } else if super::time::reached(now, refresh_at) {
                    progress(frame, completed);
                    let _ = display.request();
                    refresh_at = now.wrapping_add(250);
                }
            }

            diagnostics.poll(now);
            guard.service(now);
        }

        if error != 0 || completed == SECTORS {
            let _ = mcu::tick::wait(previous);
            continue;
        }

        if matches!(reader.phase, Phase::Idle) {
            let request = match Request::decode(0x8000 | completed as u16) {
                Some(value) => value,
                None => startup::stop(0x8306),
            };

            reader.begin(request, now);
        }

        if let Err(code) = reader.pump(now, flash, uart) {
            flash.disable();
            error = code;
            continue;
        }

        if matches!(reader.phase, Phase::Idle) {
            if completed == 0x10 && reader.occupied & 1 == 0 {
                // Boot acquisition already established a non-erased calibration block. An erased observation here invalidates the scan rather than reporting a completely blank device.
                flash.disable();
                error = 0x8307;
                continue;
            }

            map.record(completed, reader.occupied != 0);
            completed += 1;
        }
    }
}

const _: () = {
    assert!(core::mem::size_of::<SectorMap>() == 64);
    assert!(SECTORS * SECTOR_BYTES == 2_097_152);

    let mut map = SectorMap::new();

    assert!(SectorMap::reserved(0x10));
    assert!(SectorMap::reserved(0x197));
    assert!(SectorMap::reserved(0x198));
    assert!(!SectorMap::reserved(0x196));
    assert!(!SectorMap::reserved(0x199));

    let empty = map.largest(SECTORS);
    assert!(empty.0 == 0x11);
    assert!(empty.1 == 0x197 - 0x11);

    map.record(0, true);
    map.record(31, true);
    map.record(32, true);
    map.record(511, true);

    assert!(map.words[0] == 0x8000_0001);
    assert!(map.words[1] == 0x8000_0000);
    assert!(map.words[15] == 1);

    assert!(map.occupied(0));
    assert!(map.occupied(31));
    assert!(map.occupied(32));
    assert!(map.occupied(511));
    assert!(!map.occupied(510));

    map.record(31, false);
    assert!(!map.occupied(31));

    let mut full = SectorMap::new();
    let mut sector = 0;

    while sector < SECTORS {
        full.record(sector, true);
        sector += 1;
    }

    assert!(full.largest(SECTORS).1 == 0);

    sector = 0x140;
    while sector < 0x148 {
        full.record(sector, false);
        sector += 1;
    }

    let first = full.largest(SECTORS);
    assert!(first.0 == 0x140 && first.1 == 8);

    sector = 0x180;
    while sector < 0x188 {
        full.record(sector, false);
        sector += 1;
    }

    let equal = full.largest(SECTORS);
    assert!(equal.0 == 0x140 && equal.1 == 8);

    let partial = full.largest(0x144);
    assert!(partial.0 == 0x140 && partial.1 == 4);

    sector = 0x1F0;
    while sector < SECTORS {
        full.record(sector, false);
        sector += 1;
    }

    let last = full.largest(SECTORS);
    assert!(last.0 == 0x1F0 && last.1 == 16);
    assert!((last.0 + last.1) * SECTOR_BYTES - 1 == 0x1F_FFFF);

    let mut split = SectorMap::new();
    sector = 0;
    while sector < SECTORS {
        split.record(sector, true);
        sector += 1;
    }

    sector = 0x194;
    while sector < 0x19D {
        split.record(sector, false);
        sector += 1;
    }

    let largest = split.largest(SECTORS);
    assert!(largest.0 == 0x199 && largest.1 == 4);

    assert!(8 + 7 * 6 + 6 <= 56);
    assert!(78 + 8 * 4 <= 128);
    assert!(100 + 3 * 4 <= 128);
};

/// This loop has exclusive Flash, framebuffer, and UART ownership. No normal radio operation resumes without a complete startup sequence.
#[inline(never)]
pub(super) fn run(
    flash: &mut Flash,
    uart: &mut Tx,
    display: &mut Display,
    frame: &mut Frame,
    guard: &mut Guard,
    diagnostics: &mut Monitor,
    local: bool,
) -> ! {
    if local {
        local_map(flash, uart, display, frame, guard, diagnostics);
    }

    uart.inspection_begin();

    let mut reader = Reader::new();
    let mut previous = mcu::tick::snapshot();
    let mut drawn = false;

    loop {
        let now = mcu::tick::snapshot();

        if now != previous {
            previous = now;
            display.pump(now, frame);

            if !drawn && display.ready() {
                frame.clear();
                frame.text(2, 1, b"FLASH INSPECTION");
                frame.fill(0, 10, 128, 1, true);
                frame.text_size(2, 16, b"SPI2 / 2 MIB / READ ONLY", Size::Small);
                frame.text_size(2, 26, b"UART 38400 / 8N1", Size::Small);
                frame.text_size(2, 36, b"RF OFF / STORAGE LOCKED", Size::Small);
                frame.text_size(2, 46, b"READY FOR HOST REQUESTS", Size::Small);
                frame.text_size(2, 58, b"POWER CYCLE TO EXIT", Size::Small);
                drawn = display.request();
                display.backlight(true);
            }

            diagnostics.poll(now);
            guard.service(now);
        }

        if let Err(error) = reader.pump(now, flash, uart) {
            flash.disable();
            startup::stop(error);
        }
    }
}

const _: () = {
    assert!(crate::drivers::py25q16::CAPACITY == 2_097_152);
    assert!(8 + 512 + 4 <= 1044);
    assert!(512 * 4096 == 2_097_152);
};