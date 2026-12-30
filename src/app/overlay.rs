//! Resident ownership of the shared editor execution window.
//! Five separately linked editor bodies occupy the same SRAM addresses. Only one body can be resident at a time. Panel owns all drafts, cursor positions, channel storage and the framebuffer independently of this executable window.
//! The resident directory contains five sixteen-byte descriptors. Each descriptor contains a package-relative byte offset, aligned length, expected CRC32 and two Thumb entry offsets. The linked direct calls establish the actual entry addresses. The external source cannot select a branch destination or provide its own expected checksum.
//! The packaging command fills the resident directory after comparing the resident load images from all five joint links. An unpatched directory contains A5 bytes and fails descriptor admission.
//! A change of editor invalidates the previous selection before any code bytes are replaced. The transfer owns the complete window exclusively. Publication drops the mutable borrow before instruction synchronization. Panel cannot dispatch another input event or compose an editor until the published identity matches the exact selected editor.
//! No interrupt executes editor code or borrows the window. A transfer begins only from the resident foreground dispatcher after every previous editor invocation has returned. The processor executes DSB and ISB before entering the newly published instruction stream.
//! The bench composition uses a resident byte source in place of SPI reads. Its transfers still use the same chunking, indexed-byte validation, checksum, publication and editor-dispatch rules. The external composition uses the physical serial Flash through the existing storage owner.
//! CRC32 checks image integrity against the resident build. It does not provide cryptographic authentication.

use core::arch::{asm, global_asm};
use core::ptr::{addr_of, addr_of_mut, read_volatile};

use crate::storage::editor_load::{Image, Loader, WINDOW_BYTES};
use crate::storage::Memory;

pub(super) const CHANNEL: u8 = 1;
pub(super) const BROWSER: u8 = 2;
pub(super) const ROUTE: u8 = 3;
pub(super) const SIGNAL: u8 = 4;
pub(super) const RANGE: u8 = 5;

const WINDOW_ADDRESS: usize = 0x2000_1580;
const PACKAGE_BYTES: u32 = crate::editor_bank::BYTES as u32;
const HEADER_BYTES: u32 = crate::editor_bank::HEADER as u32;
const BENCH_BYTES: usize = 8_704;

const SOURCE_BASE: u32 = crate::editor_bank::BASE;

// Assembly supplies fixed-size objects to the linker. Rust observes their final contents through external symbols rather than constant-folding a placeholder initializer into the editor admission predicate.
global_asm!(
    r#"
    .pushsection .rodata.trakt_overlay_index,"a",%progbits
    .balign 4
    .global TRAKT_OV_INDEX
    .type TRAKT_OV_INDEX,%object
TRAKT_OV_INDEX:
    .space 80, 0xA5
    .size TRAKT_OV_INDEX, .-TRAKT_OV_INDEX
    .popsection
"#
);

#[cfg(feature = "editor-bench")]
global_asm!(
    r#"
    .pushsection .rodata.trakt_overlay_bench,"a",%progbits
    .balign 4
    .global TRAKT_OV_BENCH
    .type TRAKT_OV_BENCH,%object
TRAKT_OV_BENCH:
    .space 8704, 0xA5
    .size TRAKT_OV_BENCH, .-TRAKT_OV_BENCH
    .popsection
"#
);

extern "C" {
    static TRAKT_OV_INDEX: [u32; 20];
    static mut __trakt_editor_window: [u8; WINDOW_BYTES];

    #[cfg(feature = "editor-bench")]
    static TRAKT_OV_BENCH: [u8; BENCH_BYTES];
}

/// Structural admission is independent of the physical transport. Offset and length describe a complete body, never the package header. Entry offsets retain the Thumb bit and must address different halfwords inside the same checked image.
const fn decode(id: u8, words: [u32; 4]) -> Option<Image> {
    if id < CHANNEL || id > RANGE {
        return None;
    }

    let offset = words[0];
    let length = words[1];
    let key = words[3] & 65535;
    let render = words[3] >> 16;

    if offset < HEADER_BYTES || offset & 3 != 0
        || offset >= PACKAGE_BYTES
        || length == 0 || length & 3 != 0
        || length > WINDOW_BYTES as u32
        || length > PACKAGE_BYTES - offset
        || key & 1 == 0 || render & 1 == 0
        || key >= length || render >= length
        || key == render
    {
        return None;
    }

    if cfg!(feature = "editor-bench")
        && offset + length > HEADER_BYTES + BENCH_BYTES as u32
    {
        return None;
    }

    let image = Image {
        id,
        address: SOURCE_BASE + offset,
        length: length as u16,
        crc: words[2],
    };

    if image.valid() { Some(image) } else { None }
}

#[inline(never)]
fn descriptor(id: u8) -> Option<Image> {
    if id < CHANNEL || id > RANGE {
        return None;
    }

    let index = (id as usize - 1) * 4;
    let table = addr_of!(TRAKT_OV_INDEX).cast::<u32>();

    let words = unsafe {
        [
            read_volatile(table.add(index)),
            read_volatile(table.add(index + 1)),
            read_volatile(table.add(index + 2)),
            read_volatile(table.add(index + 3)),
        ]
    };

    decode(id, words)
}

/// The bench source implements only the indexed read contract consumed by the editor loader. No SPI peripheral or external memory is accessed.
#[cfg(feature = "editor-bench")]
pub(crate) mod bench {
    use super::*;

    pub(crate) enum Query {
        Read { address: u32, length: u16 },
    }

    pub(crate) enum Reply {
        Pending,
        Byte { index: usize, value: u8 },
        Done,
    }

    pub(crate) struct Flash {
        start: usize,
        length: usize,
        position: usize,
        active: bool,
        pending: bool,
    }

    impl Flash {
        pub(super) const fn new() -> Self {
            Self {
                start: 0,
                length: 0,
                position: 0,
                active: false,
                pending: false,
            }
        }

        pub(crate) fn start(
            &mut self, query: Query, _now: u32,
        ) -> Result<(), u32> {
            let Query::Read { address, length } = query;
            let first = SOURCE_BASE + HEADER_BYTES;

            if self.active || address < first
                || length == 0 || length > 512
            {
                return Err(0x8120);
            }

            let offset = (address - first) as usize;

            if offset >= BENCH_BYTES
                || length as usize > BENCH_BYTES - offset
            {
                return Err(0x8121);
            }

            self.start = offset;
            self.length = length as usize;
            self.position = 0;
            self.active = true;
            self.pending = true;
            Ok(())
        }

        pub(crate) fn poll(&mut self, _now: u32) -> Result<Reply, u32> {
            if !self.active {
                return Err(0x8122);
            }

            if self.pending {
                self.pending = false;
                return Ok(Reply::Pending);
            }

            if self.position == self.length {
                self.active = false;
                return Ok(Reply::Done);
            }

            let index = self.position;
            let pointer = addr_of!(TRAKT_OV_BENCH).cast::<u8>();

            let value = unsafe {
                read_volatile(pointer.add(self.start + index))
            };

            self.position += 1;
            Ok(Reply::Byte { index, value })
        }

        pub(crate) fn disable(&mut self) {
            self.active = false;
            self.pending = false;
        }
    }
}

pub(super) struct Window {
    transfer: Option<Loader<'static>>,
    ready: u8,
    directory_checked: bool,
    error: u32,
    #[cfg(feature = "editor-bench")]
    source: bench::Flash,
}

impl Window {
    pub(super) const fn new() -> Self {
        Self {
            transfer: None,
            ready: 0,
            directory_checked: cfg!(feature = "editor-bench"),
            error: 0,
            #[cfg(feature = "editor-bench")]
            source: bench::Flash::new(),
        }
    }

    pub(super) const fn busy(&self) -> bool {
        self.transfer.is_some()
    }

    pub(super) const fn error(&self) -> u32 {
        self.error
    }

    /// Resident screens use identity zero and never execute window code. A matching editor requires completed publication without an active mutable transfer borrow or a retained verification error.
    pub(super) const fn available(&self, id: u8) -> bool {
        id == 0 || (id == self.ready && self.transfer.is_none() && self.error == 0)
    }

    /// Dismissing a failed editor does not publish its partial destination. Another explicit editor selection starts a complete fresh transfer.
    pub(super) fn dismiss(&mut self) {
        assert!(self.transfer.is_none());
        self.ready = 0;
        self.error = 0;
    }

    fn fail(&mut self, error: u32) {
        self.transfer = None;
        self.ready = 0;
        self.error = error;
    }

    /// Called once per foreground pass, outside journal and editor calls. The linker excludes static storage and both stacks from the window. No retained reference into an executable image exists between loads.
    fn begin(&mut self, image: Image, now: u32) -> bool {
        assert!(self.transfer.is_none());

        let pointer = addr_of_mut!(__trakt_editor_window);
        if pointer as usize != WINDOW_ADDRESS {
            self.fail(0x8110);
            return false;
        }

        self.ready = 0;

        let window = unsafe { &mut *pointer };
        let mut loader = Loader::new(window);

        if !loader.request(image, now) {
            self.fail(0x8111);
            return false;
        }

        self.transfer = Some(loader);
        true
    }

    /// The descriptor is resident and immutable for the complete run. A completed transfer is checked against that same descriptor before its identity becomes visible to Panel. No caller supplies a function pointer, image length, or checksum from the external device.
    #[inline(never)]
    pub(super) fn pump(
        &mut self,
        id: u8,
        now: u32,
        memory: &mut Memory,
    ) -> bool {
        if self.error != 0 || self.available(id) {
            return false;
        }

        let selected = match descriptor(id) {
            Some(image) => image,
            None => {
                self.fail(0x8112);
                return true;
            }
        };

        // The directory occupies package bytes 48..127. Its expected checksum comes from the immutable resident directory, not from the external device. Directory bytes are never executed.
        // The bench composition carries its own resident bodies and does not have an external directory. Its initial state skips this transaction while retaining all image-body checks.
        let image = if self.directory_checked {
            selected
        } else {
            let pointer = addr_of!(TRAKT_OV_INDEX).cast::<[u8; 80]>();
            let directory = unsafe { &*pointer };

            Image {
                id,
                address: SOURCE_BASE + 48,
                length: 80,
                crc: crate::storage::calibration::crc32(directory),
            }
        };

        if self.transfer.is_none() && !self.begin(image, now) {
            return true;
        }

        let loader = match self.transfer.as_mut() {
            Some(loader) => loader,
            None => panic!("missing editor transfer"),
        };

        #[cfg(feature = "editor-bench")]
        {
            let _ = memory;
            loader.pump(&mut self.source, now);
        }

        #[cfg(not(feature = "editor-bench"))]
        {
            let flash = match memory.journal_flash() {
                Some(flash) => flash,
                None => {
                    self.fail(0x8113);
                    return true;
                }
            };

            loader.pump(flash, now);
        }

        if loader.busy() {
            return false;
        }

        let error = loader.error();

        if error != 0 || !loader.ready(image) {
            self.fail(if error != 0 { error } else { 0x8114 });
            return true;
        }

        // End the exclusive mutable window borrow before fetching any instruction from that storage. No ISR enters this address range.
        self.transfer = None;

        if !self.directory_checked {
            // Verify every descriptor byte independently of the CRC. The previous mutable transfer borrow has ended and no code has been published for this SRAM content.
            let actual = addr_of!(__trakt_editor_window).cast::<u8>();
            let expected = addr_of!(TRAKT_OV_INDEX).cast::<u8>();

            for index in 0..80 {
                let equal = unsafe {
                    read_volatile(actual.add(index))
                        == read_volatile(expected.add(index))
                };

                if !equal {
                    self.fail(0x8115);
                    return true;
                }
            }

            self.directory_checked = true;
            return false;
        }

        unsafe {
            asm!("dsb", "isb", options(nostack, preserves_flags));
        }

        self.ready = id;
        true
    }
}

const _: () = {
    assert!(WINDOW_ADDRESS + WINDOW_BYTES == 0x2000_1FC0);
    assert!(HEADER_BYTES + BENCH_BYTES as u32 <= PACKAGE_BYTES);
    assert!(SOURCE_BASE + PACKAGE_BYTES <= crate::drivers::py25q16::CAPACITY);

    let valid = [128, 2236, 0x1234_5678, 0x0325_0001];

    assert!(decode(CHANNEL, valid).is_some());
    assert!(decode(BROWSER, valid).is_some());
    assert!(decode(ROUTE, valid).is_some());
    assert!(decode(SIGNAL, valid).is_some());
    assert!(decode(RANGE, valid).is_some());

    assert!(decode(0, valid).is_none());
    assert!(decode(6, valid).is_none());
    assert!(decode(CHANNEL, [0xA5A5_A5A5; 4]).is_none());
    assert!(decode(CHANNEL, [124, 2236, 0, valid[3]]).is_none());
    assert!(decode(CHANNEL, [130, 2236, 0, valid[3]]).is_none());
    assert!(decode(CHANNEL, [128, 2628, 0, valid[3]]).is_none());
    assert!(decode(CHANNEL, [128, 2236, 0, 0x0324_0001]).is_none());
    assert!(decode(CHANNEL, [128, 2236, 0, 0x0325_0000]).is_none());
    assert!(decode(CHANNEL, [128, 2236, 0, 0x0001_0001]).is_none());
    assert!(decode(CHANNEL, [128, 2236, 0, 0xFFFF_0001]).is_none());

    let window = Window::new();
    assert!(window.available(0));
    assert!(!window.available(CHANNEL));
    assert!(!window.busy());
    assert!(window.error() == 0);
};