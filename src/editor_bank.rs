//! External editor allocation for the UV-K5 V3.
//! The physical interval 012000..017FFF contains six 4096-byte sectors. Bank A occupies sectors 12..14 and bank B occupies sectors 15..17. The preceding boot-logo sector and following RX/TX log are excluded. Calibration, firmware slots, configuration banks and the settings journal are not part of either editor allocation.
//! Each bank contains a 128-byte TKOV header and five aligned editor images. The resident firmware selects its bank at compile time. Neither external data nor a runtime preference supplies a writable address, program length, or executable destination.
//! Installation requires a completely erased bank and local confirmation. Body pages precede page zero, which contains the descriptor directory. Every programmed page is compared against the embedded source. No editor-sector erase command exists.

const BANK_A: u32 = 0x01_2000;
const BANK_B: u32 = 0x01_5000;
const END: u32 = 0x01_8000;

pub(crate) const BASE: u32 = if cfg!(feature = "editor-bank-b") {
    BANK_B
} else {
    BANK_A
};

pub(crate) const BYTES: usize = 12_288;
pub(crate) const HEADER: usize = 128;

#[cfg(feature = "editor-install")]
pub(crate) const PAGE: usize = 256;

#[cfg(feature = "editor-install")]
pub(crate) const PAGES: usize = BYTES / PAGE;

/// Resolve a complete physical program page within the selected bank. No caller can provide an absolute address or cross a bank boundary.
#[cfg(feature = "editor-install")]
pub(crate) const fn page_address(page: u8) -> Option<u32> {
    if page as usize >= PAGES {
        None
    } else {
        Some(BASE + page as u32 * PAGE as u32)
    }
}

const _: () = {
    assert!(BANK_A == 0x011000 + 4096);
    assert!(BANK_A + BYTES as u32 == BANK_B);
    assert!(BANK_B + BYTES as u32 == END);
    assert!(BASE & 4095 == 0);
    assert!(BYTES == 3 * 4096);
    assert!(HEADER == 128);
    assert!(BASE + BYTES as u32 <= END);
    assert!(END <= crate::drivers::py25q16::CAPACITY);
    assert!(END <= crate::drivers::py25q16::RECORD_SECTORS[0]);
    assert!(END <= crate::drivers::py25q16::RECORD_SECTORS[1]);
};

#[cfg(feature = "editor-install")]
const _: () = {
    assert!(PAGE == 256 && PAGES == 48);

    let mut page = 0;
    while page < PAGES {
        let address = match page_address(page as u8) {
            Some(value) => value,
            None => panic!("valid editor page rejected"),
        };

        assert!(address == BASE + page as u32 * 256);
        assert!(address & 255 == 0);
        assert!(address + 256 <= BASE + BYTES as u32);

        page += 1;
    }

    assert!(page_address(48).is_none());
    assert!(page_address(63).is_none());
    assert!(page_address(255).is_none());
};