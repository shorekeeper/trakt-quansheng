//! Two-profile Home with selected TX and temporary RX identification.
//! The header distinguishes the selected transmit VFO from the current settled receiver. Each block retains its RX frequency and shows the effective TX destination, route mark, modulation, and RX signaling below. Carrier is independent of signaling-controlled speaker admission.
//! Panel supplies normalized requests for both destinations. These same requests are used by RF service and settling checks. An unselected CW destination retains its listen-only behavior and has no TX projection.
//! Block origins are 11 and 35, separated by 24 pixels. Each identity is a three-cell inverse badge with spaces around A or B. The marker below identifies the selected transmit VFO independently of current reception. Large frequencies start at column 18; the complete upper-range frequency and compact ten-hertz suffix fit before the right-hand meter column.
//! The ordinary five-bar indicator represents raw RSSI over 0..511. Selecting S-METER replaces it with the estimated five-cell S-unit indication. Only the listened-to VFO receives a meter observation: reception must be enabled, settled, error-free, and match its complete requested profile. An engaged transmitter excludes the observation. The other destination and unavailable reception show two dashes rather than a retained measurement or an implied zero signal. Identical profiles still display one receiver observation, not two simultaneous receivers.
//! Rendering reads cached operational data only. No sample history, peak tracker, framebuffer, or RF access is added. The warning footer starts at 58 and remains outside both profile blocks.

use super::{appearance::Settings as Appearance, dual::Watch, operation::Operation};
use crate::drivers::{
    adc::Reading,
    bk4829::{receive::{Phase, Request, View}, transmit::View as TxView},
};
use crate::storage::View as MemoryView;
use crate::ui::{font::Size, widgets, Frame};

/// Draw the one available receiver observation beside its profile. Empty bars retain a baseline pixel row. None denotes unavailable RX, not measured silence. Geometry remains inside the block's frequency row.
fn receive_meter(frame: &mut Frame, y: i16, rssi: Option<u32>) {
    let value = match rssi {
        Some(value) => value,
        None => {
            frame.text_size(114, y + 5, b"--", Size::Small);
            return;
        }
    };

    let filled = widgets::extent(value, 511, 5);
    for index in 0..5u32 {
        let height = if index < filled { 3 + index * 2 } else { 1 };
        frame.fill(
            112 + index as i16 * 3,
            y + 13 - height as i16,
            2,
            height as u16,
            true,
        );
    }
}

#[inline(never)]
pub(super) fn render(
    frame: &mut Frame,
    watch: &Watch,
    operation: &Operation,
    requests: [Request; 2],
    receiver: View,
    transmitter: TxView,
    battery: Reading,
    memory: MemoryView,
    appearance: Appearance,
    dirty: bool,
    slope: crate::slope::Settings,
    vox_enabled: bool,
    vox_status: &[u8],
) {
    frame.clear();
    frame.text_size(2, 1, b"DW", Size::Small);
    frame.text_size(
        18, 1, &[b'T', b'X', b':', b'A' + operation.active as u8], Size::Small,
    );

    let listening = watch.listening();
    let request = requests[listening];
    let settled = request.enabled
        && !transmitter.active
        && receiver.error == 0
        && receiver.sample_number != 0
        && matches!(receiver.phase, Phase::Receive)
        && receiver.frequency == request.frequency
        && receiver.narrow == request.narrow
        && receiver.am == request.am
        && receiver.rx_signal == request.rx_signal;

    frame.text_size(
        42, 1,
        &[b'R', b'X', b':', if settled { b'A' + listening as u8 } else { b'-' }],
        Size::Small,
    );
    if dirty {
        frame.text_size(60, 1, b"*", Size::Small);
    }
    if vox_enabled {
        frame.text_size(64, 1, b"VOX", Size::Small);
    }

    let voltage = super::power::millivolts(battery.average, memory.calibration);
    match appearance.battery {
        0 => widgets::battery(frame, voltage),
        1 => widgets::voltage(frame, 76, 1, voltage, Size::Small),
        _ => {}
    }
    widgets::badge(
        frame, 103, 0,
        if settled && receiver.signal { b"SIG" } else { b"DW" },
    );
    frame.fill(0, 8, 128, 1, true);

    for index in 0..2 {
        let profile = operation.vfo_profile(index);
        let request = requests[index];
        let cw = operation.vfo_cw(index);
        let y = 11 + index as i16 * 24;

        let identity = [b' ', b'A' + index as u8, b' '];
        widgets::badge(frame, 1, y, &identity);
        if index == operation.active {
            frame.text_size(6, y + 9, b">", Size::Small);
        }
        widgets::frequency(frame, 18, y, profile.tune.frequency, Size::Large);
        // Only the currently settled destination owns an observation. The compact field occupies x=106..125, after even the longest large frequency. A listening CW destination uses AUTO gain.
        let observation = if settled && index == listening {
            Some(receiver.rssi)
        } else {
            None
        };

        if appearance.meter == 3 {
            super::s_meter::compact(
                frame, 106, y + 5, profile.tune.frequency, observation,
            );
        } else {
            receive_meter(frame, y, observation);
        }

        // Grid identity follows the nominal VFO position, not the current physical receiver destination. Both labels remain available while the single receiver alternates between the two requested profiles.
        if let Some(label) = super::grid::label(profile.tune.frequency) {
            frame.text_size(108, y + 17, &label, Size::Small);
        }

        if cw {
            frame.text_size(2, y + 17, b"CW LISTEN ONLY", Size::Small);
            continue;
        }

        frame.text_size(2, y + 17, b"TX", Size::Small);
        match crate::slope::resolve(profile, slope) {
            Ok(frequency) => widgets::frequency(
                frame, 14, y + 17,
                if profile.tune.am { profile.tune.frequency } else { frequency },
                Size::Small,
            ),
            Err(0x700C | 0x700F) => frame.text_size(14, y + 17, b"OFF", Size::Small),
            Err(_) => frame.text_size(14, y + 17, b"OUT OF BAND", Size::Small),
        }

        let route: &[u8] = match profile.transmit {
            crate::profile::Tx::Simplex => b"=",
            crate::profile::Tx::Plus(_) => b"+",
            crate::profile::Tx::Minus(_) => b"-",
            crate::profile::Tx::Split(_) => b"SPL",
            crate::profile::Tx::ReceiveOnly => b"OFF",
        };
        frame.text_size(60, y + 17, &route[..1], Size::Small);
        frame.text_size(66, y + 17, if cfg!(feature = "fam")
            && profile.tune.am && slope.enabled
        {
            b"SC"
        } else {
            profile.tune.name()
        }, Size::Small);

        if request.rx_signal != 0 {
            frame.text_size(82, y + 17, b"R", Size::Small);
            frame.text_size(
                86, y + 17, &crate::tx_signal::text(request.rx_signal), Size::Small,
            );
        }
    }

    let status: &[u8] = if transmitter.error != 0 {
        super::tx_policy::reason(transmitter.error)
    } else if !transmitter.ham {
        b"HAM OFF / CHECK AUTHORIZATION"
    } else if transmitter.blocked {
        b"RELEASE PTT"
    } else if vox_enabled {
        vox_status
    } else {
        watch.status()
    };
    frame.text_size(2, 58, status, Size::Small);
}