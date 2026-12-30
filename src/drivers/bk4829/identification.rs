//! BK4829 identification modem for manual FM voice operation.
//! TX and RX have separate state objects but share one physical FIFO. Receiver releases its modem before parking, retuning, local audio or transmitter acquisition. Transmitter starts its modem only after the ordinary voice tail transition has excluded microphone ADC input.
//! The MDC1200 profile uses the established 1200/1800 Hz FFSK selection. Its eleven FIFO words include the software synchronization and ANI codeword produced by ptt_id. The hardware inserts its own leader.
//! TID16 uses the board reference direct 1200-bit/s FSK profile, a four-byte synchronization marker, scrambling and two payload words. REG_5D stores the byte count minus one in its high byte. The software checksum covers the complete identifier and implicit discriminator.
//! REG_02 bit 15 reports local transmission completion. Bit 13 reports receive completion. The common event indication in REG_0C is not by itself evidence of either outcome. An event set is acknowledged once.
//! Both directions capture passive configuration before programming the modem. Cleanup disables both FIFO directions, generator and event mask before restoring passive words. It never restores an active command.
//! This owner does not write frequency, RF links, PA control, amplifier state, carrier thresholds or timeout registers. The enclosing RF owner retains its complete attempt deadline and verified shutdown sequence.
//! A received number is an unauthenticated observation. No received packet can initiate transmission or change a persistent setting.

use super::{read, write};
use crate::app::time::reached;
use crate::ptt_id::{self, Settings};

const PASSIVE: [u8; 5] = [0x5A, 0x5B, 0x5C, 0x5D, 0x72];

const TX_DONE: u16 = 0x8000;
const RX_DONE: u16 = 0x2000;

const TID_MODE: u16 = 0x00C1;
const MDC_MODE: u16 = 0x37C3;
const TID_LENGTH: u16 = 0x0300;
const MDC_LENGTH: u16 = 0x1500;
const BAUD: u16 = 0x3065;
const GENERATOR: u16 = 0x00C3;

// The software CRC occupies the second TID16 word. The hardware CRC option is disabled independently of the selected synchronization marker.
const TID_CRC: u16 = 0x5625;
const MDC_CRC: u16 = 0xAA30;

#[derive(Clone, Copy)]
enum Phase {
    Idle,
    Receive,
    Load,
    Wait,
    Transmit,
}

pub(super) struct Modem {
    phase: Phase,
    saved: [u16; 5],
    words: [u16; ptt_id::MDC_WORDS],
    count: u8,
    index: u8,
    mdc: bool,
    deadline: u32,
    wake_at: u32,
    last_id: u16,
    expires: u32,
}

fn acknowledge() -> u16 {
    write(0x02, 0);
    read(0x02)
}

fn events() -> u16 {
    if read(0x0C) & 1 == 0 {
        0
    } else {
        acknowledge()
    }
}

impl Modem {
    pub(super) const fn new() -> Self {
        Self {
            phase: Phase::Idle,
            saved: [0; 5],
            words: [0; ptt_id::MDC_WORDS],
            count: 0,
            index: 0,
            mdc: false,
            deadline: 0,
            wake_at: 0,
            last_id: 0,
            expires: 0,
        }
    }

    pub(super) const fn active(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
    }

    pub(super) const fn last_id(&self) -> u16 {
        self.last_id
    }

    /// Passive register ownership begins only with both modem directions, generator, subaudio and event consumers disabled. A conflicting hardware configuration is rejected without corrective writes.
    #[inline(never)]
    fn configure(&mut self, mdc: bool, receive: bool) -> Result<(), u32> {
        if self.active() || read(0x70) != 0
            || read(0x58) & 1 != 0
            || read(0x59) & 0x1800 != 0
            || read(0x51) != 0 || read(0x3F) != 0
        {
            return Err(0x7810);
        }

        for (index, register) in PASSIVE.iter().enumerate() {
            self.saved[index] = read(*register);
        }

        self.mdc = mdc;
        self.phase = if receive { Phase::Receive } else { Phase::Load };

        write(0x3F, 0);
        write(0x59, 0);

        write(0x72, BAUD);
        write(0x70, GENERATOR);
        write(0x58, if mdc { MDC_MODE } else { TID_MODE });

        let sync = if mdc {
            [0x5555, 0x5555]
        } else {
            ptt_id::TID_SYNC
        };

        write(0x5A, sync[0]);
        write(0x5B, sync[1]);
        write(0x5C, if mdc { MDC_CRC } else { TID_CRC });
        write(0x5D, if mdc { MDC_LENGTH } else { TID_LENGTH });

        let _ = acknowledge();

        if receive {
            write(0x3F, RX_DONE);
            self.restart_rx();
        } else {
            write(0x59, 0x8068);
            write(0x59, 0x0068);
        }

        Ok(())
    }

    fn restart_rx(&mut self) {
        write(0x59, 0x4068);
        write(0x59, 0x3068);
    }

    /// The receiver invokes this checkpoint instead of its ordinary zero-mask signaling check while the identification FIFO owns 3F. The subaudio decoder remains disabled throughout that ownership.
    pub(super) fn check_rx(&self) -> Result<(), u32> {
        if !matches!(self.phase, Phase::Receive)
            || read(0x51) != 0
            || read(0x3F) != RX_DONE
            || read(0x58) != TID_MODE
            || read(0x70) != GENERATOR
            || read(0x72) != BAUD
            || read(0x5A) != ptt_id::TID_SYNC[0]
            || read(0x5B) != ptt_id::TID_SYNC[1]
            || read(0x5C) != TID_CRC
            || read(0x5D) != TID_LENGTH
        {
            Err(0x7811)
        } else {
            Ok(())
        }
    }

    /// Cleanup is idempotent. Receiver calls it before handing the RF transport to another owner. Transmitter calls it after PA removal. No partially captured identifier survives an ownership transition.
    #[inline(never)]
    pub(super) fn stop(&mut self) {
        if self.active() {
            write(0x3F, 0);
            write(0x59, 0);
            write(0x70, 0);
            write(0x58, 0);

            for (index, register) in PASSIVE.iter().enumerate() {
                write(*register, self.saved[index]);
            }

            let _ = acknowledge();
            self.phase = Phase::Idle;
        }

        self.last_id = 0;
    }

    /// Poll at most one completed two-word frame per service interval. Completion precedes FIFO reads. An invalid checksum cannot replace the previous valid number or renew its four-second display lifetime.
    #[inline(never)]
    pub(super) fn receive(&mut self, now: u32, enabled: bool) -> Result<(), u32> {
        if !enabled {
            self.stop();
            return Ok(());
        }

        if !self.active() {
            self.configure(false, true)?;
            self.wake_at = now;
            self.check_rx()?;
        }

        if self.last_id != 0 && reached(now, self.expires) {
            self.last_id = 0;
        }

        if !reached(now, self.wake_at) {
            return Ok(());
        }

        self.wake_at = now.wrapping_add(5);

        if events() & RX_DONE != 0 {
            let words = [read(0x5F), read(0x5F)];

            self.restart_rx();

            if let Some(number) = ptt_id::tid_decode(words) {
                self.last_id = number;
                self.expires = now.wrapping_add(4_000);
            }
        }

        Ok(())
    }

    /// Construct exactly one immutable tail following normal manual voice release. The enclosing transmitter has already disabled microphone ADC input and established its remaining TOT allowance.
    /// Setup does not enable FIFO transmission. Each subsequent service pass writes at most one FIFO word before the settling interval.
    #[inline(never)]
    pub(super) fn start(
        &mut self, now: u32, settings: Settings,
    ) -> Result<(), u32> {
        if self.active() || !settings.valid() {
            return Err(0x7810);
        }

        match settings.transmit {
            ptt_id::MDC => {
                self.words = ptt_id::mdc_encode(settings.number)
                    .ok_or(0x7812u32)?;
                self.count = ptt_id::MDC_WORDS as u8;
            }
            ptt_id::TID => {
                let words = ptt_id::tid_encode(settings.number)
                    .ok_or(0x7812u32)?;

                self.words[0] = words[0];
                self.words[1] = words[1];
                self.count = 2;
            }
            _ => return Err(0x7812),
        }

        self.index = 0;
        self.deadline = now.wrapping_add(600);

        write(0x50, 0xBB18);
        self.configure(settings.transmit == ptt_id::MDC, false)
    }

    /// Completion is the actual TX-finished event, never the common interrupt-pending indication. The absolute timeout cannot be extended by setup, repeated polls or unrelated modem events.
    #[inline(never)]
    pub(super) fn transmit(&mut self, now: u32) -> Result<bool, u32> {
        if reached(now, self.deadline) {
            return Err(0x7813);
        }

        match self.phase {
            Phase::Load => {
                write(0x5F, self.words[self.index as usize]);
                self.index += 1;

                if self.index == self.count {
                    self.phase = Phase::Wait;
                    self.wake_at = now.wrapping_add(20);
                }
            }
            Phase::Wait => {
                if reached(now, self.wake_at) {
                    let mode = if self.mdc { MDC_MODE } else { TID_MODE };
                    let length = if self.mdc { MDC_LENGTH } else { TID_LENGTH };

                    if read(0x58) != mode || read(0x5D) != length
                        || read(0x70) != GENERATOR || read(0x72) != BAUD
                        || read(0x51) != 0
                    {
                        return Err(0x7814);
                    }

                    let _ = acknowledge();
                    write(0x3F, TX_DONE);
                    write(0x50, 0x3B18);
                    write(0x59, if self.mdc { 0x0868 } else { 0x2868 });

                    self.phase = Phase::Transmit;
                }
            }
            Phase::Transmit => {
                return Ok(events() & TX_DONE != 0);
            }
            Phase::Idle | Phase::Receive => return Err(0x7810),
        }

        Ok(false)
    }
}

const _: () = {
    assert!(ptt_id::MDC_WORDS == 11);
    assert!(MDC_LENGTH >> 8 == 21);
    assert!(TID_LENGTH >> 8 == 3);
    assert!(MDC_CRC & 0x40 == 0);
    assert!(TID_CRC & 0x40 == 0);
    assert!(core::mem::size_of::<Modem>() <= 56);

    let modem = Modem::new();
    assert!(!modem.active());
    assert!(modem.last_id() == 0);
};