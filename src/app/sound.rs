//! Saved sound choices and bounded foreground note timelines.
//! The settings word stores Roger and permit selections in separate bytes. Its third byte stores boot-disable: zero means boot audio enabled. Bits 24..25 belong to voice-processing choices. Bits 26..30 contain cw_tail's checked local-audio word; bit 31 remains reserved. Decode validates both extensions but returns only sound selections. Panel combines the separate owners when serializing. Invalid selections and reserved values are rejected. A zero sound word enables only the local boot cue, with default microphone processing.
//! A note with frequency zero denotes silence. On a delayed foreground pass, the next note starts at observation time; missed notes are not compressed. Each hardware sound owner enforces an independent complete-sequence deadline and handles cancellation through its resource-owner cleanup.
//! Permit selections are local cues before ordinary voice PA admission. The catalog contains Tick, Rise, Pair, Moto Tri, Ready, Low Pair, Soft Ready, Pro Pair, Soft Tri, K5 Tick, Snap, Sonar, Fanfare, TRBO, TPT 910, Quindar In, Gate and Uplink.
//! Roger selections are transmitted after an eligible normal voice release. The catalog contains Single, Pair, Triple, MDC, Clean End, Code K, Short End, Low End, Double End, Chime End, K5 Pair, Zip, Orbit, Morse SK, Quindar Out, K5 Stock, Heavy End, Slide, Trill and Morse R. CW and packet ownership retain independent tail policies.
//! Quindar In and Out form a complementary frequency pair. Gate and Heavy End share a low-register interval in opposite directions. Uplink and Slide traverse the same six whole-tone intervals with independent note durations. Each selection remains an independent immutable timeline; choosing one never changes its counterpart.
//! Menu audition borrows the same immutable note sequences for local playback only. Off has no notes. MDC is a hardware-clocked modem sequence and has no synthetic local-audio substitute.
//! Startup plays a separated rising 554/740/1109 Hz triad outline. Sound frequencies are requested oscillator values, not measured pitch or loudness. Existing local and transmitted generator gain codes remain unchanged. No sample recording or additional audio buffer is used.
//! Every catalog timeline fits its owner's existing six-hundred-tick budget, including local preparation and shutdown allowances. Adding a selection neither extends the attempt TOT nor changes PA admission and cleanup.
//! Durations use observed SysTick increments. They are not measured audio time, and a Timeline alone cannot authorize local or transmitted playback.

use crate::app::time::reached;

pub(crate) const PERMIT_COUNT: u32 = 19;
pub(crate) const ROGER_COUNT: u32 = 21;

#[derive(Clone, Copy)]
pub(crate) struct Settings {
    pub(crate) roger: u8,
    pub(crate) permit: u8,
    pub(crate) boot: bool,
}

impl Settings {
    pub(crate) const fn new() -> Self {
        Self { roger: 0, permit: 0, boot: true }
    }

    pub(crate) const fn word(self) -> u32 {
        self.roger as u32
            | ((self.permit as u32) << 8)
            | ((!self.boot as u32) << 16)
    }

    pub(crate) const fn decode(word: u32) -> Option<Self> {
        let roger = word & 255;
        let permit = (word >> 8) & 255;
        let boot_disabled = (word >> 16) & 255;

        if crate::voice::Settings::decode((word >> 24) & 3).is_none()
            || crate::cw_tail::Settings::decode(word >> 26).is_none()
            || roger >= ROGER_COUNT || permit >= PERMIT_COUNT
            || boot_disabled > 1
        {
            None
        } else {
            Some(Self {
                roger: roger as u8,
                permit: permit as u8,
                boot: boot_disabled == 0,
            })
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Note {
    pub(crate) hz: u16,
    pub(crate) ticks: u16,
}

// A short rising major-triad outline with separated attacks. The local owner starts its timeline after DSP and speaker preparation, so these durations describe the notes rather than amplifier startup.
const BOOT: [Note; 5] = [
    Note { hz: 554, ticks: 35 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 740, ticks: 40 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1109, ticks: 65 },
];

const TICK: [Note; 1] = [
    Note { hz: 1200, ticks: 70 },
];

const RISE: [Note; 3] = [
    Note { hz: 900, ticks: 45 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1400, ticks: 70 },
];

const PAIR: [Note; 3] = [
    Note { hz: 1200, ticks: 45 },
    Note { hz: 0, ticks: 25 },
    Note { hz: 1200, ticks: 65 },
];

// Three equal short chirps inspired by conventional professional-radio talk-permit cues. This synthesized profile is not a recording or a verified reproduction of any Motorola model's factory waveform.
const MOTOR_TRI: [Note; 5] = [
    Note { hz: 1560, ticks: 30 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1560, ticks: 30 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1560, ticks: 30 },
];

// Compact rising cue with a slightly longer final note.
const READY: [Note; 5] = [
    Note { hz: 900, ticks: 25 },
    Note { hz: 0, ticks: 12 },
    Note { hz: 1300, ticks: 25 },
    Note { hz: 0, ticks: 12 },
    Note { hz: 1700, ticks: 40 },
];

const LOW_PAIR: [Note; 3] = [
    Note { hz: 740, ticks: 55 },
    Note { hz: 0, ticks: 12 },
    Note { hz: 1109, ticks: 55 },
];

const SOFT_READY: [Note; 5] = [
    Note { hz: 1200, ticks: 25 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1200, ticks: 25 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1600, ticks: 40 },
];

const SINGLE: [Note; 1] = [
    Note { hz: 1200, ticks: 110 },
];

const FALL: [Note; 3] = [
    Note { hz: 1500, ticks: 65 },
    Note { hz: 0, ticks: 20 },
    Note { hz: 1000, ticks: 80 },
];

const TRIPLE: [Note; 5] = [
    Note { hz: 1100, ticks: 40 },
    Note { hz: 0, ticks: 20 },
    Note { hz: 1400, ticks: 40 },
    Note { hz: 0, ticks: 20 },
    Note { hz: 1100, ticks: 80 },
];

// Short falling interval, distinct from the rising permit cues.
const CLEAN_END: [Note; 3] = [
    Note { hz: 880, ticks: 45 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 660, ticks: 60 },
];

// Synthetic Morse K: dash, dot, dash, with one twenty-tick unit. This is a generated Roger cue, not a station identifier or a keyer message. Its speed is independent of the saved CW operating speed.
const CODE_K: [Note; 5] = [
    Note { hz: 1100, ticks: 60 },
    Note { hz: 0, ticks: 20 },
    Note { hz: 1100, ticks: 20 },
    Note { hz: 0, ticks: 20 },
    Note { hz: 1100, ticks: 60 },
];

const SHORT_END: [Note; 3] = [
    Note { hz: 1300, ticks: 25 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 950, ticks: 45 },
];

const LOW_END: [Note; 5] = [
    Note { hz: 1400, ticks: 30 },
    Note { hz: 0, ticks: 12 },
    Note { hz: 1100, ticks: 30 },
    Note { hz: 0, ticks: 12 },
    Note { hz: 800, ticks: 50 },
];

// Two compact equal-pitch permission chirps with a longer confirmation. This is a synthesized professional-radio-style cue, not a factory recording.
const PRO_PAIR: [Note; 3] = [
    Note { hz: 1560, ticks: 22 },
    Note { hz: 0, ticks: 18 },
    Note { hz: 1560, ticks: 45 },
];

// Separated ascending fifths, lower-pitched than the other triple permits.
const SOFT_TRI: [Note; 5] = [
    Note { hz: 660, ticks: 30 },
    Note { hz: 0, ticks: 12 },
    Note { hz: 880, ticks: 30 },
    Note { hz: 0, ticks: 12 },
    Note { hz: 1320, ticks: 50 },
];

const DOUBLE_END: [Note; 3] = [
    Note { hz: 1000, ticks: 35 },
    Note { hz: 0, ticks: 20 },
    Note { hz: 1000, ticks: 55 },
];

// A descending octave outline with lengthening notes. The final low note distinguishes normal completion from the rising local permission cues.
const CHIME_END: [Note; 5] = [
    Note { hz: 1046, ticks: 50 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 784, ticks: 60 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 523, ticks: 70 },
];

// Frequencies and audible durations follow BK4819_PlayRogerNormal in the UV-K1 / UV-K5 V3 reference port. The existing Trakt tone generator retains ownership of its own gain and modulation configuration.
const K5_PAIR: [Note; 2] = [
    Note { hz: 1540, ticks: 80 },
    Note { hz: 1310, ticks: 80 },
];

// Three contiguous falling pitches produce a short stepped whistle. There is no additional silence between oscillator selections.
const ZIP: [Note; 3] = [
    Note { hz: 2100, ticks: 22 },
    Note { hz: 1580, ticks: 22 },
    Note { hz: 1050, ticks: 38 },
];

// Ascending minor arpeggio with a separated descending answer. The final pitch lasts longer than the preceding moving notes.
const ORBIT: [Note; 7] = [
    Note { hz: 784, ticks: 50 },
    Note { hz: 932, ticks: 50 },
    Note { hz: 1175, ticks: 70 },
    Note { hz: 0, ticks: 30 },
    Note { hz: 1568, ticks: 50 },
    Note { hz: 1175, ticks: 50 },
    Note { hz: 784, ticks: 120 },
];

// Joined Morse SK prosign: ...-.- Ten mark units and five intervening spaces at thirty ticks per unit. This voice tail has no connection to CW keyer speed or decoder state.
const MORSE_SK: [Note; 11] = [
    Note { hz: 1050, ticks: 30 },
    Note { hz: 0, ticks: 30 },
    Note { hz: 1050, ticks: 30 },
    Note { hz: 0, ticks: 30 },
    Note { hz: 1050, ticks: 30 },
    Note { hz: 0, ticks: 30 },
    Note { hz: 1050, ticks: 90 },
    Note { hz: 0, ticks: 30 },
    Note { hz: 1050, ticks: 30 },
    Note { hz: 0, ticks: 30 },
    Note { hz: 1050, ticks: 90 },
];

// Classic one-kilohertz local confirmation from the board reference audio catalog. Playback uses the existing local AF preparation path.
const K5_TICK: [Note; 1] = [
    Note { hz: 1000, ticks: 60 },
];

// A very short rising interval with a distinct second attack.
const SNAP: [Note; 3] = [
    Note { hz: 1250, ticks: 20 },
    Note { hz: 0, ticks: 8 },
    Note { hz: 1875, ticks: 30 },
];

// Two separated rising attacks followed by a sustained lower answer.
const SONAR: [Note; 5] = [
    Note { hz: 880, ticks: 70 },
    Note { hz: 0, ticks: 35 },
    Note { hz: 1760, ticks: 55 },
    Note { hz: 0, ticks: 55 },
    Note { hz: 1320, ticks: 115 },
];

// Five articulated notes. The final two attacks establish a higher register without extending the local audio owner's fixed deadline.
const FANFARE: [Note; 9] = [
    Note { hz: 784, ticks: 55 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 988, ticks: 55 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1175, ticks: 55 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1568, ticks: 75 },
    Note { hz: 0, ticks: 15 },
    Note { hz: 1976, ticks: 110 },
];

// Four contiguous pitch selections form the TRBO-style permit warble. The repeated high pitch separates the two lower notes without an inserted silent interval. All four positions have equal duration.
const TRBO: [Note; 4] = [
    Note { hz: 1569, ticks: 40 },
    Note { hz: 1046, ticks: 40 },
    Note { hz: 1569, ticks: 40 },
    Note { hz: 1317, ticks: 40 },
];

// Three equal-frequency permit attacks separated by twenty silent ticks. The final attack lasts fifty ticks, distinguishing the end of the cue without a change of oscillator frequency.
const TPT_910: [Note; 5] = [
    Note { hz: 910, ticks: 30 },
    Note { hz: 0, ticks: 20 },
    Note { hz: 910, ticks: 30 },
    Note { hz: 0, ticks: 20 },
    Note { hz: 910, ticks: 50 },
];

// The Quindar pair uses equal quarter-second nominal durations and frequencies separated by fifty hertz. The higher tone is available as a local permit. The lower tone is available as a voice tail. These selections provide audio only, without remote control decoding.
const QUINDAR_IN: [Note; 1] = [
    Note { hz: 2525, ticks: 250 },
];

const QUINDAR_OUT: [Note; 1] = [
    Note { hz: 2475, ticks: 250 },
];

// Low-register ascending two-tone Roger. Both pitches occupy eighty ticks and share one continuous timeline without an intervening rest.
const K5_STOCK: [Note; 2] = [
    Note { hz: 500, ticks: 80 },
    Note { hz: 700, ticks: 80 },
];

// A rising fourth from A4 to D5 with a short separation between attacks. The upper note occupies the longer part of the local permit interval.
const GATE: [Note; 3] = [
    Note { hz: 440, ticks: 90 },
    Note { hz: 0, ticks: 25 },
    Note { hz: 587, ticks: 135 },
];

// Falling counterpart to Gate. The lower note has a longer sustain than the opening pitch. The complete voice tail occupies 300 nominal ticks.
const HEAVY_END: [Note; 3] = [
    Note { hz: 587, ticks: 110 },
    Note { hz: 0, ticks: 25 },
    Note { hz: 440, ticks: 165 },
];

// Six ascending whole-tone intervals span one octave from 880 to 1760 Hz. The first six positions advance every twenty-five ticks. The final pitch is sustained for eighty ticks.
const UPLINK: [Note; 7] = [
    Note { hz: 880, ticks: 25 },
    Note { hz: 988, ticks: 25 },
    Note { hz: 1109, ticks: 25 },
    Note { hz: 1245, ticks: 25 },
    Note { hz: 1397, ticks: 25 },
    Note { hz: 1568, ticks: 25 },
    Note { hz: 1760, ticks: 80 },
];

// Descending whole-tone voice tail. Each moving pitch lasts thirty ticks, followed by a ninety-tick sustain at the lower octave boundary. No silent intervals interrupt the descending sequence.
const SLIDE: [Note; 7] = [
    Note { hz: 1760, ticks: 30 },
    Note { hz: 1568, ticks: 30 },
    Note { hz: 1397, ticks: 30 },
    Note { hz: 1245, ticks: 30 },
    Note { hz: 1109, ticks: 30 },
    Note { hz: 988, ticks: 30 },
    Note { hz: 880, ticks: 90 },
];

// Three alternating major-third pairs resolve approximately one octave below the upper pitch. Equal thirty-five-tick transitions establish the trill independently of the final eighty-tick sustain.
const TRILL_END: [Note; 7] = [
    Note { hz: 1480, ticks: 35 },
    Note { hz: 1865, ticks: 35 },
    Note { hz: 1480, ticks: 35 },
    Note { hz: 1865, ticks: 35 },
    Note { hz: 1480, ticks: 35 },
    Note { hz: 1865, ticks: 35 },
    Note { hz: 932, ticks: 80 },
];

// Morse R consists of dot, dash and dot with one-unit internal spaces. The fixed forty-tick unit produces seven units of total duration. The voice tone generator owns this sequence independently of the electronic keyer, selected CW speed and both decoder histories.
const MORSE_R: [Note; 5] = [
    Note { hz: 1000, ticks: 40 },
    Note { hz: 0, ticks: 40 },
    Note { hz: 1000, ticks: 120 },
    Note { hz: 0, ticks: 40 },
    Note { hz: 1000, ticks: 40 },
];

const TX_ERROR: [Note; 3] = [
    Note { hz: 400, ticks: 80 },
    Note { hz: 0, ticks: 35 },
    Note { hz: 400, ticks: 80 },
];

pub(crate) const fn tx_error() -> &'static [Note] {
    &TX_ERROR
}

pub(crate) const fn boot() -> &'static [Note] {
    &BOOT
}

pub(crate) const fn permit(selection: u8) -> &'static [Note] {
    match selection {
        1 => &TICK,
        2 => &RISE,
        3 => &PAIR,
        4 => &MOTOR_TRI,
        5 => &READY,
        6 => &LOW_PAIR,
        7 => &SOFT_READY,
        8 => &PRO_PAIR,
        9 => &SOFT_TRI,
        10 => &K5_TICK,
        11 => &SNAP,
        12 => &SONAR,
        13 => &FANFARE,
        14 => &TRBO,
        15 => &TPT_910,
        16 => &QUINDAR_IN,
        17 => &GATE,
        18 => &UPLINK,
        _ => &[],
    }
}

pub(crate) const fn roger(selection: u8) -> &'static [Note] {
    match selection {
        1 => &SINGLE,
        2 => &FALL,
        3 => &TRIPLE,
        // Selection four belongs to the hardware-clocked MDC tail owner.
        5 => &CLEAN_END,
        6 => &CODE_K,
        7 => &SHORT_END,
        8 => &LOW_END,
        9 => &DOUBLE_END,
        10 => &CHIME_END,
        11 => &K5_PAIR,
        12 => &ZIP,
        13 => &ORBIT,
        14 => &MORSE_SK,
        15 => &QUINDAR_OUT,
        16 => &K5_STOCK,
        17 => &HEAVY_END,
        18 => &SLIDE,
        19 => &TRILL_END,
        20 => &MORSE_R,
        _ => &[],
    }
}

// Compiler fixtures evaluate every catalog without allocating runtime validation state. A delayed foreground pass may still consume more elapsed time; the hardware owner retains its independent deadline.
const _: () = {
    let mut family = 0;
    while family < 4 {
        let count = if family == 0 {
            PERMIT_COUNT
        } else if family == 1 {
            ROGER_COUNT
        } else {
            1
        };

        let mut selection = 0;
        while selection < count {
            let notes = match family {
                0 => permit(selection as u8),
                1 => roger(selection as u8),
                2 => boot(),
                _ => tx_error(),
            };
            let exempt = selection == 0 && family < 2
                || family == 1 && selection == 4;
            assert!(notes.is_empty() == exempt);

            let mut total = 0u32;
            let mut index = 0;
            while index < notes.len() {
                assert!(notes[index].hz <= 3000);
                assert!(notes[index].ticks != 0);
                total += notes[index].ticks as u32;
                index += 1;
            }

            // Local preparation and ordinary completion reserve eighty ticks. Transmitted note tails use no longer allowance.
            assert!(total + 80 < 600);
            selection += 1;
        }
        family += 1;
    }

    assert!(permit(PERMIT_COUNT as u8).is_empty());
    assert!(roger(ROGER_COUNT as u8).is_empty());
};

/// Sum nominal audible and silent intervals without including the local amplifier preparation or transmitter shutdown sequences.
const fn duration(notes: &[Note]) -> u32 {
    let mut index = 0;
    let mut ticks = 0;

    while index < notes.len() {
        ticks += notes[index].ticks as u32;
        index += 1;
    }

    ticks
}

const _: () = {
    assert!(duration(roger(11)) == 160);
    assert!(duration(roger(12)) == 82);
    assert!(duration(roger(13)) == 420);
    assert!(duration(roger(14)) == 450);

    assert!(duration(permit(10)) == 60);
    assert!(duration(permit(11)) == 58);
    assert!(duration(permit(12)) == 330);
    assert!(duration(permit(13)) == 410);

    assert!(duration(permit(14)) == 160);
    assert!(duration(permit(15)) == 150);
    assert!(duration(permit(16)) == 250);
    assert!(duration(permit(17)) == 250);
    assert!(duration(permit(18)) == 230);

    assert!(duration(roger(15)) == 250);
    assert!(duration(roger(16)) == 160);
    assert!(duration(roger(17)) == 300);
    assert!(duration(roger(18)) == 270);
    assert!(duration(roger(19)) == 290);
    assert!(duration(roger(20)) == 280);

    assert!(permit(16)[0].hz == 2525);
    assert!(roger(15)[0].hz == 2475);
    assert!(permit(16)[0].hz - roger(15)[0].hz == 50);

    assert!(roger(16)[0].hz == 500);
    assert!(roger(16)[1].hz == 700);

    assert!(permit(17)[0].hz == roger(17)[2].hz);
    assert!(permit(17)[2].hz == roger(17)[0].hz);

    let rising = permit(18);
    let falling = roger(18);

    assert!(rising.len() == 7 && falling.len() == 7);

    let mut note = 0;
    while note < rising.len() {
        assert!(rising[note].hz == falling[6 - note].hz);

        if note != 0 {
            assert!(rising[note].hz > rising[note - 1].hz);
            assert!(falling[note].hz < falling[note - 1].hz);
        }

        note += 1;
    }

    let letter = roger(20);
    assert!(letter.len() == 5);
    assert!(letter[0].ticks == 40);
    assert!(letter[2].ticks == 120);
    assert!(letter[4].ticks == 40);
    assert!(letter[1].hz == 0 && letter[3].hz == 0);

    assert!(roger(11)[0].hz == 1540);
    assert!(roger(11)[1].hz == 1310);

    let sk = roger(14);
    assert!(sk.len() == 11);

    let mut index = 0;
    while index < sk.len() {
        if index & 1 == 0 {
            assert!(sk[index].hz == 1050);
        } else {
            assert!(sk[index].hz == 0);
        }

        assert!(sk[index].ticks == if index == 6 || index == 10 {
            90
        } else {
            30
        });

        index += 1;
    }
};

pub(crate) enum Update {
    Wait,
    Note(u16),
    Done,
}

pub(crate) struct Timeline {
    notes: &'static [Note],
    index: usize,
    deadline: u32,
}

impl Timeline {
    pub(crate) const fn new(notes: &'static [Note], now: u32) -> Self {
        assert!(!notes.is_empty());
        assert!(notes[0].ticks != 0);
        Self {
            notes,
            index: 0,
            deadline: now.wrapping_add(notes[0].ticks as u32),
        }
    }

    pub(crate) const fn first(&self) -> u16 {
        self.notes[0].hz
    }

    pub(crate) const fn poll(&mut self, now: u32) -> Update {
        if self.index == self.notes.len() {
            return Update::Done;
        }
        if !reached(now, self.deadline) {
            return Update::Wait;
        }

        self.index += 1;
        if self.index == self.notes.len() {
            Update::Done
        } else {
            let note = self.notes[self.index];
            assert!(note.ticks != 0);
            self.deadline = now.wrapping_add(note.ticks as u32);
            Update::Note(note.hz)
        }
    }
}

const _: () = {
    assert!(Settings::new().word() == 0);
    assert!(matches!(Settings::decode(0), Some(Settings {
        roger: 0, permit: 0, boot: true,
    })));
    assert!(matches!(Settings::decode(0x010304), Some(Settings {
        roger: 4, permit: 3, boot: false,
    })));
    assert!(Settings::decode(14).is_some());
    assert!(Settings::decode(15).is_some());
    assert!(Settings::decode(20).is_some());
    assert!(Settings::decode(21).is_none());
    assert!(Settings::decode(0x0D00).is_some());
    assert!(Settings::decode(0x0E00).is_some());
    assert!(Settings::decode(0x1200).is_some());
    assert!(Settings::decode(0x1300).is_none());
    assert!(Settings::decode(0x0D0E).is_some());
    assert!(Settings::decode(0x1214).is_some());
    assert!(Settings::decode(ROGER_COUNT).is_none());
    assert!(Settings::decode(PERMIT_COUNT << 8).is_none());
    assert!(Settings::decode(0x020000).is_none());
    assert!(Settings::decode(0x01000000).is_some());
    assert!(Settings::decode(0x04000000).is_some());
    assert!(Settings::decode(0x80000000).is_none());

    let mut selection = 0;
    while (selection as u32) < ROGER_COUNT {
        let mut permit_selection = 0;
        while (permit_selection as u32) < PERMIT_COUNT {
            let value = Settings {
                roger: selection,
                permit: permit_selection,
                boot: false,
            };
            let decoded = match Settings::decode(value.word()) {
                Some(decoded) => decoded,
                None => panic!("audio settings rejected"),
            };
            assert!(decoded.roger == selection);
            assert!(decoded.permit == permit_selection);
            assert!(!decoded.boot);
            permit_selection += 1;
        }
        selection += 1;
    }

    let mut timeline = Timeline::new(&FALL, 0);
    assert!(timeline.first() == 1500);
    assert!(matches!(timeline.poll(64), Update::Wait));
    assert!(matches!(timeline.poll(65), Update::Note(0)));
    assert!(matches!(timeline.poll(84), Update::Wait));
    assert!(matches!(timeline.poll(85), Update::Note(1000)));
    assert!(matches!(timeline.poll(164), Update::Wait));
    assert!(matches!(timeline.poll(165), Update::Done));
    assert!(matches!(timeline.poll(200), Update::Done));

    let mut wrapped = Timeline::new(&TICK, u32::MAX - 20);
    assert!(matches!(wrapped.poll(48), Update::Wait));
    assert!(matches!(wrapped.poll(49), Update::Done));

    let mut delayed = Timeline::new(&FALL, 0);
    assert!(matches!(delayed.poll(100), Update::Note(0)));
    assert!(matches!(delayed.poll(119), Update::Wait));
    assert!(matches!(delayed.poll(120), Update::Note(1000)));
    assert!(permit(0).is_empty());
    assert!(roger(0).is_empty());
    assert!(roger(4).is_empty());
};
