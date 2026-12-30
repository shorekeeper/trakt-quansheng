//! Fixed menu catalog, navigation, and pending edits.
//! An Item describes a label, a short explanation, and either a setting, action, or confirmed storage operation. Adding an entry changes a table; it does not add another key-dispatch branch or allocate a runtime node.
//! Up and Down wrap within the current page. Each category retains its cursor while the menu is open. Editing stores a candidate locally; Menu emits Set, while Exit discards the candidate without touching state.
//! Storage commands require a separate confirmation screen. A key repeat cannot confirm one. PTT and held keys are never interpreted as selections. VFO-only settings remain visible in channel mode but cannot be edited.

use crate::drivers::keyboard::{Edge, Event, Key};
use crate::storage::journal::Action as FileAction;
use crate::ui::{font::Size, widgets, Frame};

#[derive(Clone, Copy)]
pub(super) enum Setting {
    Rx, Vfo, Mode, Band, Width, Demod, Step, Sql, Monitor, Light, Refresh, Slot,
    Roger, Permit, BootTone, Power, Ham, Tot, DualWatch,
    VoxEnabled, VoxThreshold, VoxHang, TxCompression, MicAgc,
    Autosave, ScanDwell, ScanHold, ScanResume, ScanDirection, ScanSkip,
    SpectrumEnabled, SpectrumStep, SpectrumRssi, SpectrumNoise,
    HomeLayout, HomePrimary, HomeDetail, HomeMeter, BatteryDisplay,
    MenuStyle, UiBeep, TxVisual, UiHints,
    HomeRowA, HomeRowB, HomeRowC,
    CwKey, CwReverse, CwSpeed, CwPitch, CwHang, CwAudio, CwInput, CwQsk,
    CwThreshold, CwRfGain, CwVolume, CwTap7, CwHold7, CwBreakIn,
    CwTailShape, CwToneRelease, CwStartup, CwSetupWait,
    SlopeEnabled, SlopeSide, SlopeDelta, SlopeWidth,
    #[cfg(feature = "ptt-id")]
    MyId,
    #[cfg(feature = "ptt-id")]
    PttId,
    #[cfg(feature = "ptt-id")]
    IdReceive,
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Frequency, Scan, SaveChannel, EditChannel, DeleteChannel, ChannelList,
    System, Input, Memory, Storage, Help,
    Stacks, LastFault, Power, Radio, Runtime, Layout, About, Serial,
    ScanRange, Spectrum, TxRoute, TxSignal, RxSignal, VoxGraph,
    #[cfg(feature = "fsk")]
    Fsk,
    #[cfg(feature = "cw-debug")]
    CwProbe,
}

#[derive(Clone, Copy)]
enum Kind {
    Page(Group),
    Setting(Setting),
    Action(Action),
    Local(Action),
    File(FileAction),
    Test(crate::debug::Test),
}

#[derive(Clone, Copy)]
enum Confirmation {
    Local(Action),
    File(FileAction),
    Test(crate::debug::Test),
}

#[derive(Clone, Copy)]
struct Item {
    label: &'static [u8],
    hint: &'static [u8],
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Group {
    Radio, Channels, Display, Storage, Tools, Audio, Scan, Vfo, System, Slope, Cw,
}

// About and Controls belong to System in every composition. Tools is present only when diagnostic navigation is selected; no empty page is shown.
const GROUPS: &[Group] = if cfg!(feature = "diagnostics") {
    &[
        Group::Audio, Group::Channels, Group::Display, Group::Radio,
        Group::Scan, Group::Storage, Group::System, Group::Tools,
    ]
} else {
    &[
        Group::Audio, Group::Channels, Group::Display, Group::Radio,
        Group::Scan, Group::Storage, Group::System,
    ]
};

const SCAN_ALL: [Item; 12] = [
    Item {
        label: b"Range",
        hint: b"SCAN LIMITS",
        kind: Kind::Action(Action::ScanRange),
    },
    Item {
        label: b"Scope",
        hint: b"RSSI SWEEP",
        kind: Kind::Action(Action::Spectrum),
    },
    Item {
        label: b"Spectrum",
        hint: b"SWEEP ON / OFF",
        kind: Kind::Setting(Setting::SpectrumEnabled),
    },
    Item {
        label: b"Scope step",
        hint: b"POINT SPACING",
        kind: Kind::Setting(Setting::SpectrumStep),
    },
    Item {
        label: b"Scope RSSI",
        hint: b"MARKER LEVEL",
        kind: Kind::Setting(Setting::SpectrumRssi),
    },
    Item {
        label: b"Scope noise",
        hint: b"NOISE LIMIT",
        kind: Kind::Setting(Setting::SpectrumNoise),
    },
    Item {
        label: b"Start / stop",
        hint: b"CARRIER SCAN",
        kind: Kind::Action(Action::Scan),
    },
    Item {
        label: b"Dwell",
        hint: b"LISTEN TIME",
        kind: Kind::Setting(Setting::ScanDwell),
    },
    Item {
        label: b"Hold",
        hint: b"AFTER CARRIER",
        kind: Kind::Setting(Setting::ScanHold),
    },
    Item {
        label: b"Resume",
        hint: b"RESUME MODE",
        kind: Kind::Setting(Setting::ScanResume),
    },
    Item {
        label: b"Direction",
        hint: b"UP / DOWN",
        kind: Kind::Setting(Setting::ScanDirection),
    },
    Item {
        label: b"Skip slot",
        hint: b"SKIP CHANNEL",
        kind: Kind::Setting(Setting::ScanSkip),
    },
];

// Range and carrier-scan controls remain available without Spectrum. Hidden module preferences stay in the serialized settings snapshot.
const SCAN: &[Item] = if cfg!(feature = "spectrum") {
    &SCAN_ALL
} else {
    &[
        SCAN_ALL[0],
        SCAN_ALL[6],
        SCAN_ALL[7],
        SCAN_ALL[8],
        SCAN_ALL[9],
        SCAN_ALL[10],
        SCAN_ALL[11],
    ]
};

const AUDIO_ALL: [Item; 10] = [
    Item {
        label: b"TX compression",
        hint: b"2:1, NOT LIMITER",
        kind: Kind::Setting(Setting::TxCompression),
    },
    Item {
        label: b"MIC AGC",
        hint: b"AUTO MIC GAIN",
        kind: Kind::Setting(Setting::MicAgc),
    },
    Item {
        label: b"VOX graph",
        hint: b"RAW THRESHOLD",
        kind: Kind::Action(Action::VoxGraph),
    },
    Item {
        label: b"VOX",
        hint: b"VOICE HOME",
        kind: Kind::Setting(Setting::VoxEnabled),
    },
    Item {
        label: b"VOX threshold",
        hint: b"RAW 1..2047",
        kind: Kind::Setting(Setting::VoxThreshold),
    },
    Item {
        label: b"VOX hold",
        hint: b"HOLD SECONDS",
        kind: Kind::Setting(Setting::VoxHang),
    },
    Item {
        label: b"UI beep",
        hint: b"KEYS / ACTIONS",
        kind: Kind::Setting(Setting::UiBeep),
    },
    Item {
        label: b"Roger",
        hint: b"TX TAIL / F PLAY",
        kind: Kind::Setting(Setting::Roger),
    },
    Item {
        label: b"Permit",
        hint: b"LOCAL / F PLAY",
        kind: Kind::Setting(Setting::Permit),
    },
    Item {
        label: b"Boot tone",
        hint: b"STARTUP TONE",
        kind: Kind::Setting(Setting::BootTone),
    },
];

// CW images retain microphone processing and sound choices but have no comparator, VOX graph, threshold, hold, or enable navigation. Persistent VOX fields remain checked independently of the selected runtime catalog.
const AUDIO: &[Item] = if cfg!(feature = "cw") {
    &[
        AUDIO_ALL[0], AUDIO_ALL[1], AUDIO_ALL[6],
        AUDIO_ALL[7], AUDIO_ALL[8], AUDIO_ALL[9],
    ]
} else {
    &AUDIO_ALL
};

const RADIO_ALL: &[Item] = &[
    Item {
        label: b"SlopeCast",
        hint: b"AM RX / FM TX",
        kind: Kind::Page(Group::Slope),
    },
    Item {
        label: b"Dual Watch",
        hint: b"A/B WATCH",
        kind: Kind::Setting(Setting::DualWatch),
    },
    Item { label: b"VFO settings", hint: b"ACTIVE PROFILE", kind: Kind::Page(Group::Vfo) },
    Item { label: b"Receive", hint: b"RX ON / OFF", kind: Kind::Setting(Setting::Rx) },
    Item { label: b"Mode", hint: b"VFO / MR", kind: Kind::Setting(Setting::Mode) },
    Item { label: b"Squelch", hint: b"SQL LEVEL", kind: Kind::Setting(Setting::Sql) },
    Item { label: b"Monitor", hint: b"RX BYPASS", kind: Kind::Setting(Setting::Monitor) },

    Item { label: b"Power", hint: b"PA PROFILE", kind: Kind::Setting(Setting::Power) },
    Item { label: b"Timeout", hint: b"TX LIMIT", kind: Kind::Setting(Setting::Tot) },
    Item { label: b"HAM mode", hint: b"HAM + PMR LOW1", kind: Kind::Setting(Setting::Ham) },
    #[cfg(feature = "ptt-id")]
    Item {
        label: b"My ID",
        hint: b"0..65535",
        kind: Kind::Setting(Setting::MyId),
    },
    #[cfg(feature = "ptt-id")]
    Item {
        label: b"PTT ID",
        hint: b"REPLACE ROGER",
        kind: Kind::Setting(Setting::PttId),
    },
    #[cfg(feature = "ptt-id")]
    Item {
        label: b"ID Receive",
        hint: b"FM / RX SIG OFF",
        kind: Kind::Setting(Setting::IdReceive),
    },
    #[cfg(feature = "fsk")]
    Item {
        label: b"FSK link",
        hint: b"PTT RELEASE",
        kind: Kind::Action(Action::Fsk),
    },
    #[cfg(feature = "cw")]
    Item {
        label: b"CW settings",
        hint: b"KEYER / RX",
        kind: Kind::Page(Group::Cw),
    },
];

// The feature selects navigation and RF admission, not persistent vocabulary.
const RADIO: &[Item] = if cfg!(feature = "fam") {
    RADIO_ALL
} else {
    RADIO_ALL.split_at(1).1
};

const SLOPE_ALL: [Item; 4] = [
    Item {
        label: b"Enable",
        hint: b"AM SIMPLEX",
        kind: Kind::Setting(Setting::SlopeEnabled),
    },
    Item {
        label: b"Side",
        hint: b"SHIFT SIDE",
        kind: Kind::Setting(Setting::SlopeSide),
    },
    Item {
        label: b"Delta kHz",
        hint: b"F: 1K / 0.1K",
        kind: Kind::Setting(Setting::SlopeDelta),
    },
    Item {
        label: b"TX width",
        hint: b"FM TX WIDTH",
        kind: Kind::Setting(Setting::SlopeWidth),
    },
];

// The page is reachable only with fam. Other compositions keep the saved SlopeCast fields in Snapshot but carry no page labels or hints.
const SLOPE: &[Item] = if cfg!(feature = "fam") { &SLOPE_ALL } else { &[] };

const CW_ALL: [Item; 18] = [
    Item {
        label: b"Setup waits",
        hint: b"RAM / TX SETUP",
        kind: Kind::Setting(Setting::CwSetupWait),
    },
    Item {
        label: b"CW start",
        hint: b"RF / AF TIMING",
        kind: Kind::Setting(Setting::CwStartup),
    },
    Item {
        label: b"Tail shape",
        hint: b"FULL / DAC FADE",
        kind: Kind::Setting(Setting::CwTailShape),
    },
    Item {
        label: b"Tone release",
        hint: b"MUTE WAIT MS",
        kind: Kind::Setting(Setting::CwToneRelease),
    },
    Item {
        label: b"Break-in",
        hint: b"RX IN GAPS",
        kind: Kind::Setting(Setting::CwBreakIn),
    },
    Item {
        label: b"Threshold",
        hint: b"DECODER RSSI",
        kind: Kind::Setting(Setting::CwThreshold),
    },
    Item {
        label: b"RF gain",
        hint: b"AUTO / FIXED",
        kind: Kind::Setting(Setting::CwRfGain),
    },
    Item {
        label: b"Tone volume",
        hint: b"0..127 / 0 MUTE",
        kind: Kind::Setting(Setting::CwVolume),
    },
    Item {
        label: b"7 tap",
        hint: b"SHORT PRESS",
        kind: Kind::Setting(Setting::CwTap7),
    },
    Item {
        label: b"7 hold",
        hint: b"LONG PRESS",
        kind: Kind::Setting(Setting::CwHold7),
    },
    Item {
        label: b"QSK",
        hint: b"OFF: PRACTICE",
        kind: Kind::Setting(Setting::CwQsk),
    },
    Item {
        label: b"Key",
        hint: b"KEYER MODE",
        kind: Kind::Setting(Setting::CwKey),
    },
    Item {
        label: b"Paddles",
        hint: b"SWAP DIT/DAH",
        kind: Kind::Setting(Setting::CwReverse),
    },
    Item {
        label: b"Speed",
        hint: b"KEYER/RX WPM",
        kind: Kind::Setting(Setting::CwSpeed),
    },
    Item {
        label: b"Tone",
        hint: b"RX/TX PITCH",
        kind: Kind::Setting(Setting::CwPitch),
    },
    Item {
        label: b"TX hang",
        hint: b"TX HOLD MS",
        kind: Kind::Setting(Setting::CwHang),
    },
    Item {
        label: b"RX audio",
        hint: b"OPEN / GATED",
        kind: Kind::Setting(Setting::CwAudio),
    },
    Item {
        label: b"Input",
        hint: b"KEY SOURCE",
        kind: Kind::Setting(Setting::CwInput),
    },
];

// The packed catalog includes every selected page, even when navigation cannot reach it. An absent CW implementation therefore requires an empty source slice so its labels, hints and packed records occupy no Flash.
// Diagnostic CW exposes both volatile startup controls. Ordinary CW uses fixed startup behavior without their navigation entries. Persistent CW settings remain validated by the journal in every composition.
const CW: &[Item] = if !cfg!(feature = "cw") {
    &[]
} else if cfg!(feature = "cw-debug") {
    &CW_ALL
} else {
    CW_ALL.split_at(2).1
};

const VFO: [Item; 9] = [
    Item { label: b"RX signal", hint: b"CTCSS / DCS", kind: Kind::Action(Action::RxSignal) },
    Item { label: b"Frequency", hint: b"10HZ / F WIDTH", kind: Kind::Action(Action::Frequency) },
    Item { label: b"TX route", hint: b"TX ROUTING", kind: Kind::Action(Action::TxRoute) },
    Item { label: b"Active VFO", hint: b"SELECT A/B", kind: Kind::Setting(Setting::Vfo) },
    Item { label: b"Band", hint: b"RECALL PATH", kind: Kind::Setting(Setting::Band) },
    Item {
        label: b"Modulation",
        hint: b"RX MODE",
        kind: Kind::Setting(Setting::Demod),
    },
    Item { label: b"Width", hint: b"WIDE / NARROW", kind: Kind::Setting(Setting::Width) },
    Item { label: b"Step", hint: b"TUNING STEP", kind: Kind::Setting(Setting::Step) },
    Item { label: b"TX signal", hint: b"CTCSS / DCS", kind: Kind::Action(Action::TxSignal) },
];

const CHANNELS: [Item; 7] = [
    Item {
        label: b"List",
        hint: b"MANAGE BANK",
        kind: Kind::Action(Action::ChannelList),
    },
    Item { label: b"Mode", hint: b"VFO / MR", kind: Kind::Setting(Setting::Mode) },
    Item { label: b"Slot", hint: b"ACTIVE SLOT", kind: Kind::Setting(Setting::Slot) },
    Item { label: b"Store VFO", hint: b"KEEP SLOT NAME", kind: Kind::Local(Action::SaveChannel) },
    Item { label: b"Edit", hint: b"EDIT PROFILE", kind: Kind::Action(Action::EditChannel) },
    Item { label: b"Delete", hint: b"RAM ONLY", kind: Kind::Local(Action::DeleteChannel) },
    Item { label: b"Scan", hint: b"MIN 2 CHANNELS", kind: Kind::Action(Action::Scan) },
];

const DISPLAY_ALL: [Item; 14] = [
    Item {
        label: b"Layout",
        hint: b"HOME STYLE",
        kind: Kind::Setting(Setting::HomeLayout),
    },
    Item {
        label: b"Primary",
        hint: b"FREQ / NAME",
        kind: Kind::Setting(Setting::HomePrimary),
    },
    Item {
        label: b"Home info",
        hint: b"DETAIL ROW",
        kind: Kind::Setting(Setting::HomeDetail),
    },
    Item {
        label: b"Meter",
        hint: b"RSSI / S-UNITS",
        kind: Kind::Setting(Setting::HomeMeter),
    },
    Item {
        label: b"Battery",
        hint: b"ICON / VOLTS",
        kind: Kind::Setting(Setting::BatteryDisplay),
    },
    Item {
        label: b"Menu style",
        hint: b"SELECTION STYLE",
        kind: Kind::Setting(Setting::MenuStyle),
    },
    Item {
        label: b"TX meter",
        hint: b"MIC LEVEL",
        kind: Kind::Setting(Setting::TxVisual),
    },
    Item {
        label: b"Hints",
        hint: b"MENU HELP",
        kind: Kind::Setting(Setting::UiHints),
    },
    Item { label: b"Backlight", hint: b"SIDE1 TOGGLE", kind: Kind::Setting(Setting::Light) },
    Item { label: b"Refresh", hint: b"UPDATE PERIOD", kind: Kind::Setting(Setting::Refresh) },
    Item {
        label: b"Row A",
        hint: b"TOP DATA ROW",
        kind: Kind::Setting(Setting::HomeRowA),
    },
    Item {
        label: b"Row B",
        hint: b"MIDDLE ROW",
        kind: Kind::Setting(Setting::HomeRowB),
    },
    Item {
        label: b"Row C",
        hint: b"BOTTOM ROW",
        kind: Kind::Setting(Setting::HomeRowC),
    },
    Item { label: b"Diagnostics", hint: b"TIMING DATA", kind: Kind::Action(Action::System) },
];

// The diagnostic navigation entry is the final display item. Saved presentation fields keep the same meanings in both variants.
const DISPLAY: &[Item] = if cfg!(feature = "debug-tools") {
    &DISPLAY_ALL
} else {
    DISPLAY_ALL.split_at(13).0
};

const STORAGE: &[Item] = &[
    Item {
        label: b"Autosave",
        hint: b"SAVE POLICY",
        kind: Kind::Setting(Setting::Autosave),
    },
    Item { label: b"Save", hint: b"COMMIT RAM", kind: Kind::File(FileAction::Save) },
    Item { label: b"Load", hint: b"LOAD + RX ON", kind: Kind::File(FileAction::Load) },
    Item { label: b"Reset RAM", hint: b"KEEP SAVES", kind: Kind::File(FileAction::ResetRam) },
    #[cfg(any(not(feature = "cw"), feature = "cw-debug"))]
    Item { label: b"Test torn", hint: b"NO COMMIT", kind: Kind::File(FileAction::TestTorn) },
    Item { label: b"Status", hint: b"JOURNAL STATE", kind: Kind::Action(Action::Storage) },
];


const TOOLS_ALL: [Item; 15] = [
    Item { label: b"System", hint: b"CLOCK / TICKS", kind: Kind::Action(Action::System) },
    Item { label: b"Inputs", hint: b"KEYS / ADC", kind: Kind::Action(Action::Input) },
    Item { label: b"Calibration", hint: b"ID / CRC", kind: Kind::Action(Action::Memory) },
    Item { label: b"Controls", hint: b"HOME KEYS", kind: Kind::Action(Action::Help) },
    Item { label: b"Stack", hint: b"OBSERVED USE", kind: Kind::Action(Action::Stacks) },
    Item { label: b"Last fault", hint: b"FAULT RECORD", kind: Kind::Action(Action::LastFault) },
    Item { label: b"Test fault", hint: b"FAULT + RESET", kind: Kind::Test(crate::debug::Test::Fault) },
    Item { label: b"Test watchdog", hint: b"IWDG RESET", kind: Kind::Test(crate::debug::Test::Watchdog) },
    Item { label: b"Test RAM", hint: b"APP RESTART", kind: Kind::Test(crate::debug::Test::Reentry) },
    Item { label: b"Power", hint: b"BATTERY DATA", kind: Kind::Action(Action::Power) },
    Item { label: b"Receiver", hint: b"RAW METRICS", kind: Kind::Action(Action::Radio) },
    Item { label: b"Runtime", hint: b"LOOP TIMING", kind: Kind::Action(Action::Runtime) },
    Item { label: b"Memory", hint: b"RAM / BANK", kind: Kind::Action(Action::Layout) },
    Item { label: b"About", hint: b"BUILD INFO", kind: Kind::Action(Action::About) },
    Item { label: b"UART", hint: b"UART STATUS", kind: Kind::Action(Action::Serial) },
];

// These entries require no optional diagnostic snapshots. Diagnostic actions and their handlers are absent from ordinary CW. Controls and About remain available in every composition.
const SYSTEM: &[Item] = &[
    TOOLS_ALL[3],
    TOOLS_ALL[13],
    #[cfg(feature = "cw-debug")]
    Item {
        label: b"CW inputs",
        hint: b"CW TIMING",
        kind: Kind::Action(Action::CwProbe),
    },
];

// The normal diagnostic page retains read-only operational observations. UART remains the last entry so its absence removes only that endpoint.
const TOOLS_BASIC: [Item; 4] = [
    TOOLS_ALL[4], TOOLS_ALL[9], TOOLS_ALL[5], TOOLS_ALL[14],
];

// Extended diagnostics retain the common observations and recovery tests. About and Controls are not duplicated here; they remain in System.
const TOOLS_DEBUG: [Item; 13] = [
    TOOLS_ALL[0], TOOLS_ALL[1], TOOLS_ALL[2],
    TOOLS_ALL[4], TOOLS_ALL[5], TOOLS_ALL[6],
    TOOLS_ALL[7], TOOLS_ALL[8], TOOLS_ALL[9],
    TOOLS_ALL[10], TOOLS_ALL[11], TOOLS_ALL[12], TOOLS_ALL[14],
];

const TOOLS: &[Item] = if cfg!(feature = "debug-tools") {
    if cfg!(feature = "uart") {
        &TOOLS_DEBUG
    } else {
        TOOLS_DEBUG.split_at(12).0
    }
} else if cfg!(feature = "diagnostics") {
    if cfg!(feature = "uart") {
        &TOOLS_BASIC
    } else {
        TOOLS_BASIC.split_at(3).0
    }
} else {
    &[]
};

/// Navigation screens are listed before settings and immediate operations. Labels within each rank use ASCII case-insensitive ordering.
const fn navigation(kind: Kind) -> bool {
    #[cfg(feature = "cw-debug")]
    if matches!(kind, Kind::Action(Action::CwProbe)) {
        return true;
    }

    #[cfg(feature = "fsk")]
    if matches!(kind, Kind::Action(Action::Fsk)) {
        return true;
    }

    matches!(
        kind,
        Kind::Page(_) | Kind::Action(
            Action::ChannelList
                | Action::EditChannel
                | Action::System
                | Action::Input
                | Action::Memory
                | Action::Storage
                | Action::Help
                | Action::Stacks
                | Action::LastFault
                | Action::Power
                | Action::Radio
                | Action::Runtime
                | Action::Layout
                | Action::About
                | Action::Serial
                | Action::ScanRange
                | Action::Spectrum
                | Action::TxRoute
                | Action::TxSignal
                | Action::RxSignal
                | Action::VoxGraph
        )
    )
}

const fn folded(byte: u8) -> u8 {
    if byte >= b'a' && byte <= b'z' {
        byte - 32
    } else {
        byte
    }
}

const fn before(left: Item, right: Item) -> bool {
    let left_navigation = navigation(left.kind);
    let right_navigation = navigation(right.kind);

    if left_navigation != right_navigation {
        return left_navigation;
    }

    let mut index = 0;

    while index < left.label.len() && index < right.label.len() {
        let left_byte = folded(left.label[index]);
        let right_byte = folded(right.label[index]);

        if left_byte != right_byte {
            return left_byte < right_byte;
        }

        index += 1;
    }

    left.label.len() < right.label.len()
}

/// Stable permutation for compile-time catalog construction. Each page contains at most 32 entries. Sorting compares the source ASCII labels without modifying their spelling or the associated action payload. The packed catalog consumes the permutation during initialization.
const fn item_order<const N: usize>(items: &[Item]) -> [u8; N] {
    assert!(items.len() == N && N <= 32);

    let mut order = [0u8; N];
    let mut index = 0;

    while index < N {
        order[index] = index as u8;
        let mut at = index;

        while at > 0 && before(
            items[order[at] as usize],
            items[order[at - 1] as usize],
        ) {
            let previous = order[at - 1];
            order[at - 1] = order[at];
            order[at] = previous;
            at -= 1;
        }

        index += 1;
    }

    order
}

// Each order uses the selected feature-dependent catalog, not its unfiltered source table. No boot preparation, mutable cache, or stack sort is needed.
const RADIO_ORDER: [u8; RADIO.len()] = item_order(RADIO);
const CHANNELS_ORDER: [u8; CHANNELS.len()] = item_order(&CHANNELS);
const DISPLAY_ORDER: [u8; DISPLAY.len()] = item_order(DISPLAY);
const STORAGE_ORDER: [u8; STORAGE.len()] = item_order(STORAGE);
const TOOLS_ORDER: [u8; TOOLS.len()] = item_order(TOOLS);
const AUDIO_ORDER: [u8; AUDIO.len()] = item_order(AUDIO);
const SCAN_ORDER: [u8; SCAN.len()] = item_order(SCAN);
const VFO_ORDER: [u8; VFO.len()] = item_order(&VFO);
const SYSTEM_ORDER: [u8; SYSTEM.len()] = item_order(SYSTEM);
const CW_ORDER: [u8; CW.len()] = item_order(CW);
const SLOPE_ORDER: [u8; SLOPE.len()] = item_order(SLOPE);

const fn ordered_indices(group: Group) -> &'static [u8] {
    match group {
        Group::Radio => &RADIO_ORDER,
        Group::Channels => &CHANNELS_ORDER,
        Group::Display => &DISPLAY_ORDER,
        Group::Storage => &STORAGE_ORDER,
        Group::Tools => &TOOLS_ORDER,
        Group::Audio => &AUDIO_ORDER,
        Group::Scan => &SCAN_ORDER,
        Group::Vfo => &VFO_ORDER,
        Group::System => &SYSTEM_ORDER,
        Group::Slope => &SLOPE_ORDER,
        Group::Cw => &CW_ORDER,
    }
}

/// Source catalogs retain ordinary byte slices for readable declarations. The runtime catalog stores each label immediately before its hint. A single byte offset and two byte lengths replace both slice descriptors.
/// Pages occupy consecutive ranges in display order. Their boundaries include empty feature-dependent pages, so group indices remain stable across firmware compositions. Neither navigation nor rendering requires an initialization pass, mutable catalog, or temporary sorting buffer.
const PAGES: [Group; 11] = [
    Group::Radio, Group::Channels, Group::Display, Group::Storage,
    Group::Tools, Group::Audio, Group::Scan, Group::Vfo,
    Group::System, Group::Slope, Group::Cw,
];

#[derive(Clone, Copy)]
struct PackedItem {
    offset: u16,
    label: u8,
    hint: u8,
    kind: Kind,
}

/// Compute exact storage extents from the selected source catalogs. Disabled pages contribute neither item records nor text bytes.
const fn catalog_size() -> (usize, usize) {
    let mut page = 0;
    let mut count = 0;
    let mut bytes = 0;

    while page < PAGES.len() {
        let items = PAGES[page].items();
        let mut row = 0;

        while row < items.len() {
            let item = items[row];

            assert!(item.label.len() <= 255);
            assert!(item.hint.len() <= 255);

            bytes += item.label.len() + item.hint.len();
            count += 1;
            row += 1;
        }

        page += 1;
    }

    assert!(count <= 255 && bytes <= 65535);
    (count, bytes)
}

const ITEM_COUNT: usize = catalog_size().0;
const TEXT_BYTES: usize = catalog_size().1;

struct Catalog {
    first: [u8; 12],
    items: [PackedItem; ITEM_COUNT],
    text: [u8; TEXT_BYTES],
}

/// Materialize the final permutation directly into immutable storage. All source slices and ordering arrays are compilation inputs only. No pointer into a source catalog is retained in the packed records.
const fn catalog() -> Catalog {
    let mut result = Catalog {
        first: [0; 12],
        items: [PackedItem {
            offset: 0,
            label: 0,
            hint: 0,
            kind: Kind::Action(Action::Help),
        }; ITEM_COUNT],
        text: [0; TEXT_BYTES],
    };

    let mut page = 0;
    let mut at = 0;
    let mut offset = 0;

    while page < PAGES.len() {
        let group = PAGES[page];
        assert!(group.index() == page);

        let source = group.items();
        let order = ordered_indices(group);

        result.first[page] = at as u8;

        let mut row = 0;
        while row < order.len() {
            let item = source[order[row] as usize];

            result.items[at] = PackedItem {
                offset: offset as u16,
                label: item.label.len() as u8,
                hint: item.hint.len() as u8,
                kind: item.kind,
            };

            let mut index = 0;
            while index < item.label.len() {
                result.text[offset] = item.label[index];
                offset += 1;
                index += 1;
            }

            index = 0;
            while index < item.hint.len() {
                result.text[offset] = item.hint[index];
                offset += 1;
                index += 1;
            }

            at += 1;
            row += 1;
        }

        page += 1;
    }

    assert!(at == ITEM_COUNT && offset == TEXT_BYTES);
    result.first[PAGES.len()] = at as u8;

    result
}

static CATALOG: Catalog = catalog();

const fn page_count(group: Group) -> usize {
    let page = group.index();

    (CATALOG.first[page + 1] - CATALOG.first[page]) as usize
}

/// Reconstruct borrowed display slices without copying text. The selected position is relative to its page, not to the complete packed catalog. Both returned slices borrow immutable resident Flash.
#[inline(never)]
const fn ordered_item(group: Group, position: usize) -> Item {
    let page = group.index();

    assert!(position < page_count(group));

    let index = CATALOG.first[page] as usize + position;
    let item = CATALOG.items[index];
    let bytes = CATALOG.text.split_at(item.offset as usize).1;
    let (label, remaining) = bytes.split_at(item.label as usize);

    Item {
        label,
        hint: remaining.split_at(item.hint as usize).0,
        kind: item.kind,
    }
}

const _: () = {
    assert!(core::mem::size_of::<PackedItem>() <= 8);
    assert!(core::mem::size_of::<PackedItem>()
        < core::mem::size_of::<Item>());

    let mut page = 0;
    let mut total = 0;

    while page < PAGES.len() {
        let group = PAGES[page];
        let source = group.items();
        let order = ordered_indices(group);

        assert!(page_count(group) == source.len());
        assert!(CATALOG.first[page] as usize == total);

        let mut row = 0;
        while row < source.len() {
            let expected = source[order[row] as usize];
            let actual = ordered_item(group, row);

            // Every selectable setting must retain a nonempty editor title in the exact composition used to build the packed catalog.
            if let Kind::Setting(setting) = actual.kind {
                assert!(!setting.title().is_empty());
                assert!(setting.count() != 0);
            }

            assert!(expected.label.len() == actual.label.len());
            assert!(expected.hint.len() == actual.hint.len());

            let mut index = 0;
            while index < actual.label.len() {
                assert!(actual.label[index] == expected.label[index]);
                index += 1;
            }

            index = 0;
            while index < actual.hint.len() {
                assert!(actual.hint[index] == expected.hint[index]);
                index += 1;
            }

            assert!(navigation(actual.kind) == navigation(expected.kind));

            total += 1;
            row += 1;
        }

        page += 1;
    }

    assert!(total == ITEM_COUNT);
    assert!(CATALOG.first[11] as usize == ITEM_COUNT);
};

const _: () = {
    // Include the nested VFO page, which is not a root GROUPS entry.
    let groups = [
        Group::Radio, Group::Channels, Group::Display, Group::Storage,
        Group::Tools, Group::Audio, Group::Scan, Group::Vfo, Group::System,
        Group::Slope, Group::Cw,
    ];

    let mut group_index = 0;
    while group_index < groups.len() {
        let group = groups[group_index];
        let items = group.items();
        let order = ordered_indices(group);
        assert!(order.len() == items.len());

        let mut seen = [false; 32];
        let mut position = 0;

        while position < order.len() {
            let original = order[position] as usize;
            assert!(original < items.len());
            assert!(!seen[original]);
            seen[original] = true;

            if position != 0 {
                let previous = order[position - 1] as usize;
                assert!(!before(items[original], items[previous]));

                // Equal sort keys retain their original catalog order.
                if !before(items[previous], items[original]) {
                    assert!(previous < original);
                }
            }

            position += 1;
        }

        position = 0;
        while position < items.len() {
            assert!(seen[position]);
            position += 1;
        }

        group_index += 1;
    }

    // Navigation rank precedes alphabetic order. Case-folded equal labels remain stable even when their underlying actions differ.
    let probe = [
        Item {
            label: b"alpha",
            hint: b"",
            kind: Kind::Setting(Setting::Sql),
        },
        Item {
            label: b"Zulu",
            hint: b"",
            kind: Kind::Action(Action::Help),
        },
        Item {
            label: b"zulu",
            hint: b"",
            kind: Kind::Action(Action::About),
        },
    ];
    let order: [u8; 3] = item_order(&probe);
    assert!(order[0] == 1 && order[1] == 2 && order[2] == 0);

    let empty: [u8; 0] = item_order(&[]);
    assert!(empty.is_empty());
};

const fn digit_position(key: Key) -> Option<usize> {
    match key {
        Key::One => Some(0),
        Key::Two => Some(1),
        Key::Three => Some(2),
        Key::Four => Some(3),
        Key::Five => Some(4),
        Key::Six => Some(5),
        Key::Seven => Some(6),
        Key::Eight => Some(7),
        Key::Nine => Some(8),
        Key::Zero => Some(9),
        _ => None,
    }
}

impl Group {
    const fn title(self) -> &'static [u8] {
        match self {
            Self::Radio => b"RADIO",
            Self::Channels => b"CHANNELS",
            Self::Display => b"DISPLAY",
            Self::Storage => b"STORAGE",
            Self::Tools => b"TOOLS",
            Self::Audio => b"AUDIO",
            Self::Scan => b"SCAN",
            Self::Vfo => b"VFO SETTINGS",
            Self::System => b"SYSTEM",
            Self::Slope => b"SLOPECAST / SC-FM",
            Self::Cw => b"CW SETTINGS",
        }
    }

    const fn hint(self) -> &'static [u8] {
        match self {
            Self::Radio => b"Receive profile and signal",
            Self::Channels => b"Sixteen channel slots",
            Self::Display => b"Presentation, not RF settings",
            Self::Storage => b"Explicit persistent operations",
            Self::Tools => b"Diagnostics and controls",
            Self::Audio => b"Local cues and transmit tails",
            Self::Scan => b"Timing and channel eligibility",
            Self::Vfo => b"Active VFO profile, not MR",
            Self::System => b"Build identity and key reference",
            Self::Slope => b"Shifted FM, not an AM transmitter",
            Self::Cw => b"Saved choices; keying stays on Home",
        }
    }

    const fn items(self) -> &'static [Item] {
        match self {
            Self::Radio => RADIO,
            Self::Channels => &CHANNELS,
            Self::Display => DISPLAY,
            Self::Storage => STORAGE,
            Self::Tools => TOOLS,
            Self::Audio => AUDIO,
            Self::Scan => SCAN,
            Self::Vfo => &VFO,
            Self::System => SYSTEM,
            Self::Slope => SLOPE,
            Self::Cw => CW,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Radio => 0, Self::Channels => 1, Self::Display => 2,
            Self::Storage => 3, Self::Tools => 4, Self::Audio => 5,
            Self::Scan => 6,
            Self::Vfo => 7,
            Self::System => 8,
            Self::Slope => 9,
            Self::Cw => 10,
        }
    }
}

impl Setting {
    /// These choices share the checked VOX word in every composition. Field indices select detached values, not microphone or TX ownership.
    pub(super) const fn vox_field(self) -> Option<usize> {
        if cfg!(feature = "cw") {
            return None;
        }
        match self {
            Self::VoxEnabled => Some(0),
            Self::VoxThreshold => Some(1),
            Self::VoxHang => Some(2),
            _ => None,
        }
    }

    /// These six settings belong to the serialized CW receive-control word. Returning a field index does not apply its detached candidate.
    pub(super) const fn control_field(self) -> Option<usize> {
        match self {
            Self::CwThreshold => Some(0),
            Self::CwRfGain => Some(1),
            Self::CwVolume => Some(2),
            Self::CwTap7 => Some(3),
            Self::CwHold7 => Some(4),
            Self::CwBreakIn => Some(5),
            _ => None,
        }
    }

    /// Local sidetone choices have their own checked persistent word. Field lookup neither modifies the keyer nor starts a transition.
    pub(super) const fn tail_field(self) -> Option<usize> {
        match self {
            Self::CwTailShape => Some(0),
            Self::CwToneRelease => Some(1),
            _ => None,
        }
    }

    pub(super) const fn cw_field(self) -> Option<usize> {
        match self {
            Self::CwKey => Some(0),
            Self::CwReverse => Some(1),
            Self::CwSpeed => Some(2),
            Self::CwPitch => Some(3),
            Self::CwHang => Some(4),
            Self::CwAudio => Some(5),
            Self::CwInput => Some(6),
            Self::CwQsk => Some(7),
            _ => None,
        }
    }

    #[inline(never)]
    const fn count(self) -> u32 {
        if let Some(field) = self.tail_field() {
            return crate::cw_tail::Settings::count(field);
        }
        if let Some(field) = self.vox_field() {
            return crate::vox::Settings::count(field);
        }
        if let Some(field) = self.control_field() {
            return crate::cw_controls::Controls::count(field);
        }
        match self {
            Self::Sql => 10,
            #[cfg(feature = "ptt-id")]
            Self::MyId => 65_536,
            #[cfg(feature = "ptt-id")]
            Self::PttId => 3,
            Self::CwKey => 4,
            Self::CwSpeed => 31,
            Self::CwStartup => if cfg!(feature = "cw-debug") { 2 } else { 1 },
            Self::CwSetupWait => if cfg!(feature = "cw-debug") { 4 } else { 1 },
            Self::CwPitch => 7,
            Self::CwHang => 16,
            Self::CwInput => if cfg!(feature = "cw-debug") { 3 } else { 2 },
            Self::Demod => if cfg!(feature = "cw") { 3 } else { 2 },
            Self::HomeRowA | Self::HomeRowB | Self::HomeRowC => 14,
            Self::SlopeDelta => 500,

            Self::Slot => 16,
            Self::Step | Self::SpectrumStep => crate::steps::COUNT,
            Self::Refresh => 3,
            Self::Roger => crate::app::sound::ROGER_COUNT,
            Self::Power => crate::app::tx_options::POWER_COUNT as u32,
            Self::Tot => crate::app::tx_options::timeout_count(),
            Self::Autosave | Self::ScanResume
                | Self::HomeLayout | Self::BatteryDisplay
                | Self::MenuStyle | Self::TxVisual => 3,
            Self::UiBeep | Self::HomeMeter => 4,
            Self::HomeDetail => 6,
            Self::SpectrumRssi => 33,
            Self::SpectrumNoise => 9,
            Self::ScanDwell | Self::ScanHold => 4,
            Self::Permit => crate::app::sound::PERMIT_COUNT,
            _ => 2,
        }
    }

    const fn title(self) -> &'static [u8] {
        match self {
            // Persistent CW settings exist in every composition, but an absent editor requires neither titles nor attached controls.
            #[cfg(feature = "cw")]
            Self::CwThreshold => b"CW DECODE THRESHOLD",
            #[cfg(feature = "cw")]
            Self::CwRfGain => b"CW RF GAIN",
            #[cfg(feature = "cw")]
            Self::CwVolume => b"CW TONE VOLUME",
            #[cfg(feature = "cw")]
            Self::CwTap7 => b"CW SEVEN TAP",
            #[cfg(feature = "cw")]
            Self::CwHold7 => b"CW SEVEN HOLD",
            #[cfg(feature = "cw")]
            Self::CwBreakIn => b"CW BREAK-IN / RX WAIT",
            #[cfg(feature = "cw")]
            Self::CwTailShape => b"CW LOCAL TAIL SHAPE",
            #[cfg(feature = "cw")]
            Self::CwToneRelease => b"CW TONE RELEASE / MS",
            #[cfg(feature = "cw-debug")]
            Self::CwStartup => b"CW START / RAM",
            #[cfg(feature = "cw-debug")]
            Self::CwSetupWait => b"CW SETUP WAITS / RAM",
            #[cfg(feature = "cw")]
            Self::CwKey => b"CW KEY",
            #[cfg(feature = "cw")]
            Self::CwReverse => b"CW PADDLES",
            #[cfg(feature = "cw")]
            Self::CwSpeed => b"CW SPEED / WPM",
            #[cfg(feature = "cw")]
            Self::CwPitch => b"CW TONE / HZ",
            #[cfg(feature = "cw")]
            Self::CwHang => b"CW TX HANG / MS",
            #[cfg(feature = "cw")]
            Self::CwAudio => b"CW RX AUDIO",
            #[cfg(feature = "cw")]
            Self::CwInput => b"CW INPUT",
            #[cfg(feature = "cw")]
            Self::CwQsk => b"CW QSK / RF",

            #[cfg(not(feature = "cw"))]
            Self::CwThreshold | Self::CwRfGain | Self::CwVolume
                | Self::CwTap7 | Self::CwHold7 | Self::CwBreakIn
                | Self::CwTailShape | Self::CwToneRelease
                | Self::CwKey | Self::CwReverse | Self::CwSpeed
                | Self::CwPitch | Self::CwHang | Self::CwAudio
                | Self::CwInput | Self::CwQsk => b"",

            #[cfg(not(feature = "cw-debug"))]
            Self::CwStartup | Self::CwSetupWait => b"",
            Self::Rx => b"RECEIVE",
            Self::Vfo => b"VFO",
            Self::Mode => b"TUNING MODE",
            Self::Band => b"RECEIVE PATH",
            Self::Width => b"CHANNEL WIDTH",
            Self::Demod => b"RX MODULATION",
            Self::Step => b"TUNING STEP",
            Self::Sql => b"SQUELCH",
            Self::Monitor => b"MONITOR",
            Self::Light => b"BACKLIGHT",
            Self::Refresh => b"SCREEN REFRESH",
            Self::Slot => b"CHANNEL SLOT",
            Self::Roger => b"ROGER TAIL",
            Self::Permit => b"TALK PERMIT",
            Self::BootTone => b"BOOT TONE",
            Self::Power => b"TRANSMIT POWER",
            Self::Ham => b"HAM MODE",
            #[cfg(feature = "ptt-id")]
            Self::MyId => b"MY ID / DECIMAL",
            #[cfg(feature = "ptt-id")]
            Self::PttId => b"PTT ID / EOT",
            #[cfg(feature = "ptt-id")]
            Self::IdReceive => b"TID16 RECEIVE",
            Self::Tot => b"TRANSMIT TIMEOUT",
            Self::DualWatch => b"DUAL WATCH",
            #[cfg(not(feature = "cw"))]
            Self::VoxEnabled => b"VOX ENABLE",
            #[cfg(not(feature = "cw"))]
            Self::VoxThreshold => b"VOX THRESHOLD / RAW",
            #[cfg(not(feature = "cw"))]
            Self::VoxHang => b"VOX HOLD / SECONDS",

            #[cfg(feature = "cw")]
            Self::VoxEnabled | Self::VoxThreshold | Self::VoxHang => b"",
            Self::TxCompression => b"TX COMPRESSION / MIC",
            Self::MicAgc => b"MIC AUTOMATIC GAIN",
            #[cfg(feature = "fam")]
            Self::SlopeEnabled => b"SLOPECAST ENABLE",
            #[cfg(feature = "fam")]
            Self::SlopeSide => b"SC-FM TX SIDE",
            #[cfg(feature = "fam")]
            Self::SlopeDelta => b"SC-FM SHIFT KHZ",
            #[cfg(feature = "fam")]
            Self::SlopeWidth => b"SC-FM TX WIDTH",

            #[cfg(not(feature = "fam"))]
            Self::SlopeEnabled | Self::SlopeSide
                | Self::SlopeDelta | Self::SlopeWidth => b"",


            Self::Autosave => b"AUTOSAVE",
            Self::ScanDwell => b"SCAN DWELL",
            Self::ScanHold => b"SCAN HOLD",
            Self::ScanResume => b"SCAN RESUME",
            Self::ScanDirection => b"SCAN DIRECTION",
            Self::ScanSkip => b"SKIP SELECTED SLOT",
            #[cfg(feature = "spectrum")]
            Self::SpectrumEnabled => b"SPECTRUM",
            #[cfg(feature = "spectrum")]
            Self::SpectrumStep => b"SPECTRUM STEP",
            #[cfg(feature = "spectrum")]
            Self::SpectrumRssi => b"SPECTRUM RSSI",
            #[cfg(feature = "spectrum")]
            Self::SpectrumNoise => b"SPECTRUM NOISE",

            #[cfg(not(feature = "spectrum"))]
            Self::SpectrumEnabled | Self::SpectrumStep
                | Self::SpectrumRssi | Self::SpectrumNoise => b"",
            Self::HomeLayout => b"HOME LAYOUT",
            Self::HomeRowA => b"HOME ROW A",
            Self::HomeRowB => b"HOME ROW B",
            Self::HomeRowC => b"HOME ROW C",
            Self::HomePrimary => b"PRIMARY DISPLAY",
            Self::HomeDetail => b"HOME INFORMATION",
            Self::HomeMeter => b"RECEIVE METER",
            Self::BatteryDisplay => b"BATTERY DISPLAY",
            Self::MenuStyle => b"MENU STYLE",
            Self::UiBeep => b"UI FEEDBACK",
            Self::TxVisual => b"TX VISUALIZATION",
            Self::UiHints => b"OPTIONAL HINTS",
        }
    }

    /// Runtime callers use one catalog lookup boundary. Constant fixtures can evaluate the same vocabulary without emitting a runtime call.
    #[inline(never)]
    const fn text(self, value: u32) -> &'static [u8] {
        match self {
            Self::Rx | Self::Monitor | Self::Light | Self::BootTone
                | Self::Ham | Self::DualWatch | Self::SlopeEnabled =>
            {
                if value == 0 { b"OFF" } else { b"ON" }
            }
            Self::SlopeSide => if value == 0 { b"LOWER" } else { b"UPPER" },
            Self::SlopeWidth => if value == 0 { b"WIDE" } else { b"NARROW" },
            Self::SlopeDelta => b"",
            Self::VoxEnabled | Self::MicAgc => {
                if value == 0 { b"OFF" } else { b"ON" }
            }
            Self::TxCompression => if value == 0 { b"OFF" } else { b"2:1" },
            Self::VoxThreshold | Self::VoxHang => b"",
            Self::CwThreshold | Self::CwVolume | Self::CwToneRelease
                | Self::CwSpeed | Self::CwPitch | Self::CwHang => b"",

            #[cfg(feature = "cw")]
            Self::CwRfGain => crate::cw_controls::gain_name(value),
            #[cfg(feature = "cw")]
            Self::CwBreakIn => crate::cw_controls::breakin_name(value),
            #[cfg(feature = "cw")]
            Self::CwTailShape => crate::cw_tail::shape_name(value),
            #[cfg(feature = "cw")]
            Self::CwTap7 | Self::CwHold7 => crate::cw_controls::action_name(value),

            #[cfg(feature = "cw")]
            Self::CwKey => match value {
                0 => b"STRAIGHT 1",
                1 => b"STRAIGHT 2",
                2 => b"IAMBIC A",
                _ => b"IAMBIC B",
            },

            #[cfg(feature = "cw")]
            Self::CwQsk => if value == 0 { b"OFF / TRAIN" } else { b"ON" },
            #[cfg(feature = "cw")]
            Self::CwReverse => if value == 0 { b"NORMAL" } else { b"REVERSE" },
            #[cfg(feature = "cw")]
            Self::CwAudio => if value == 0 { b"OPEN" } else { b"GATED" },

            #[cfg(feature = "cw")]
            Self::CwInput => if cfg!(feature = "cw-debug") {
                match value { 0 => b"LOCAL", 1 => b"USB TEST", _ => b"USB KEY" }
            } else {
                match value { 0 => b"LOCAL", 1 => b"USB KEY", _ => b"USB TEST" }
            },

            #[cfg(feature = "cw-debug")]
            Self::CwStartup => if value == 0 { b"SYNC" } else { b"RF FIRST" },

            #[cfg(feature = "cw-debug")]
            Self::CwSetupWait => match value {
                0 => b"KEEP ALL",
                1 => b"SKIP AUDIO",
                2 => b"SKIP RF",
                _ => b"SKIP BOTH",
            },

            #[cfg(not(feature = "cw"))]
            Self::CwRfGain | Self::CwBreakIn | Self::CwTailShape
                | Self::CwTap7 | Self::CwHold7 | Self::CwKey
                | Self::CwQsk | Self::CwReverse | Self::CwAudio
                | Self::CwInput => b"",

            #[cfg(not(feature = "cw-debug"))]
            Self::CwStartup | Self::CwSetupWait => b"",
            Self::Vfo => if value == 0 { b"A" } else { b"B" },
            Self::Mode => if value == 0 { b"VFO" } else { b"MR" },
            Self::Band => if value == 0 { b"LOW" } else { b"HIGH" },
            Self::Width => if value == 0 { b"WIDE" } else { b"NARROW" },
            Self::Demod => match value { 0 => b"FM", 1 => b"AM", _ => b"CW" },
            Self::Step => crate::steps::label(value),
            Self::HomeRowA | Self::HomeRowB | Self::HomeRowC => {
                crate::app::home::row_name(value as u8)
            }
            Self::Refresh => match value { 0 => b"125MS", 1 => b"250MS", _ => b"500MS" },
            Self::Sql | Self::Slot => b"",
            #[cfg(feature = "ptt-id")]
            Self::MyId => b"",
            #[cfg(feature = "ptt-id")]
            Self::PttId => crate::ptt_id::name(value as u8),
            #[cfg(feature = "ptt-id")]
            Self::IdReceive => if value == 0 { b"OFF" } else { b"ON" },
            Self::Power => crate::app::tx_policy::power_name(value as u8),
            Self::Tot => crate::app::tx_options::timeout_name(value),
            Self::Autosave => match value {
                0 => b"NO AUTO",
                1 => b"WARN",
                _ => b"AUTO",
            },
            Self::ScanDwell => match value {
                0 => b"200MS",
                1 => b"300MS",
                2 => b"500MS",
                _ => b"1000MS",
            },
            Self::ScanHold => match value {
                0 => b"300MS",
                1 => b"500MS",
                2 => b"1000MS",
                _ => b"2000MS",
            },
            Self::ScanResume => match value {
                0 => b"CARRIER",
                1 => b"TIMED",
                _ => b"STOP",
            },
            Self::ScanDirection => if value == 0 { b"UP" } else { b"DOWN" },
            Self::ScanSkip => if value == 0 { b"INCLUDE" } else { b"SKIP" },
            Self::SpectrumEnabled => if value == 0 { b"OFF" } else { b"ON" },
            Self::SpectrumStep => crate::steps::label(value),
            Self::SpectrumRssi | Self::SpectrumNoise => b"",
            Self::HomeLayout => match value {
                0 => b"CLEAN", 1 => b"PANEL", _ => b"DETAIL",
            },
            Self::HomePrimary => if value == 0 { b"FREQ" } else { b"NAME" },
            Self::HomeDetail => match value {
                0 => b"PROFILE",
                1 => b"SIGNAL",
                2 => b"BATTERY",
                3 => b"OTHER",
                4 => b"UPTIME",
                _ => b"OFF",
            },
            Self::HomeMeter => match value {
                0 => b"OFF",
                1 => b"BAR",
                2 => b"SEG",
                _ => b"S-METER",
            },
            Self::BatteryDisplay => match value {
                0 => b"ICON", 1 => b"VOLTS", _ => b"OFF",
            },
            Self::MenuStyle => match value {
                0 => b"CURSOR", 1 => b"INVERSE", _ => b"OUTLINE",
            },
            Self::UiBeep => match value {
                0 => b"OFF", 1 => b"KEYS", 2 => b"ACTIONS", _ => b"ALL",
            },
            Self::TxVisual => match value {
                0 => b"OFF", 1 => b"LEVEL", _ => b"HISTORY",
            },
            Self::UiHints => if value == 0 { b"OFF" } else { b"ON" },
            Self::Roger => match value {
                0 => b"OFF",
                1 => b"SINGLE",
                2 => b"PAIR",
                3 => b"TRIPLE",
                4 => b"MDC",
                5 => b"CLEAN END",
                6 => b"CODE K",
                7 => b"SHORT END",
                8 => b"LOW END",
                9 => b"DOUBLE END",
                10 => b"CHIME END",
                11 => b"K5 PAIR",
                12 => b"ZIP",
                13 => b"ORBIT",
                14 => b"MORSE SK",
                15 => b"QUIN OUT",
                16 => b"K5 STOCK",
                17 => b"HEAVY",
                18 => b"SLIDE",
                19 => b"TRILL",
                _ => b"MORSE R",
            },
            Self::Permit => match value {
                0 => b"OFF",
                1 => b"TICK",
                2 => b"RISE",
                3 => b"PAIR",
                4 => b"MOTO TRI",
                5 => b"READY",
                6 => b"LOW PAIR",
                7 => b"SOFT RDY",
                8 => b"PRO PAIR",
                9 => b"SOFT TRI",
                10 => b"K5 TICK",
                11 => b"SNAP",
                12 => b"SONAR",
                13 => b"FANFARE",
                14 => b"TRBO",
                15 => b"TPT 910",
                16 => b"QUIN IN",
                17 => b"GATE",
                _ => b"UPLINK",
            },
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Values {
    pub(super) rx: bool,
    pub(super) dual_watch: bool,
    pub(super) vfo: usize,
    pub(super) channel: bool,
    pub(super) populated: bool,
    pub(super) slot_populated: bool,
    pub(super) uhf: bool,
    pub(super) narrow: bool,
    pub(super) am: bool,
    pub(super) cw: bool,
    pub(super) cw_settings: crate::cw::Settings,
    pub(super) cw_controls: crate::cw_controls::Controls,
    pub(super) cw_tail: crate::cw_tail::Settings,
    pub(super) cw_startup: u8,
    pub(super) cw_setup_wait: u8,
    pub(super) step: u32,
    pub(super) sql: u8,
    pub(super) monitor: bool,
    pub(super) light: bool,
    pub(super) period: u32,
    pub(super) slot: usize,
    pub(super) sounds: crate::app::sound::Settings,
    #[cfg(feature = "ptt-id")]
    pub(super) identification: crate::ptt_id::Settings,
    pub(super) vox: crate::vox::Settings,
    pub(super) voice: crate::voice::Settings,
    pub(super) slope: crate::slope::Settings,
    pub(super) slope_frequency: Result<u32, u32>,
    pub(super) ham: bool,
    pub(super) power: u8,
    pub(super) tot: u8,
    pub(super) tx_signal: u16,
    pub(super) rx_signal: u16,
    pub(super) dirty: bool,
    pub(super) preferences: crate::app::preferences::Preferences,
    pub(super) appearance: crate::app::appearance::Settings,
}

impl Values {
    #[inline(never)]
    const fn value(&self, setting: Setting) -> u32 {
        // Hidden choices remain in the checked settings snapshot. A menu projection needs only the fields available to its composition.
        if cfg!(feature = "cw") {
            if let Some(field) = setting.tail_field() {
                return self.cw_tail.value(field);
            }
            if let Some(field) = setting.control_field() {
                return self.cw_controls.value(field);
            }
        } else if let Some(field) = setting.vox_field() {
            return self.vox.value(field);
        }

        match setting {
            Setting::CwStartup => self.cw_startup as u32,
            Setting::CwSetupWait => self.cw_setup_wait as u32,
            Setting::CwThreshold | Setting::CwRfGain | Setting::CwVolume
                | Setting::CwTap7 | Setting::CwHold7 | Setting::CwBreakIn
                | Setting::CwTailShape | Setting::CwToneRelease
                | Setting::VoxEnabled | Setting::VoxThreshold | Setting::VoxHang => 0,
            Setting::CwKey | Setting::CwReverse | Setting::CwSpeed
                | Setting::CwPitch | Setting::CwHang | Setting::CwQsk
                | Setting::CwAudio | Setting::CwInput =>
            {
                if !cfg!(feature = "cw") {
                    return 0;
                }

                match setting {
                    Setting::CwKey => self.cw_settings.mode as u32,
                    Setting::CwReverse => self.cw_settings.reverse as u32,
                    Setting::CwSpeed => self.cw_settings.wpm as u32 - 5,
                    Setting::CwPitch => (self.cw_settings.pitch as u32 - 400) / 100,
                    Setting::CwHang => self.cw_settings.hang_index(),
                    Setting::CwQsk => self.cw_settings.qsk as u32,
                    Setting::CwAudio => self.cw_settings.gated as u32,
                    _ if cfg!(feature = "cw-debug") => self.cw_settings.input as u32,
                    _ => match self.cw_settings.input { 0 => 0, 2 => 1, _ => 2 },
                }
            }
            Setting::Rx => self.rx as u32,
            Setting::DualWatch => self.dual_watch as u32,
            Setting::SlopeEnabled => self.slope.enabled as u32,
            Setting::SlopeSide => self.slope.upper as u32,
            Setting::SlopeDelta => self.slope.delta as u32 - 1,
            Setting::SlopeWidth => self.slope.narrow as u32,
            Setting::Vfo => self.vfo as u32,
            Setting::Mode => self.channel as u32,
            Setting::Band => self.uhf as u32,
            Setting::Width => self.narrow as u32,
            Setting::Demod => if self.cw { 2 } else { self.am as u32 },
            Setting::Step => crate::steps::selection(self.step),
            Setting::Sql => self.sql as u32,
            Setting::Monitor => self.monitor as u32,
            Setting::Light => self.light as u32,
            Setting::Refresh => match self.period { 125 => 0, 250 => 1, _ => 2 },
            Setting::Slot => self.slot as u32,
            #[cfg(feature = "ptt-id")]
            Setting::MyId => self.identification.number as u32,
            #[cfg(feature = "ptt-id")]
            Setting::PttId => self.identification.transmit as u32,
            #[cfg(feature = "ptt-id")]
            Setting::IdReceive => self.identification.receive as u32,
            Setting::Roger => self.sounds.roger as u32,
            Setting::Permit => self.sounds.permit as u32,
            Setting::BootTone => self.sounds.boot as u32,
            Setting::TxCompression => self.voice.compression as u32,
            Setting::MicAgc => self.voice.agc as u32,
            Setting::Ham => self.ham as u32,
            Setting::Power => self.power as u32,
            Setting::Tot => self.tot as u32,


            Setting::HomeLayout => self.appearance.layout as u32,
            Setting::HomeRowA => self.appearance.rows[0] as u32,
            Setting::HomeRowB => self.appearance.rows[1] as u32,
            Setting::HomeRowC => self.appearance.rows[2] as u32,
            Setting::HomePrimary => self.appearance.primary as u32,
            Setting::HomeDetail => self.appearance.detail as u32,
            Setting::HomeMeter => self.appearance.meter as u32,
            Setting::BatteryDisplay => self.appearance.battery as u32,
            Setting::MenuStyle => self.appearance.menu as u32,
            Setting::UiBeep => self.appearance.beeps as u32,
            Setting::TxVisual => self.appearance.tx_visual as u32,
            Setting::UiHints => self.appearance.hints as u32,
            Setting::Autosave => self.preferences.autosave as u32,
            Setting::ScanDwell => self.preferences.dwell as u32,
            Setting::ScanHold => self.preferences.hold as u32,
            Setting::ScanResume => self.preferences.resume as u32,
            Setting::ScanDirection => self.preferences.reverse as u32,
            Setting::ScanSkip => self.preferences.skipped(self.slot) as u32,
            Setting::SpectrumEnabled => self.preferences.spectrum as u32,
            Setting::SpectrumStep => crate::steps::selection(
                crate::steps::hz(self.preferences.spectrum_step as u32),
            ),
            Setting::SpectrumRssi => {
                if self.preferences.spectrum_rssi == 511 {
                    32
                } else {
                    self.preferences.spectrum_rssi as u32 / 16
                }
            }
            Setting::SpectrumNoise => {
                if self.preferences.spectrum_noise == 127 {
                    8
                } else {
                    self.preferences.spectrum_noise as u32 / 16
                }
            }
        }
    }

    const fn editable(&self, setting: Setting) -> bool {
        match setting {
            Setting::Width => !self.channel && !self.cw,
            Setting::Step => !self.channel,
            Setting::Band | Setting::Demod | Setting::DualWatch => !self.channel,
            Setting::Rx => self.populated,
            _ => true,
        }
    }
}

#[derive(Clone, Copy)]
struct Editor {
    setting: Setting,
    value: u32,
    increment: u32,
}

pub(super) enum Effect {
    Home,
    Set(Setting, u32),
    Audition(super::feedback::Cue),
    Action(Action),
    File(FileAction),
    Test(crate::debug::Test),
}

pub(super) struct Menu {
    root: usize,
    group: Option<Group>,
    cursors: [usize; 11],
    editor: Option<Editor>,
    confirmation: Option<Confirmation>,
    note: Option<&'static [u8]>,
}

impl Menu {
    pub(super) const fn new() -> Self {
        Self {
            root: 0,
            group: None,
            cursors: [0; 11],
            editor: None,
            confirmation: None,
            note: None,
        }
    }

    pub(super) const fn open(&mut self) {
        self.group = None;
        self.editor = None;
        self.confirmation = None;
        self.note = None;
    }

    /// Open the native CW page or one detached candidate. No setting is applied until its ordinary Menu confirmation emits Set.
    #[cfg(feature = "cw")]
    pub(super) const fn open_cw(&mut self, setting: Option<Setting>, values: Values) {
        self.open();
        self.group = Some(Group::Cw);
        if let Some(setting) = setting {
            self.editor = Some(Editor {
                setting,
                value: values.value(setting) % setting.count(),
                increment: 1,
            });
        }
    }

    const fn selected(&self) -> usize {
        match self.group {
            Some(group) => self.cursors[group.index()],
            None => self.root,
        }
    }

    const fn count(&self) -> usize {
        match self.group {
            Some(group) => page_count(group),
            None => GROUPS.len(),
        }
    }

    pub(super) const fn key(&mut self, event: Event, values: Values) -> Option<Effect> {
        if !matches!(event.edge, Edge::Down | Edge::Repeat) {
            return None;
        }
        let down = matches!(event.edge, Edge::Down);

        #[cfg(feature = "ptt-id")]
        if down {
            if let Some(mut editor) = self.editor {
                if matches!(editor.setting, Setting::MyId) {
                    // Increment zero marks the untouched initial number. The first decimal digit replaces that number. Subsequent digits append within a checked u16 range. A rejected digit leaves the valid candidate intact.
                    if let Some(position) = digit_position(event.key) {
                        let digit = if position == 9 {
                            0
                        } else {
                            position as u32 + 1
                        };

                        let previous = if editor.increment == 0 {
                            0
                        } else {
                            editor.value
                        };

                        let next = previous * 10 + digit;

                        if next <= 65535 {
                            editor.value = next;
                            editor.increment = 1;
                            self.editor = Some(editor);
                            self.note = None;
                        } else {
                            self.note = Some(b"MAXIMUM ID 65535");
                        }

                        return None;
                    }

                    if matches!(event.key, Key::F) {
                        editor.value /= 10;
                        editor.increment = 1;
                        self.editor = Some(editor);
                        self.note = None;
                        return None;
                    }

                    if matches!(event.key, Key::Menu) && self.note.is_some() {
                        // An overflowed candidate requires correction or Exit.
                        return None;
                    }
                }
            }
        }

        if down && self.editor.is_none() && self.confirmation.is_none() {
            if let Some(position) = digit_position(event.key) {
                if position < self.count() {
                    match self.group {
                        Some(group) => self.cursors[group.index()] = position,
                        None => self.root = position,
                    }

                    self.note = None;
                }

                return None;
            }
        }

        if matches!(event.key, Key::Exit) && down {
            self.note = None;
            if self.confirmation.is_some() {
                self.confirmation = None;
            } else if self.editor.is_some() {
                self.editor = None;
            } else if let Some(group) = self.group {
                self.group = if matches!(group, Group::Vfo | Group::Slope | Group::Cw) {
                    Some(Group::Radio)
                } else {
                    None
                };
            } else {
                return Some(Effect::Home);
            }
            return None;
        }

        if down && matches!(event.key, Key::F) {
            if let Some(mut editor) = self.editor {
                // Audition consumes neither the detached setting nor its confirmation. Only Menu can emit a persistent Set effect.
                match editor.setting {
                    Setting::Roger => return Some(Effect::Audition(
                        super::feedback::Cue::Roger(editor.value as u8),
                    )),
                    Setting::Permit => return Some(Effect::Audition(
                        super::feedback::Cue::Permit(editor.value as u8),
                    )),
                    _ => {}
                }

                if matches!(editor.setting, Setting::SlopeDelta) {
                    editor.increment = if editor.increment == 10 { 1 } else { 10 };
                    self.editor = Some(editor);
                }
            }
            return None;
        }

        if matches!(event.key, Key::Up | Key::Down) {
            self.note = None;
            let up = matches!(event.key, Key::Up);

            if let Some(mut editor) = self.editor {
                let count = editor.setting.count();

                #[cfg(feature = "ptt-id")]
                if matches!(editor.setting, Setting::MyId) {
                    editor.increment = 1;
                }

                editor.value = if up {
                    (editor.value + editor.increment) % count
                } else {
                    (editor.value + count - editor.increment) % count
                };
                self.editor = Some(editor);
            } else if self.confirmation.is_none() {
                let count = self.count();
                let selected = self.selected();
                let next = if up {
                    (selected + count - 1) % count
                } else {
                    (selected + 1) % count
                };
                match self.group {
                    Some(group) => self.cursors[group.index()] = next,
                    None => self.root = next,
                }
            }
            return None;
        }

        if !matches!(event.key, Key::Menu) || !down {
            return None;
        }
        self.note = None;

        if let Some(action) = self.confirmation {
            self.confirmation = None;
            return Some(match action {
                Confirmation::Local(action) => Effect::Action(action),
                Confirmation::File(action) => Effect::File(action),
                Confirmation::Test(test) => Effect::Test(test),
            });
        }
        if let Some(editor) = self.editor {
            self.editor = None;
            return Some(Effect::Set(editor.setting, editor.value));
        }

        let group = match self.group {
            Some(group) => group,
            None => {
                self.group = Some(GROUPS[self.root]);
                return None;
            }
        };
        let item = ordered_item(group, self.selected());

        match item.kind {
            Kind::Page(Group::Slope) if !cfg!(feature = "fam") => {
                self.note = Some(b"SLOPECAST NOT IN THIS IMAGE");
            }
            Kind::Page(Group::Vfo) if values.channel => {
                self.note = Some(b"SELECT VFO MODE FIRST");
            }
            Kind::Page(group) => self.group = Some(group),
            Kind::Setting(setting) => {
                #[cfg(feature = "ptt-id")]
                if matches!(setting, Setting::PttId)
                    && values.identification.number == 0
                {
                    self.note = Some(b"SET MY ID FIRST");
                    return None;
                }

                if values.editable(setting) {
                    let increment = if matches!(setting, Setting::SlopeDelta) {
                        10
                    } else {
                        1
                    };

                    #[cfg(feature = "ptt-id")]
                    let increment = if matches!(setting, Setting::MyId) {
                        0
                    } else {
                        increment
                    };

                    self.editor = Some(Editor {
                        setting,
                        value: values.value(setting) % setting.count(),
                        increment,
                    });
                } else {
                    self.note = Some(if matches!(setting, Setting::Rx) {
                        b"SELECT A POPULATED CHANNEL"
                    } else {
                        b"SELECT VFO MODE FIRST"
                    });
                }
            }
            Kind::Action(Action::TxRoute | Action::TxSignal | Action::RxSignal) if values.channel => {
                self.note = Some(b"SELECT VFO MODE FIRST");
            }
            Kind::Local(Action::SaveChannel) if values.channel => {
                self.note = Some(b"SELECT VFO TO STORE A CHANNEL");
            }
            Kind::Action(Action::EditChannel) | Kind::Local(Action::DeleteChannel)
                if !values.slot_populated =>
            {
                self.note = Some(b"SELECT A POPULATED CHANNEL");
            }
            Kind::Action(action) => return Some(Effect::Action(action)),
            Kind::Local(action) => {
                self.confirmation = Some(Confirmation::Local(action));
            }
            Kind::File(action) => self.confirmation = Some(Confirmation::File(action)),
            Kind::Test(test) => self.confirmation = Some(Confirmation::Test(test)),
        }
        None
    }

    /// Lists and detached editors share value formatting. Coordinates and font size remain arguments; neither caller owns another formatter.
    #[inline(never)]
    fn draw_value(frame: &mut Frame, x: i16, y: i16, setting: Setting, value: u32, size: Size) {
        match setting {

            #[cfg(feature = "fam")]
            Setting::SlopeDelta => {
                frame.text_size(x, y, &crate::slope::khz((value + 1) as u16), size);
            }

            Setting::CwThreshold | Setting::VoxThreshold | Setting::VoxHang => {
                widgets::number(frame, x, y, value + 1, size);
            }

            #[cfg(feature = "cw")]
            Setting::CwVolume | Setting::CwToneRelease => {
                widgets::number(frame, x, y, value, size);
            }

            #[cfg(feature = "cw")]
            Setting::CwSpeed => widgets::number(frame, x, y, value + 5, size),
            #[cfg(feature = "cw")]
            Setting::CwPitch => widgets::number(frame, x, y, 400 + value * 100, size),
            #[cfg(feature = "cw")]
            Setting::CwHang => widgets::number(
                frame, x, y, crate::cw::Settings::hang_at(value) as u32, size,
            ),
            #[cfg(feature = "ptt-id")]
            Setting::MyId => widgets::number(frame, x, y, value, size),
            Setting::Sql => widgets::number(frame, x, y, value, size),
            #[cfg(feature = "spectrum")]
            Setting::SpectrumRssi => {
                widgets::number(frame, x, y, if value == 32 { 511 } else { value * 16 }, size);
            }

            #[cfg(feature = "spectrum")]
            Setting::SpectrumNoise => {
                widgets::number(frame, x, y, if value == 8 { 127 } else { value * 16 }, size);
            }
            Setting::Slot => widgets::number(frame, x, y, value + 1, size),
            _ => frame.text_size(x, y, setting.text(value), size),
        }
    }

    pub(super) fn render(&self, frame: &mut Frame, values: Values) {
        frame.clear();

        if let Some(action) = self.confirmation {
            frame.text(2, 0, b"CONFIRM");
            frame.fill(0, 8, 128, 1, true);
            let title: &[u8] = match action {
                Confirmation::Local(Action::SaveChannel) => b"STORE",
                Confirmation::Local(Action::DeleteChannel) => b"DELETE",
                Confirmation::Local(_) => b"CHANGE",
                Confirmation::File(FileAction::Save) => b"SAVE",
                Confirmation::File(FileAction::Load) => b"LOAD",
                Confirmation::File(FileAction::ResetRam) => b"RESET",
                #[cfg(any(not(feature = "cw"), feature = "cw-debug"))]
                Confirmation::File(FileAction::TestTorn) => b"TORN",
                Confirmation::Test(crate::debug::Test::Fault) => b"FAULT",
                Confirmation::Test(crate::debug::Test::Watchdog) => b"IWDG",
                Confirmation::Test(crate::debug::Test::Reentry) => b"RAM",
            };
            frame.text_size(10, 18, title, Size::Large);
            let hint: &[u8] = match action {
                Confirmation::Local(Action::SaveChannel) => b"Replace selected slot in RAM",
                Confirmation::Local(Action::DeleteChannel) => b"Clear selected slot in RAM",
                Confirmation::Local(_) => b"Apply a RAM-only change",
                Confirmation::File(FileAction::Save) => b"Commit settings and channels",
                Confirmation::File(FileAction::Load) if values.dirty => {
                    b"UNSAVED RAM CHANGES WILL BE LOST"
                }
                Confirmation::File(FileAction::ResetRam) if values.dirty => {
                    b"UNSAVED RAM CHANGES WILL BE LOST"
                }
                Confirmation::File(FileAction::Load) => b"Restore saved radio settings",
                Confirmation::File(FileAction::ResetRam) => b"RAM only. Saved copy remains",
                #[cfg(any(not(feature = "cw"), feature = "cw-debug"))]
                Confirmation::File(FileAction::TestTorn) => b"Test body without commit",
                Confirmation::Test(crate::debug::Test::Fault) => b"Exception. Unsaved RAM is lost",
                Confirmation::Test(crate::debug::Test::Watchdog) => b"Stop IWDG service. RAM is lost",
                Confirmation::Test(crate::debug::Test::Reentry) => b"App restart. Unsaved RAM is lost",
            };
            frame.text_size(2, 42, hint, Size::Small);
            if matches!(action, Confirmation::Local(_)) {
                frame.text_size(2, 49, b"SLOT", Size::Small);
                widgets::number(frame, 26, 49, values.slot as u32 + 1, Size::Small);
                frame.text_size(48, 49, b"FLASH UNCHANGED", Size::Small);
            }
            frame.text_size(2, 56, b"MENU CONFIRM / EXIT CANCEL", Size::Small);
            return;
        }

        if let Some(editor) = self.editor {
            frame.text(2, 0, editor.setting.title());
            frame.fill(0, 8, 128, 1, true);
            Self::draw_value(frame, 12, 20, editor.setting, editor.value, Size::Large);

            #[cfg(feature = "ptt-id")]
            if matches!(editor.setting, Setting::MyId) {
                frame.text_size(
                    2, 44,
                    self.note.unwrap_or(b"DIGITS / F DELETE / 0 CLEAR"),
                    Size::Small,
                );

                frame.text_size(
                    2, 56, b"MENU APPLY / EXIT CANCEL", Size::Small,
                );
                return;
            }
            frame.text_size(2, 44, if matches!(editor.setting, Setting::Roger)
                && editor.value == 4
            {
                b"MDC / NO LOCAL PREVIEW"
            } else if matches!(editor.setting, Setting::Roger | Setting::Permit) {
                if editor.value == 0 {
                    b"OFF / NO SOUND"
                } else {
                    b"F LISTEN / IDLE RX ONLY"
                }
            } else if cfg!(feature = "fam")
                && matches!(editor.setting, Setting::SlopeDelta)
            {
                if editor.increment == 10 {
                    b"STEP 1.0 KHZ / F: 0.1 KHZ"
                } else {
                    b"STEP 0.1 KHZ / F: 1.0 KHZ"
                }
            } else {
                b"UP INCREASE / DOWN DECREASE"
            }, Size::Small);
            if editor.setting.vox_field().is_some() {
                frame.text_size(2, 51, b"VOICE HOME / QUIET BEFORE TX", Size::Small);
            }
            frame.text_size(2, 56, b"MENU APPLY / EXIT CANCEL", Size::Small);
            return;
        }

        let title = self.group.map_or(b"MENU" as &[u8], Group::title);
        frame.text(2, 0, title);

        if values.dirty {
            frame.text_size(88, 1, b"*", Size::Small);
        }

        widgets::number(frame, 101, 1, self.selected() as u32 + 1, Size::Small);
        frame.text_size(109, 1, b"/", Size::Small);
        widgets::number(frame, 113, 1, self.count() as u32, Size::Small);
        frame.fill(0, 8, 128, 1, true);

        let selected = self.selected();
        let first = selected.saturating_sub(3);
        for row in 0..4 {
            let index = first + row;
            if index >= self.count() { break; }
            let y = 11 + row as i16 * 10;

            match self.group {
                None => {
                    frame.text_size(17, y + 1, GROUPS[index].title(), Size::Small);
                    frame.text(112, y, b">");
                }
                Some(group) => {
                    let item = ordered_item(group, index);
                    frame.text_size(17, y + 1, item.label, Size::Small);
                    match item.kind {
                        Kind::Setting(setting) => {
                            Self::draw_value(frame, 90, y + 1, setting, values.value(setting), Size::Small);
                        }
                        Kind::Action(Action::RxSignal) => {
                            frame.text_size(
                                90, y + 1, &crate::tx_signal::text(values.rx_signal),
                                Size::Small,
                            );
                        }
                        Kind::Action(Action::TxSignal) => {
                            frame.text_size(
                                90, y + 1, &crate::tx_signal::text(values.tx_signal),
                                Size::Small,
                            );
                        }
                        Kind::Page(_) | Kind::Action(_) | Kind::Local(_)
                            | Kind::File(_) | Kind::Test(_) =>
                        {
                            frame.text(112, y, b">");
                        }
                    }
                }
            }
            widgets::number(frame, 2, y + 1, index as u32 + 1, Size::Small);

            if index == selected {
                match values.appearance.menu {
                    0 => {
                        frame.fill(0, y - 1, 1, 9, true);
                        frame.fill(122, y - 1, 1, 9, true);
                    }
                    1 => frame.invert(0, y - 1, 123, 9),
                    _ => frame.outline(0, y - 1, 123, 9, true),
                }
            }
        }

        widgets::scrollbar(frame, self.count(), first, 4);
        let hint = self.note.unwrap_or(match self.group {
            Some(group) => ordered_item(group, selected).hint,
            None => GROUPS[selected].hint(),
        });
        if cfg!(feature = "fam")
            && matches!(self.group, Some(Group::Slope)) && self.note.is_none()
        {
            if !values.am {
                frame.text_size(2, 52, b"SELECT AM TO USE SC-FM", Size::Small);
            } else {
                frame.text_size(2, 52, b"RF TX", Size::Small);
                match values.slope_frequency {
                    Ok(frequency) => widgets::frequency(
                        frame, 30, 52, frequency, Size::Small,
                    ),
                    Err(0x700C | 0x700F) => frame.text_size(
                        30, 52, b"DISABLED", Size::Small,
                    ),
                    Err(_) => frame.text_size(
                        30, 52, b"ROUTE OR RANGE REFUSED", Size::Small,
                    ),
                }
            }
        } else if values.appearance.hints || self.note.is_some() {
            frame.text_size(2, 52, hint, Size::Small);
        }

        frame.text_size(2, 58, b"MENU SELECT / EXIT BACK", Size::Small);
    }
}

const fn press(key: Key) -> Event {
    Event { key, edge: Edge::Down }
}

const fn find_label(group: Group, label: &[u8]) -> usize {
    let mut index = 0;

    while index < group.items().len() {
        let item = ordered_item(group, index);
        let mut same = item.label.len() == label.len();
        let mut byte = 0;

        while same && byte < label.len() {
            same = item.label[byte] == label[byte];
            byte += 1;
        }

        if same {
            return index;
        }

        index += 1;
    }

    panic!("menu label missing")
}

const _: () = {
    let values = Values {
        rx: false,
        dual_watch: false,
        vfo: 0,
        channel: false,
        populated: true,
        slot_populated: true,
        uhf: false,
        narrow: false,
        am: false,
        cw: false,
        cw_settings: crate::cw::Settings::new(),
        cw_controls: crate::cw_controls::Controls::new(),
        cw_tail: crate::cw_tail::Settings::new(),
        cw_startup: 0,
        cw_setup_wait: 0,
        step: 12500,
        sql: 3,
        monitor: false,
        light: true,
        period: 250,
        slot: 0,
        sounds: crate::app::sound::Settings::new(),
        #[cfg(feature = "ptt-id")]
        identification: crate::ptt_id::Settings::new(),
        vox: crate::vox::Settings::new(),
        voice: crate::voice::Settings::new(),
        slope: crate::slope::Settings::new(),
        slope_frequency: Err(0x700F),
        ham: true,
        power: 0,
        tot: crate::app::tx_options::DEFAULT_TOT,
        tx_signal: 0,
        rx_signal: 0,
        dirty: false,
        preferences: crate::app::preferences::Preferences::new(),
        appearance: crate::app::appearance::Settings::new(),
    };

    let mut group_index = 0;

    while group_index < GROUPS.len() {
        let group = GROUPS[group_index];
        let mut index = 1;

        while index < group.items().len() {
            let previous = ordered_item(group, index - 1);
            let current = ordered_item(group, index);
            assert!(!before(current, previous));
            index += 1;
        }

        group_index += 1;
    }

    let mut editor = Menu::new();
    editor.group = Some(Group::Radio);
    editor.cursors[Group::Radio.index()] = find_label(Group::Radio, b"Receive");

    assert!(editor.key(press(Key::Menu), values).is_none());
    assert!(editor.editor.is_some());
    assert!(editor.key(press(Key::Up), values).is_none());

    assert!(matches!(
        editor.key(press(Key::Menu), values),
        Some(Effect::Set(Setting::Rx, 1)),
    ));

    let mut audition = Menu::new();

    audition.editor = Some(Editor {
        setting: Setting::Roger,
        value: 14,
        increment: 1,
    });

    assert!(matches!(
        audition.key(press(Key::F), values),
        Some(Effect::Audition(super::feedback::Cue::Roger(14))),
    ));

    assert!(audition.editor.is_some());
    assert!(values.sounds.roger == 0);

    assert!(audition.key(Event {
        key: Key::F, edge: Edge::Repeat,
    }, values).is_none());

    assert!(audition.key(press(Key::Exit), values).is_none());
    assert!(audition.editor.is_none());

    audition.editor = Some(Editor {
        setting: Setting::Permit,
        value: 13,
        increment: 1,
    });

    assert!(matches!(
        audition.key(press(Key::F), values),
        Some(Effect::Audition(super::feedback::Cue::Permit(13))),
    ));

    assert!(matches!(
        audition.key(press(Key::Menu), values),
        Some(Effect::Set(Setting::Permit, 13)),
    ));

    assert!(values.sounds.permit == 0);

    let mut storage = Menu::new();
    storage.group = Some(Group::Storage);
    storage.cursors[Group::Storage.index()] = find_label(Group::Storage, b"Save");

    assert!(storage.key(press(Key::Menu), values).is_none());
    assert!(storage.confirmation.is_some());

    let repeated = Event { key: Key::Menu, edge: Edge::Repeat };
    assert!(storage.key(repeated, values).is_none());
    assert!(storage.confirmation.is_some());

    assert!(matches!(
        storage.key(press(Key::Menu), values),
        Some(Effect::File(FileAction::Save)),
    ));

    if cfg!(feature = "debug-tools") {
        let mut fault = Menu::new();
        fault.group = Some(Group::Tools);
        fault.cursors[Group::Tools.index()] = find_label(Group::Tools, b"Test fault");
    
        assert!(fault.key(press(Key::Menu), values).is_none());
        assert!(fault.confirmation.is_some());
        assert!(fault.key(repeated, values).is_none());
        assert!(fault.key(press(Key::Exit), values).is_none());
        assert!(fault.confirmation.is_none());
    
        assert!(fault.key(press(Key::Menu), values).is_none());
        assert!(matches!(
            fault.key(press(Key::Menu), values),
            Some(Effect::Test(crate::debug::Test::Fault)),
        ));
    }

    let mut replace = Menu::new();
    replace.group = Some(Group::Channels);
    replace.cursors[Group::Channels.index()] = find_label(Group::Channels, b"Store VFO");

    assert!(replace.key(press(Key::Menu), values).is_none());
    assert!(replace.confirmation.is_some());
    assert!(replace.key(repeated, values).is_none());

    assert!(matches!(
        replace.key(press(Key::Menu), values),
        Some(Effect::Action(Action::SaveChannel)),
    ));

    let mut empty = values;
    empty.slot_populated = false;

    let mut deletion = Menu::new();
    deletion.group = Some(Group::Channels);
    deletion.cursors[Group::Channels.index()] = find_label(Group::Channels, b"Delete");

    assert!(deletion.key(press(Key::Menu), empty).is_none());
    assert!(deletion.confirmation.is_none());
    assert!(deletion.note.is_some());

    let mut channel = values;
    channel.channel = true;

    let mut locked = Menu::new();
    locked.group = Some(Group::Vfo);
    locked.cursors[Group::Vfo.index()] = find_label(Group::Vfo, b"Band");

    assert!(locked.key(press(Key::Menu), channel).is_none());
    assert!(locked.editor.is_none());
    assert!(locked.note.is_some());

    let mut jumping = Menu::new();
    assert!(jumping.key(press(Key::Five), values).is_none());
    assert!(jumping.root == 4);
    assert!(jumping.group.is_none());

    jumping.group = Some(Group::Tools);
    assert!(jumping.key(press(Key::Zero), values).is_none());
    let expected = if cfg!(feature = "debug-tools") { 9 } else { 0 };
    assert!(jumping.selected() == expected);

    assert!(jumping.key(press(Key::Ptt), values).is_none());
    assert!(jumping.selected() == expected);

    assert!(DISPLAY.len() == if cfg!(feature = "debug-tools") { 14 } else { 13 });
    assert!(Setting::Step.count() == crate::steps::COUNT);
    assert!(Setting::SpectrumStep.count() == crate::steps::COUNT);
    assert!(values.value(Setting::Step) == 13);

    let mut cw_tuning = values;
    cw_tuning.cw = true;
    cw_tuning.step = 6_250;

    assert!(cw_tuning.editable(Setting::Step));
    assert!(!cw_tuning.editable(Setting::Width));
    assert!(cw_tuning.value(Setting::Step) == 9);
    assert!(!channel.editable(Setting::Step));

    let mut tuning_menu = Menu::new();
    tuning_menu.group = Some(Group::Vfo);
    tuning_menu.cursors[Group::Vfo.index()] =
        find_label(Group::Vfo, b"Step");

    assert!(tuning_menu.key(press(Key::Menu), cw_tuning).is_none());
    assert!(tuning_menu.key(press(Key::Down), cw_tuning).is_none());
    assert!(matches!(
        tuning_menu.key(press(Key::Menu), cw_tuning),
        Some(Effect::Set(Setting::Step, 8)),
    ));

    assert!(Setting::HomeRowA.count() == 14);
    assert!(Setting::HomeMeter.count() == 4);
    assert!(Setting::HomeMeter.text(3).len() == 7);
    assert!(Setting::HomeRowB.count() == 14);
    assert!(Setting::HomeRowC.count() == 14);
    assert!(Setting::Demod.count() == if cfg!(feature = "cw") { 3 } else { 2 });
    let tool_count = if cfg!(feature = "debug-tools") {
        if cfg!(feature = "uart") { 13 } else { 12 }
    } else if cfg!(feature = "diagnostics") {
        if cfg!(feature = "uart") { 4 } else { 3 }
    } else {
        0
    };
    assert!(TOOLS.len() == tool_count);



    assert!(Setting::Autosave.count() == 3);
    assert!(Setting::ScanDwell.count() == 4);
    assert!(Setting::ScanHold.count() == 4);
    assert!(Setting::ScanResume.count() == 3);

    assert!(GROUPS.len() == if cfg!(feature = "diagnostics") { 8 } else { 7 });

    let mut tools_pages = 0;
    let mut system_pages = 0;
    let mut group_at = 0;
    while group_at < GROUPS.len() {
        if matches!(GROUPS[group_at], Group::Tools) {
            tools_pages += 1;
            assert!(!TOOLS.is_empty());
        }
        if matches!(GROUPS[group_at], Group::System) {
            system_pages += 1;
        }
        group_at += 1;
    }
    assert!(system_pages == 1);
    assert!(tools_pages == if cfg!(feature = "diagnostics") { 1 } else { 0 });

    assert!(SYSTEM.len() == 2 + cfg!(feature = "cw-debug") as usize);
    let cw_count = if cfg!(feature = "cw-debug") {
        18
    } else if cfg!(feature = "cw") {
        16
    } else {
        0
    };

    assert!(CW.len() == cw_count);
    assert!(page_count(Group::Cw) == cw_count);
    assert!(CW_ORDER.len() == cw_count);
    assert!(Setting::CwStartup.count()
        == if cfg!(feature = "cw-debug") { 2 } else { 1 });
    assert!(Setting::CwSetupWait.count()
        == if cfg!(feature = "cw-debug") { 4 } else { 1 });
    assert!(Setting::CwTailShape.count() == 3);
    assert!(Setting::CwToneRelease.count() == 5);
    assert!(Setting::CwBreakIn.count() == 8);
    assert!(Setting::CwThreshold.count() == 511);
    assert!(Setting::CwRfGain.count() == 6);
    assert!(Setting::CwVolume.count() == 128);
    assert!(Setting::CwHang.count() == 16);
    assert!(Setting::CwQsk.count() == 2);
    assert!(Setting::CwSpeed.count() == 31);

    if cfg!(feature = "cw") {
        let mut cw_menu = Menu::new();
        cw_menu.group = Some(Group::Cw);
        cw_menu.cursors[Group::Cw.index()] =
            find_label(Group::Cw, b"Speed");

        assert!(cw_menu.key(press(Key::Menu), values).is_none());
        assert!(cw_menu.editor.is_some());
        assert!(cw_menu.key(press(Key::Up), values).is_none());
        assert!(cw_menu.key(press(Key::Exit), values).is_none());
        assert!(cw_menu.editor.is_none());
        assert!(values.cw_settings.wpm == 15);

        assert!(cw_menu.key(press(Key::Menu), values).is_none());
        assert!(cw_menu.key(press(Key::Up), values).is_none());
        assert!(matches!(
            cw_menu.key(press(Key::Menu), values),
            Some(Effect::Set(Setting::CwSpeed, 11)),
        ));

        assert!(cw_menu.key(press(Key::Exit), values).is_none());
        assert!(matches!(cw_menu.group, Some(Group::Radio)));
    } else {
        // An empty optional page contributes no packed records.
        assert!(CATALOG.first[10] == CATALOG.first[11]);
    }
    assert!(matches!(
        ordered_item(Group::System, find_label(Group::System, b"About")).kind,
        Kind::Action(Action::About),
    ));
    assert!(matches!(
        ordered_item(Group::System, find_label(Group::System, b"Controls")).kind,
        Kind::Action(Action::Help),
    ));

    let mut tool_at = 0;
    while tool_at < TOOLS.len() {
        assert!(!matches!(
            TOOLS[tool_at].kind,
            Kind::Action(Action::Help | Action::About),
        ));
        if !cfg!(feature = "debug-tools") {
            assert!(matches!(
                TOOLS[tool_at].kind,
                Kind::Action(Action::Stacks | Action::Power | Action::LastFault | Action::Serial),
            ));
        }
        tool_at += 1;
    }

    if cfg!(feature = "diagnostics") {
        assert!(matches!(
            ordered_item(Group::Tools, find_label(Group::Tools, b"Stack")).kind,
            Kind::Action(Action::Stacks),
        ));
        assert!(matches!(
            ordered_item(Group::Tools, find_label(Group::Tools, b"Power")).kind,
            Kind::Action(Action::Power),
        ));
        assert!(matches!(
            ordered_item(Group::Tools, find_label(Group::Tools, b"Last fault")).kind,
            Kind::Action(Action::LastFault),
        ));
        if cfg!(feature = "uart") {
            assert!(matches!(
                ordered_item(Group::Tools, find_label(Group::Tools, b"UART")).kind,
                Kind::Action(Action::Serial),
            ));
        }
    }
    assert!(RADIO.len()
        == (if cfg!(feature = "fam") { 10 } else { 9 })
            + (if cfg!(feature = "fsk") { 1 } else { 0 })
            + (if cfg!(feature = "cw") { 1 } else { 0 })
            + (if cfg!(feature = "ptt-id") { 3 } else { 0 }));

    #[cfg(feature = "ptt-id")]
    {
        assert!(Setting::MyId.count() == 65536);
        assert!(Setting::PttId.count() == 3);
        assert!(Setting::IdReceive.count() == 2);

        let mut id = Menu::new();
        id.group = Some(Group::Radio);
        id.cursors[Group::Radio.index()] =
            find_label(Group::Radio, b"PTT ID");

        assert!(id.key(press(Key::Menu), values).is_none());
        assert!(id.editor.is_none());
        assert!(id.note.is_some());

        id.cursors[Group::Radio.index()] =
            find_label(Group::Radio, b"My ID");

        assert!(id.key(press(Key::Menu), values).is_none());

        let digits = [
            Key::Six, Key::Five, Key::Five, Key::Three, Key::Five,
        ];

        let mut index = 0;
        while index < digits.len() {
            assert!(id.key(press(digits[index]), values).is_none());
            index += 1;
        }

        assert!(matches!(id.editor, Some(editor) if editor.value == 65535));

        assert!(id.key(press(Key::Nine), values).is_none());
        assert!(id.note.is_some());
        assert!(id.key(press(Key::Menu), values).is_none());

        assert!(id.key(press(Key::F), values).is_none());
        assert!(id.key(press(Key::Four), values).is_none());

        assert!(matches!(
            id.key(press(Key::Menu), values),
            Some(Effect::Set(Setting::MyId, 65534)),
        ));

        let mut assigned = values;
        assigned.identification.set_number(1234);

        id.cursors[Group::Radio.index()] =
            find_label(Group::Radio, b"PTT ID");

        assert!(id.key(press(Key::Menu), assigned).is_none());
        assert!(id.key(press(Key::Up), assigned).is_none());
        assert!(id.key(press(Key::Up), assigned).is_none());

        assert!(matches!(
            id.key(press(Key::Menu), assigned),
            Some(Effect::Set(Setting::PttId, 2)),
        ));

        assert!(assigned.identification.transmit == 0);
    }
    assert!(VFO.len() == 9 && CHANNELS.len() == 7);


    let mut nested = Menu::new();
    nested.group = Some(Group::Radio);
    nested.cursors[Group::Radio.index()] = find_label(Group::Radio, b"VFO settings");
    assert!(nested.key(press(Key::Menu), channel).is_none());
    assert!(matches!(nested.group, Some(Group::Radio)));
    assert!(nested.note.is_some());
    assert!(nested.key(press(Key::Menu), values).is_none());
    assert!(matches!(nested.group, Some(Group::Vfo)));
    assert!(nested.key(press(Key::Exit), values).is_none());
    assert!(matches!(nested.group, Some(Group::Radio)));

    nested.group = Some(Group::Vfo);
    nested.cursors[Group::Vfo.index()] = find_label(Group::Vfo, b"TX signal");
    assert!(nested.key(press(Key::Menu), channel).is_none());
    assert!(nested.note.is_some());
    assert!(matches!(
        nested.key(press(Key::Menu), values),
        Some(Effect::Action(Action::TxSignal)),
    ));

    nested.cursors[Group::Vfo.index()] = find_label(Group::Vfo, b"RX signal");
    assert!(nested.key(press(Key::Menu), channel).is_none());
    assert!(nested.note.is_some());
    assert!(matches!(
        nested.key(press(Key::Menu), values),
        Some(Effect::Action(Action::RxSignal)),
    ));
    assert!(Setting::Power.count() == 14);
    assert!(Setting::DualWatch.count() == 2);
    assert!(values.editable(Setting::DualWatch));
    assert!(!channel.editable(Setting::DualWatch));

    let mut dual_menu = Menu::new();
    dual_menu.group = Some(Group::Radio);
    dual_menu.cursors[Group::Radio.index()] = find_label(Group::Radio, b"Dual Watch");
    assert!(dual_menu.key(press(Key::Menu), values).is_none());
    assert!(dual_menu.key(press(Key::Up), values).is_none());
    assert!(matches!(
        dual_menu.key(press(Key::Menu), values),
        Some(Effect::Set(Setting::DualWatch, 1)),
    ));
    assert!(Setting::Tot.count() == 6);
    assert!(Setting::Permit.count() == 19);
    assert!(Setting::Roger.count() == 21);

    // Additional labels fit both the eight-cell value column and the large detached editor without clipping the final character.
    let mut sound_index = 14;
    while sound_index < Setting::Permit.count() {
        let label = Setting::Permit.text(sound_index);
        assert!(!label.is_empty());
        assert!(90 + label.len() * 4 <= 122);
        assert!(12 + label.len() * 12 <= 128);
        sound_index += 1;
    }

    sound_index = 15;
    while sound_index < Setting::Roger.count() {
        let label = Setting::Roger.text(sound_index);
        assert!(!label.is_empty());
        assert!(90 + label.len() * 4 <= 122);
        assert!(12 + label.len() * 12 <= 128);
        sound_index += 1;
    }
    assert!(SCAN.len() == if cfg!(feature = "spectrum") { 12 } else { 7 });

    let mut scope_entries = 0;
    let mut scan_index = 0;
    while scan_index < SCAN.len() {
        if matches!(
            SCAN[scan_index].kind,
            Kind::Action(Action::Spectrum)
                | Kind::Setting(
                    Setting::SpectrumEnabled | Setting::SpectrumStep
                        | Setting::SpectrumRssi | Setting::SpectrumNoise
                )
        ) {
            scope_entries += 1;
        }
        scan_index += 1;
    }
    assert!(scope_entries == if cfg!(feature = "spectrum") { 5 } else { 0 });

    assert!(matches!(
        ordered_item(Group::Scan, find_label(Group::Scan, b"Range")).kind,
        Kind::Action(Action::ScanRange),
    ));
    assert!(matches!(
        ordered_item(Group::Scan, find_label(Group::Scan, b"Start / stop")).kind,
        Kind::Action(Action::Scan),
    ));
    assert!(Setting::SpectrumRssi.count() == 33);
    assert!(Setting::SpectrumNoise.count() == 9);
    assert!(STORAGE.len() == if cfg!(feature = "cw") && !cfg!(feature = "cw-debug") {
        5
    } else {
        6
    });

};
const _: () = {
    let mut entries = 0;
    let mut index = 0;
    while index < RADIO.len() {
        if matches!(RADIO[index].kind, Kind::Page(Group::Slope)) {
            entries += 1;
        }
        index += 1;
    }
    assert!(entries == if cfg!(feature = "fam") { 1 } else { 0 });
    assert!(Setting::SlopeDelta.count() == 500);
    assert!(Setting::SlopeWidth.count() == 2);
    assert!(SLOPE_ALL.len() == 4);
    assert!(SLOPE.len() == if cfg!(feature = "fam") { 4 } else { 0 });
};

