//! Local installation of one immutable external editor package.
//! The installer contains no host-controlled address or payload. Its source is a complete twelve-KiB bank embedded by the paired build command, followed by a CRC32 covering the entire padded bank. The selected bank address is compiled into both the installer and resident firmware.
//! Startup establishes parked RF, the watchdog and the stack observer. The installer initializes only the LCD, keypad, battery and storage owners needed for this operation. It never starts the normal receiver, transmitter, settings journal, channel exchange or autosave scheduler.
//! The acquired device must match the existing writable Boya admission contract. Status-register protection is checked before every page and again after completion. No status-register write or erase is issued.
//! Two complete scans must observe erased bytes across all twelve KiB. The second scan follows local confirmation. Any occupied byte refuses installation, including an incomplete installation from an interrupted attempt. An interrupted bank requires separate recovery; the installer cannot erase or silently resume it.
//! All body pages are programmed and compared before page zero. Page zero contains the complete descriptor directory and the beginning of the first image. The final pass compares the complete physical bank with the embedded source, including unused erased bytes.
//! SPI transactions retain their existing transport deadlines. Page completion has a separate 100-tick limit. The foreground watchdog is serviced between bounded transfers, never from an interrupt.
//! The display remains on the terminal outcome until restart. Failure disables SPI2. A command already accepted by the Flash device cannot be cancelled by disabling its serial transport.

use super::bench::Guard;
use crate::debug::Monitor;
use crate::drivers::{
    adc::Battery,
    keyboard::{Edge, Input, Key},
    py25q16::{self, Flash, Query, Reply},
    st7565::Display,
};
use crate::editor_bank::{BASE, BYTES, HEADER, PAGE, PAGES};
use crate::mcu::{self, clock::Clocks};
use crate::storage::{calibration, Memory};
use crate::ui::{font::Size, Frame};
use crate::{startup, ui};

static SOURCE: &[u8; BYTES + 4] =
    include_bytes!(env!("TRAKT_EDITOR_INSTALL_IMAGE"));

const DEVICE: u32 = 0x684015;

fn word(offset: usize) -> u32 {
    u32::from_le_bytes([
        SOURCE[offset],
        SOURCE[offset + 1],
        SOURCE[offset + 2],
        SOURCE[offset + 3],
    ])
}

/// Validate the embedded transport image before examining writable storage. All five descriptors must describe consecutive, aligned, bounded images. The final unused bytes are FF and are not programmed.
fn validate_source() -> Result<usize, u32> {
    if &SOURCE[..4] != b"TKOV"
        || word(4) != 1 || word(8) != 5
        || calibration::crc32(&SOURCE[..BYTES]) != word(BYTES)
    {
        return Err(0x8401);
    }

    let length = word(12) as usize;

    if length <= HEADER || length > BYTES {
        return Err(0x8402);
    }

    let mut offset = HEADER;

    for index in 0..5 {
        let at = 48 + index * 16;
        let size = word(at + 4) as usize;
        let entries = word(at + 12);
        let key = (entries & 65535) as usize;
        let render = (entries >> 16) as usize;

        if word(at) as usize != offset
            || size == 0 || size > 2624 || size & 3 != 0
            || size > length - offset
            || key & 1 == 0 || render & 1 == 0
            || key >= size || render >= size || key == render
        {
            return Err(0x8403);
        }

        if calibration::crc32(&SOURCE[offset..offset + size])
            != word(at + 8)
        {
            return Err(0x8404);
        }

        offset += size;
    }

    if offset != length || SOURCE[length..BYTES].iter().any(|&b| b != 255) {
        return Err(0x8405);
    }

    Ok((length + PAGE - 1) / PAGE)
}

/// A transaction has one unchanged outgoing slice and an exact expected response length. The driver supplies byte indices including no command prefix. Completion before the final expected byte is an error.
#[inline(never)]
fn transfer(
    flash: &mut Flash,
    query: Query,
    outgoing: &[u8],
    incoming: &mut [u8],
) -> Result<(), u32> {
    flash.start(query, mcu::tick::snapshot())?;

    let mut received = 0usize;

    loop {
        let now = mcu::tick::snapshot();

        let result = if outgoing.is_empty() {
            flash.poll(now)?
        } else {
            flash.poll_program(now, outgoing)?
        };

        match result {
            Reply::Pending => {}
            Reply::Byte { index, value } => {
                if index != received || index >= incoming.len() {
                    return Err(0x8410);
                }

                incoming[index] = value;
                received += 1;
            }
            Reply::Done => {
                return if received == incoming.len() {
                    Ok(())
                } else {
                    Err(0x8411)
                };
            }
        }
    }
}

fn command(flash: &mut Flash, query: Query) -> Result<(), u32> {
    transfer(flash, query, &[], &mut [])
}

fn status(flash: &mut Flash, query: Query) -> Result<u32, u32> {
    let mut byte = [0u8; 1];
    transfer(flash, query, &[], &mut byte)?;
    Ok(byte[0] as u32)
}

fn writable(flash: &mut Flash) -> Result<(), u32> {
    let first = status(flash, Query::Status1)?;
    let second = status(flash, Query::Status2)?;

    if py25q16::writable(DEVICE, first, second) {
        Ok(())
    } else {
        Err(0x8412)
    }
}

/// Verify identity independently of the startup acquisition. The physical Flash must still be the exact device admitted for journal programming.
fn identity(flash: &mut Flash) -> Result<(), u32> {
    let mut bytes = [0u8; 3];

    transfer(flash, Query::Id, &[], &mut bytes)?;

    if bytes != [0x68, 0x40, 0x15] {
        return Err(0x8413);
    }

    writable(flash)
}

struct Service {
    guard: Guard,
    monitor: Monitor,
    battery: Battery,
    minimum: u32,
    maximum: u32,
}

impl Service {
    fn poll(&mut self, now: u32) {
        self.battery.pump(now);
        self.monitor.poll(now);
        self.guard.service(now);
    }

    /// Require a fresh ADC observation and a bounded supply interval. The lower limit uses the calibrated 7.60 V reference entry. The upper limit follows the existing factory battery envelope.
    fn supply(&mut self) -> Result<(), u32> {
        let now = mcu::tick::snapshot();
        self.poll(now);

        let reading = self.battery.reading(now);

        match reading.raw {
            Some(raw) if reading.error == 0
                && raw >= self.minimum
                && raw <= self.maximum => Ok(()),
            _ => Err(0x8414),
        }
    }
}

/// Read the selected physical bank from beginning to end. The blank pass rejects the first non-FF byte. The verification pass compares every byte with its counterpart in the immutable installation image.
#[inline(never)]
fn inspect(
    flash: &mut Flash,
    service: &mut Service,
    blank: bool,
) -> Result<(), u32> {
    let mut buffer = [0u8; 512];

    for index in 0..BYTES / 512 {
        let offset = index * 512;

        service.poll(mcu::tick::snapshot());

        transfer(
            flash,
            Query::Read {
                address: BASE + offset as u32,
                length: 512,
            },
            &[],
            &mut buffer,
        )?;

        if blank {
            if buffer.iter().any(|&value| value != 255) {
                return Err(0x8420);
            }
        } else if buffer[..] != SOURCE[offset..offset + 512] {
            return Err(0x8421);
        }
    }

    Ok(())
}

/// One atomic command selection, not an atomic installation. A page is accepted only after WEL assertion, completion, WEL removal and exact physical readback. The driver independently checks the page number.
#[inline(never)]
fn program(
    flash: &mut Flash,
    service: &mut Service,
    page: usize,
) -> Result<(), u32> {
    if page >= PAGES {
        return Err(0x8430);
    }

    service.supply()?;
    writable(flash)?;

    command(flash, Query::Enable)?;

    let enabled = status(flash, Query::Status1)?;

    if enabled & 0x7F != 2 {
        return Err(0x8431);
    }

    let offset = page * PAGE;
    let data = &SOURCE[offset..offset + PAGE];

    transfer(
        flash,
        Query::EditorPage { page: page as u8 },
        data,
        &mut [],
    )?;

    let started = mcu::tick::snapshot();

    loop {
        if mcu::tick::snapshot().wrapping_sub(started) >= 100 {
            return Err(0x8432);
        }

        let current = status(flash, Query::Status1)?;

        if current & 1 == 0 {
            if current & 0x7F != 0 {
                return Err(0x8433);
            }
            break;
        }
    }

    writable(flash)?;

    let mut readback = [0u8; PAGE];

    transfer(
        flash,
        Query::Read {
            address: BASE + offset as u32,
            length: PAGE as u16,
        },
        &[],
        &mut readback,
    )?;

    if readback[..] != data[..] {
        return Err(0x8434);
    }

    Ok(())
}

/// The complete factory calibration block must retain its startup checksum. The installer owns no command capable of programming that address.
fn calibration_check(
    flash: &mut Flash, expected: u32,
) -> Result<(), u32> {
    let mut bytes = [0u8; 512];

    transfer(
        flash,
        Query::Read { address: 0x010000, length: 512 },
        &[],
        &mut bytes,
    )?;

    if calibration::crc32(&bytes) != expected {
        Err(0x8440)
    } else {
        Ok(())
    }
}

fn draw(
    frame: &mut Frame,
    title: &[u8],
    detail: &[u8],
    error: u32,
) {
    frame.clear();

    frame.text(2, 1, b"TRAKT INSTALL");
    frame.fill(0, 10, 128, 1, true);

    frame.text_size(2, 14, crate::build_info::LABEL, Size::Small);

    frame.text_size(2, 23, b"BANK", Size::Small);

    frame.text_size(24, 23, if !cfg!(feature = "editor-bank-b") {
        b"A"
    } else {
        b"B"
    }, Size::Small);

    crate::ui::widgets::hex(frame, 38, 23, BASE, Size::Small);

    frame.text(2, 32, title);

    if error == 0 {
        frame.text_size(2, 44, detail, Size::Small);
    } else {
        frame.hex(2, 44, error);
    }

    frame.text_size(2, 58, b"RF OFF / NO SECTOR ERASE", Size::Small);
}

/// Drain the previous framebuffer before drawing a replacement. The display transport and stack monitor remain serviced during each wait.
fn show(
    display: &mut Display,
    frame: &mut Frame,
    service: &mut Service,
    title: &[u8],
    detail: &[u8],
    error: u32,
) -> Result<(), u32> {
    let start = mcu::tick::snapshot();
    let mut previous = start;
    let mut requested = false;

    loop {
        let now = mcu::tick::wait(previous);
        previous = now;

        display.pump(now, frame);
        display.backlight(true);

        service.poll(now);

        if now.wrapping_sub(start) >= 2_000 {
            return Err(0x8450);
        }

        if display.ready() {
            if requested {
                return Ok(());
            }

            draw(frame, title, detail, error);
            requested = display.request();
        }
    }
}

/// Require a released keypad after the confirmation screen is visible, followed by a fresh Menu press and its Hold event. A held boot key, another key, or an intervening PTT assertion cannot confirm the write.
fn confirm(
    input: &mut Input,
    service: &mut Service,
) -> bool {
    let mut previous = mcu::tick::snapshot();
    let mut released_at = previous;
    let mut armed = false;
    let mut pressed = false;

    loop {
        let now = mcu::tick::wait(previous);
        previous = now;
        service.poll(now);

        let events = input.poll(now);

        if input.raw_ptt() || input.ptt() {
            armed = false;
            pressed = false;
            released_at = now;
            continue;
        }

        if !armed {
            if !matches!(input.stable(), Key::None) {
                released_at = now;
            } else if now.wrapping_sub(released_at) >= 150 {
                armed = true;
            }
        }

        for event in events.into_iter().flatten() {
            match (event.key, event.edge) {
                (Key::Exit, Edge::Down) => return false,
                (Key::Menu, Edge::Down) if armed => pressed = true,
                (Key::Menu, Edge::Hold) if armed && pressed => return true,
                (_, Edge::Down | Edge::Up) => pressed = false,
                _ => {}
            }
        }
    }
}

#[inline(never)]
fn install(
    flash: &mut Flash,
    input: &mut Input,
    display: &mut Display,
    frame: &mut Frame,
    service: &mut Service,
    factory_crc: u32,
) -> Result<bool, u32> {
    let pages = validate_source()?;

    identity(flash)?;
    calibration_check(flash, factory_crc)?;

    inspect(flash, service, true)?;

    show(
        display, frame, service,
        b"BANK ERASED",
        b"HOLD MENU WRITE / EXIT CANCEL",
        0,
    )?;

    if !confirm(input, service) {
        return Ok(false);
    }

    service.supply()?;

    show(
        display, frame, service,
        b"INSTALLING",
        b"KEEP POWER ON",
        0,
    )?;

    identity(flash)?;
    inspect(flash, service, true)?;

    for page in 1..pages {
        program(flash, service, page)?;
    }

    // The directory is the final publication operation. No earlier page contains a complete resident-comparable descriptor directory.
    program(flash, service, 0)?;

    command(flash, Query::Disable)?;
    writable(flash)?;

    inspect(flash, service, false)?;
    calibration_check(flash, factory_crc)?;

    Ok(true)
}

/// Entered from the initialized application entry before ordinary RF dispatch. The installer never returns to the normal application.
#[inline(never)]
pub(crate) fn run(clocks: Clocks, guard: Guard) -> ! {
    let mut input = unsafe { Input::initialize() };

    let battery = match unsafe { Battery::initialize(clocks.pclk) } {
        Some(value) => value,
        None => startup::stop(0x1009),
    };

    let mut memory = match unsafe { Memory::initialize(clocks.pclk) } {
        Some(value) => value,
        None => startup::stop(0x100A),
    };

    let frame = unsafe { ui::frame() };

    draw(frame, b"CHECKING", b"READ ONLY", 0);

    let mut display = match unsafe { Display::initialize(clocks.pclk) } {
        Some(value) => value,
        None => startup::stop(0x1008),
    };

    let mut service = Service {
        guard,
        monitor: Monitor::new(),
        battery,
        minimum: 0,
        maximum: 0,
    };

    unsafe { mcu::enable_interrupts() };

    let mut previous = 0;

    loop {
        let now = mcu::tick::wait(previous);
        previous = now;

        memory.pump(now);
        display.pump(now, frame);
        display.backlight(true);

        service.poll(now);

        if memory.view().error != 0
            || (memory.view().ready && display.ready() && now >= 800)
            || now >= 3_000
        {
            break;
        }
    }

    let acquired = memory.view();

    let result = match acquired.calibration {
        Some(summary) if acquired.ready && acquired.error == 0
            && acquired.id == DEVICE
            && summary.flags == 7
            && super::power::reference(Some(summary)).is_some() =>
        {
            service.minimum = summary.battery[3] as u32;
            service.maximum = (summary.battery[5] as u32 * 110 / 100).min(4095);

            match memory.journal_flash() {
                Some(flash) => {
                    let result = install(
                        flash,
                        &mut input,
                        &mut display,
                        frame,
                        &mut service,
                        summary.crc32,
                    );

                    if result.is_err() {
                        flash.disable();
                    }

                    result
                }
                None => Err(0x8460),
            }
        }
        _ => Err(0x8461),
    };

    let (title, detail, error): (&[u8], &[u8], u32) = match result {
        Ok(true) => (
            b"VERIFIED",
            b"INSTALL MATCHING CW IMAGE",
            0,
        ),
        Ok(false) => (
            b"CANCELLED",
            b"NO PROGRAM COMMAND ISSUED",
            0,
        ),
        Err(0x8420) => (
            b"BANK OCCUPIED",
            b"WRITE REFUSED",
            0,
        ),
        Err(0x8414) => (
            b"BATTERY LIMIT",
            b"CHECK SUPPLY BEFORE RETRY",
            0,
        ),
        Err(0x8461) => (
            b"DEVICE REFUSED",
            b"CHECK FLASH ID AND CAL",
            0,
        ),
        Err(error) => (
            b"INSTALL ERROR",
            b"",
            error,
        ),
    };

    let _ = show(
        &mut display, frame, &mut service,
        title, detail, error,
    );

    let mut previous = mcu::tick::snapshot();

    loop {
        let now = mcu::tick::wait(previous);
        previous = now;

        display.pump(now, frame);
        display.backlight(true);
        service.poll(now);
    }
}

const _: () = {
    assert!(BYTES == 12_288);
    assert!(PAGES == 48);
    assert!(BASE >= 0x012000);
    assert!(BASE + BYTES as u32 <= 0x018000);
    assert!(HEADER == 128);
    assert!(PAGE == 256);
    assert!(HEADER <= PAGE);
};