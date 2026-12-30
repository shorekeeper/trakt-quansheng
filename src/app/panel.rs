//! Foreground navigation, settings application, and dirty-state ownership.
//! Home requests reception after boot acquisition. Saved HAM and Dual Watch selections are restored by Load. Defaults and Reset RAM select HAM On and DW Off. Runtime monitor, scan progress, and temporary DW receive position are not saved. Channel import preserves independent global settings.
//! Menu navigation does not retune until an accepted action changes a profile. VFO route and signal editors hold detached candidates and mask reception while open. Channel editing and bank mutation disable the operation's requested RX state; cancelling a channel draft does not re-enable it.
//! The baseline contains the entire logical settings snapshot. Input changes reconcile it after dispatch. Scan tuning reconciles only when frequency or slot changes; temporary DW hops never affect it. Successful committed Save and validated Load accept a baseline. Reset RAM and TestTorn do not.
//! No Auto requires explicit saving. Warn offers a Save when leaving changed settings. Auto schedules the ordinary journal operation only when admission permits it. The dirty marker is a comparison result, not storage ownership.
//! F release selects A/B unless Hold toggled monitor. Numeric Down starts frequency input. Detached editors consume their own keys. TX admission requires the Home radio scope and cannot be obtained through a draft, navigation event, import acknowledgement, or a retained live deadline.

use crate::drivers::{
    adc::Reading,
    bk4829::{
        receive::{Request, View},
        transmit::View as TxView,
    },
    keyboard::{Edge, Event, Input, Key},
};
use crate::storage::{
    journal::{Action as FileAction, View as JournalView},
    record::Snapshot as SavedState,
};
use crate::ui::{self, Frame, Snapshot};

use super::{
    changes::Changes,
    channels::{Browser, Effect as ChannelEffect},
    menu::{Action, Effect, Menu, Setting, Values},
    operation::{self, Bank, Mode, Operation},
    screens,
};

#[derive(Clone, Copy)]
enum Screen {
    Home,
    #[cfg(feature = "fsk")]
    Fsk,
    #[cfg(feature = "cw-debug")]
    Cw,
    #[cfg(feature = "cw")]
    CwScope,
    TxRoute,
    TxSignal,
    RxSignal,
    VoxGraph,
    ScanRange,
    #[cfg(feature = "spectrum")]
    Spectrum,
    Import,
    HamWarning,
    Channels,
    Channel,
    Menu,
    Input,
    System,
    Memory,
    Files,
    Help,
    Stacks,
    LastFault,
    Power,
    Radio,
    Runtime,
    Layout,
    About,
    Serial,
}

pub(super) struct Panel {
    screen: Screen,
    #[cfg(feature = "fsk")]
    fsk: super::fsk::Lab,
    #[cfg(feature = "cw")]
    cw: super::cw::Lab,
    last: Option<Event>,
    pub(super) light: bool,
    pub(super) period: u32,
    sounds: super::sound::Settings,
    identification: crate::ptt_id::Settings,
    voice: crate::voice::Settings,
    vox: crate::vox::Settings,
    vox_gate: crate::vox::EventGate,
    vox_sample: Option<crate::vox::Sample>,
    vox_editor: Option<super::vox_editor::Editor>,
    slope: crate::slope::Settings,
    cw_word: u32,
    cw_controls: crate::cw_controls::Controls,
    cw_tail: crate::cw_tail::Settings,
    // Volatile diagnostic/startup choices, deliberately outside Snapshot.
    cw_startup: u8,
    cw_setup_wait: u8,
    #[cfg(feature = "cw")]
    cw_scope: super::cw_scope::Scope,
    #[cfg(feature = "cw")]
    seven: u8,
    operation: Operation,
    dual: super::dual::Watch,
    bank: &'static mut Bank,
    appearance: super::appearance::Settings,
    cue: Option<super::feedback::Cue>,
    menu: Menu,
    browser: Browser,
    range_editor: Option<super::scan_range::Editor>,
    route_editor: Option<super::tx_route::Editor>,
    signal_editor: Option<super::tx_signal::Editor>,
    #[cfg(feature = "spectrum")]
    scope: super::spectrum::Scope,
    import_count: u32,
    import_decision: Option<bool>,
    import_ready_at: u32,
    channel_editor: Option<super::channel::Editor>,
    #[cfg(feature = "editor-overlay")]
    editor_window: super::overlay::Window,
    changes: Changes,
    preferences: super::preferences::Preferences,
    autosave: super::preferences::Autosave,
    automatic_save: bool,
    unsaved_warning: bool,
    file_action: Option<FileAction>,
    ram_reset: bool,
    f_held: bool,
    ham: bool,
    power: u8,
    tot: u8,
    warning_stage: u8,
    test_action: Option<crate::debug::Test>,
    test_refused: bool,
}

fn press(key: Key) -> Event {
    Event { key, edge: Edge::Down }
}

fn digit(key: Key) -> bool {
    matches!(
        key,
        Key::Zero | Key::One | Key::Two | Key::Three | Key::Four
            | Key::Five | Key::Six | Key::Seven | Key::Eight | Key::Nine
    )
}

impl Panel {
    /// Construct once after BSS initialization with exclusive ownership of the channel bank and settings baseline. The caller must invoke accept_baseline after construction returns and before input dispatch. Baseline serialization must not nest under the constructor's local Panel allocation.
    #[inline(never)]
    pub(super) unsafe fn new() -> Self {
        let mut operation = Operation::new();
        let _ = operation.configure(Setting::Rx, 1);

        let panel = Self {
            screen: Screen::Home,
            #[cfg(feature = "fsk")]
            fsk: super::fsk::Lab::new(),
            #[cfg(feature = "cw")]
            cw: super::cw::Lab::new(),
            last: None,
            light: true,
            period: 250,
            sounds: super::sound::Settings::new(),
            identification: crate::ptt_id::Settings::new(),
            voice: crate::voice::Settings::new(),
            vox: crate::vox::Settings::new(),
            vox_gate: crate::vox::EventGate::new(),
            vox_sample: None,
            vox_editor: None,
            slope: crate::slope::Settings::new(),
            cw_word: 0,
            cw_controls: crate::cw_controls::Controls::new(),
            cw_tail: crate::cw_tail::Settings::new(),
            cw_startup: 0,
            cw_setup_wait: 0,
            #[cfg(feature = "cw")]
            cw_scope: super::cw_scope::Scope::new(),
            #[cfg(feature = "cw")]
            seven: 0,
            operation,
            dual: super::dual::Watch::new(),
            bank: unsafe { operation::channel_bank() },
            menu: Menu::new(),
            browser: Browser::new(),
            range_editor: None,
            route_editor: None,
            signal_editor: None,
            #[cfg(feature = "spectrum")]
            scope: unsafe { super::spectrum::Scope::new() },
            import_count: 0,
            import_decision: None,
            import_ready_at: 0,
            channel_editor: None,
            #[cfg(feature = "editor-overlay")]
            editor_window: super::overlay::Window::new(),
            changes: unsafe { Changes::new() },
            preferences: super::preferences::Preferences::new(),
            appearance: super::appearance::Settings::new(),
            cue: None,
            autosave: super::preferences::Autosave::new(),
            automatic_save: false,
            unsaved_warning: false,
            file_action: None,
            ram_reset: false,
            f_held: false,
            ham: true,
            power: 0,
            tot: crate::app::tx_options::DEFAULT_TOT,
            warning_stage: 0,
            test_action: None,
            test_refused: false,
        };

        panel
    }

    // Menu projections share one checked settings conversion.
    #[inline(never)]
    fn values(&self) -> Values {
        let tune = self.operation.tune(self.bank);
        let request = self.operation.request(self.bank);

        Values {
            rx: request.enabled,
            dual_watch: self.dual.enabled(),
            vfo: self.operation.active,
            channel: matches!(self.operation.mode, Mode::Channel),
            populated: tune.is_some(),
            slot_populated: self.bank.channel(self.operation.slot).is_some(),
            uhf: request.frequency >= 280_000_000,
            narrow: request.narrow,
            am: request.am,
            cw: self.operation.cw_selected(),
            cw_controls: self.cw_controls,
            cw_tail: self.cw_tail,
            cw_startup: self.cw_startup,
            cw_setup_wait: self.cw_setup_wait,
            // The saved CW word remains opaque to non-CW navigation. Record admission and restoration independently validate it. Only a runtime CW editor needs its expanded representation.
            cw_settings: if cfg!(feature = "cw") {
                match crate::cw::Settings::decode(self.cw_word) {
                    Some(value) => value,
                    None => panic!("owned CW settings rejected"),
                }
            } else {
                crate::cw::Settings::new()
            },
            step: if self.operation.cw_selected() {
                self.operation.cw_step()
            } else {
                tune.map_or(12_500, |tune| tune.step)
            },
            sql: self.operation.squelch,
            monitor: request.monitor,
            light: self.light,
            period: self.period,
            slot: self.operation.slot,
            sounds: self.sounds,
            voice: self.voice,
            vox: self.vox,
            slope: self.slope,
            #[cfg(feature = "ptt-id")]
            identification: self.identification,
            slope_frequency: self.operation.transmit_with(self.bank, self.slope),
            ham: self.ham,
            power: self.power,
            tot: self.tot,
            tx_signal: self.operation.vfo_signal(),
            rx_signal: self.operation.vfo_rx_signal(),
            dirty: self.changes.dirty(),
            preferences: self.preferences,
            appearance: self.appearance,
        }
    }

    #[inline(never)]
    fn reconcile_settings(&mut self) {
        let current = self.saved_state();
        self.changes.compare(&current);
        self.autosave.changed(crate::mcu::tick::snapshot());
    }

    /// Accept the current settings as the clean baseline. Boot calls this after the constructor returns, before interrupts and input dispatch. Snapshot serialization then does not share the constructor's stack lifetime. Validated Load and committed Save use the same acceptance.
    #[inline(never)]
    pub(super) fn accept_baseline(&mut self) {
        let current = self.saved_state();
        self.changes.accept(&current);
        self.autosave.checked(crate::mcu::tick::snapshot());
        self.automatic_save = false;
    }

    /// Call only after the journal publishes successful committed completion.
    pub(super) fn saved(&mut self) {
        self.accept_baseline();
        self.ram_reset = false;
        self.cue = Some(super::feedback::Cue::Saved);
    }

    /// CW Home enters its native settings page directly. All other screens retain the root menu. Candidates and confirmation use the same menu owner; opening the page applies no setting or transmission request.
    fn open_menu(&mut self) {
        self.operation.stop_scan();
        self.f_held = false;

        #[cfg(feature = "cw")]
        if matches!(self.screen, Screen::Home)
            && self.operation.cw_selected()
            && !self.operation.editing()
        {
            let values = self.values();
            self.menu.open_cw(None, values);
            self.screen = Screen::Menu;
            return;
        }

        self.menu.open();
        self.screen = Screen::Menu;
    }

    /// Determine the exact code body required by this screen. The channel editor can contain a nested route or signal draft. Its resident dispatcher uses the same precedence as this projection.
    #[cfg(feature = "editor-overlay")]
    #[inline(never)]
    fn editor_image(&self) -> u8 {
        use super::overlay;

        match self.screen {
            Screen::Channels => overlay::BROWSER,
            Screen::Channel => match self.channel_editor.as_ref() {
                Some(editor) => editor.image(),
                None => overlay::CHANNEL,
            },
            Screen::TxRoute => overlay::ROUTE,
            Screen::TxSignal | Screen::RxSignal => overlay::SIGNAL,
            Screen::ScanRange => overlay::RANGE,
            _ => 0,
        }
    }

    /// Editor screens exclude channel import and journal scheduling while their shared execution window is selected. The window can be reused without a transfer when the current body already matches.
    #[cfg(feature = "editor-overlay")]
    pub(super) fn editor_owned(&self) -> bool {
        self.editor_image() != 0 || self.editor_window.busy()
    }

    /// Run only after the journal and transmitter release their resources. A completed transfer or terminal error requests a fresh LCD frame.
    #[cfg(feature = "editor-overlay")]
    pub(super) fn editor_pump(
        &mut self, now: u32, memory: &mut crate::storage::Memory,
    ) -> bool {
        let id = self.editor_image();
        self.editor_window.pump(id, now, memory)
    }

    /// An incomplete or rejected body cannot consume editor input. Returning from a failed editor discards detached drafts without modifying a channel, applying a route, or accepting a baseline.
    #[cfg(feature = "editor-overlay")]
    fn editor_blocked(&mut self, event: Event) -> bool {
        let id = self.editor_image();

        if self.editor_window.available(id) {
            return false;
        }

        if self.editor_window.error() != 0
            && matches!(event.key, Key::Exit)
            && matches!(event.edge, Edge::Down)
        {
            self.channel_editor = None;
            self.route_editor = None;
            self.signal_editor = None;
            self.range_editor = None;
            self.editor_window.dismiss();
            self.menu.open();
            self.screen = Screen::Menu;
        }

        true
    }

    fn open_channel_editor(&mut self, slot: usize) {
        if let Some(channel) = self.bank.channel(slot) {
            self.operation.disable();
            self.channel_editor = Some(super::channel::Editor::new(slot, channel));
            self.screen = Screen::Channel;
        }
    }

    // Browser effects share the same checked RAM mutation path.
    #[inline(never)]
    fn apply_channel(&mut self, effect: ChannelEffect) {
        self.cue = Some(match effect {
            ChannelEffect::Home => super::feedback::Cue::Back,
            ChannelEffect::Delete(_) => super::feedback::Cue::Delete,
            _ => super::feedback::Cue::Apply,
        });

        match effect {
            ChannelEffect::Home => {
                self.screen = Screen::Home;
            }
            ChannelEffect::Use(slot) => {
                if self.bank.channel(slot).is_some() {
                    self.operation.stop_scan();
                    let _ = self.operation.configure(Setting::Slot, slot as u32);
                    let _ = self.operation.configure(Setting::Mode, 1);
                    self.screen = Screen::Home;
                }
            }
            ChannelEffect::Edit(slot) => {
                self.open_channel_editor(slot);
            }
            ChannelEffect::Copy {
                source,
                destination,
            } => {
                self.operation.disable();

                if self.bank.copy_slot(source, destination) {
                    self.browser.after_change(destination);
                }
            }
            ChannelEffect::Move {
                source,
                destination,
            } => {
                self.operation.disable();

                if self.bank.move_slot(source, destination) {
                    self.browser.after_change(destination);
                }
            }
            ChannelEffect::Delete(slot) => {
                self.operation.disable();

                if self.bank.delete(slot) {
                    self.browser.after_change(slot);
                }
            }
            ChannelEffect::Store(slot) => {
                if let Some(vfo) = self.operation.storable_vfo() {
                    self.operation.disable();
                    if self.bank.store_vfo(slot, vfo, self.operation.vfo_signal(), self.operation.vfo_rx_signal()) {
                        self.browser.after_change(slot);
                    }
                } else {
                    self.cue = Some(super::feedback::Cue::Reject);
                }
            }
        }
    }

    // Confirmed effects are applied outside individual navigation handlers.
    #[inline(never)]
    fn apply(&mut self, effect: Effect) {
        self.cue = Some(match &effect {
            Effect::Home => super::feedback::Cue::Back,
            Effect::Set(_, _) | Effect::File(_) => super::feedback::Cue::Apply,
            Effect::Action(Action::DeleteChannel) => super::feedback::Cue::Delete,
            _ => super::feedback::Cue::Enter,
        });

        match effect {
            Effect::Home => {
                if self.preferences.autosave == 1 && self.changes.dirty() {
                    self.unsaved_warning = true;
                } else {
                    self.screen = Screen::Home;
                }
            }
            Effect::Audition(cue) => {
                // Preview does not replace either saved sound selection. Feedback retains the normal local-only RF ownership rules.
                self.cue = Some(cue);
            }
            Effect::Set(Setting::SlopeEnabled, value) => {
                if cfg!(feature = "fam") && value < 2 {
                    self.slope.enabled = value != 0;
                }
            }
            Effect::Set(Setting::SlopeSide, value) => {
                if cfg!(feature = "fam") && value < 2 {
                    self.slope.upper = value != 0;
                }
            }
            Effect::Set(Setting::SlopeDelta, value) => {
                if cfg!(feature = "fam") && value < 500 {
                    self.slope.delta = value as u16 + 1;
                }
            }
            Effect::Set(Setting::SlopeWidth, value) => {
                if cfg!(feature = "fam") && value < 2 {
                    self.slope.narrow = value != 0;
                }
            }
            Effect::Set(Setting::DualWatch, value) => {
                if value < 2 {
                    self.operation.stop_scan();
                    self.dual.set(value != 0);
                }
            }
            Effect::Set(Setting::SpectrumEnabled, value) => {
                self.preferences.spectrum = value != 0;
            }
            Effect::Set(Setting::SpectrumStep, value) => {
                if value < crate::steps::COUNT {
                    self.preferences.spectrum_step =
                        crate::steps::code_at(value) as u8;
                }
            }
            Effect::Set(Setting::SpectrumRssi, value) => {
                self.preferences.spectrum_rssi = if value == 32 {
                    511
                } else {
                    (value * 16) as u16
                };
            }
            Effect::Set(Setting::SpectrumNoise, value) => {
                self.preferences.spectrum_noise = if value == 8 {
                    127
                } else {
                    (value * 16) as u8
                };
            }
            Effect::Set(Setting::Autosave, value) => {
                self.preferences.autosave = value as u8;
            }
            Effect::Set(Setting::ScanDwell, value) => {
                self.preferences.dwell = value as u8;
                self.operation.scan_preferences(self.preferences);
            }
            Effect::Set(Setting::ScanHold, value) => {
                self.preferences.hold = value as u8;
                self.operation.scan_preferences(self.preferences);
            }
            Effect::Set(Setting::ScanResume, value) => {
                self.preferences.resume = value as u8;
                self.operation.scan_preferences(self.preferences);
            }
            Effect::Set(Setting::ScanDirection, value) => {
                self.preferences.reverse = value != 0;
                self.operation.scan_preferences(self.preferences);
            }
            Effect::Set(Setting::ScanSkip, value) => {
                self.preferences.set_skipped(self.operation.slot, value != 0);
                self.operation.scan_preferences(self.preferences);
            }
            Effect::Set(Setting::Ham, 0) => {
                self.operation.stop_scan();
                self.warning_stage = 1;
                self.screen = Screen::HamWarning;
            }
            Effect::Set(Setting::Ham, _) => {
                self.ham = true;
                self.warning_stage = 0;
            }
            Effect::Set(Setting::Power, value) => {
                if value < crate::app::tx_options::POWER_COUNT as u32 {
                    self.power = value as u8;
                }
            }
            Effect::Set(Setting::Tot, value) => {
                if value < crate::app::tx_options::timeout_count() {
                    self.tot = value as u8;
                }
            }
            #[cfg(feature = "ptt-id")]
            Effect::Set(Setting::MyId, value) => {
                if value <= 65535 {
                    self.identification.set_number(value as u16);
                }
            }
            #[cfg(feature = "ptt-id")]
            Effect::Set(Setting::PttId, value) => {
                if value > 2 || !self.identification.set_transmit(value as u8) {
                    self.cue = Some(super::feedback::Cue::Reject);
                }
            }
            #[cfg(feature = "ptt-id")]
            Effect::Set(Setting::IdReceive, value) => {
                if value < 2 {
                    self.identification.receive = value != 0;
                }
            }
            Effect::Set(Setting::Roger, value) => {
                self.sounds.roger = value as u8;
            }
            Effect::Set(Setting::Permit, value) => {
                self.sounds.permit = value as u8;
            }
            Effect::Set(Setting::BootTone, value) => {
                self.sounds.boot = value != 0;
            }
            Effect::Set(Setting::TxCompression, value) => {
                if value < 2 {
                    self.voice.compression = value != 0;
                }
            }
            Effect::Set(Setting::MicAgc, value) => {
                if value < 2 {
                    self.voice.agc = value != 0;
                }
            }
            Effect::Set(Setting::Light, value) => {
                self.light = value != 0;
            }
            Effect::Set(Setting::Refresh, value) => {
                self.period = match value {
                    0 => 125,
                    1 => 250,
                    _ => 500,
                };
            }
            Effect::Set(Setting::CwStartup, value) => {
                if cfg!(feature = "cw-debug") && value < 2 {
                    self.cw_startup = value as u8;
                    #[cfg(feature = "cw")]
                    self.cw.cancel();
                }
            }
            Effect::Set(Setting::CwSetupWait, value) => {
                if cfg!(feature = "cw-debug") && value < 4 {
                    self.cw_setup_wait = value as u8;
                    #[cfg(feature = "cw")]
                    self.cw.cancel();
                }
            }
            Effect::Set(setting, value) => {
                if let Some(field) = setting.vox_field() {
                    let _ = self.vox.configure(field, value);
                } else {
                    // An absent CW runtime retains its checked settings through Save and Load, but has no editable CW owner. Ordinary appearance and radio controls are independent of those persistent fields.
                    if cfg!(feature = "cw") {
                        if let Some(field) = setting.tail_field() {
                            if self.cw_tail.configure(field, value) {
                                #[cfg(feature = "cw")]
                                self.cw.cancel();
                            }
                            return;
                        }

                        if let Some(field) = setting.control_field() {
                            if self.cw_controls.configure(field, value) {
                                #[cfg(feature = "cw")]
                                self.cw.cancel();
                            }
                            return;
                        }

                        if let Some(field) = setting.cw_field() {
                            let mut settings = match crate::cw::Settings::decode(
                                self.cw_word,
                            ) {
                                Some(value) => value,
                                None => panic!("owned CW settings rejected"),
                            };

                            let value = if field == 6 && !cfg!(feature = "cw-debug") {
                                if value == 1 { 2 } else { value }
                            } else {
                                value
                            };

                            if settings.configure(field, value) {
                                self.cw_word = settings.word();

                                #[cfg(feature = "cw")]
                                self.cw.restore_settings(self.cw_word);
                            }

                            return;
                        }
                    }

                    if !self.appearance.configure(setting, value) {
                        let _ = self.operation.configure(setting, value);
                    }
                }
            }
            Effect::Action(action) => match action {
                Action::VoxGraph => {
                    if cfg!(feature = "cw") {
                        self.cue = Some(super::feedback::Cue::Reject);
                        return;
                    }
                    self.operation.stop_scan();
                    self.vox_editor = Some(super::vox_editor::Editor::new(self.vox));
                    self.screen = Screen::VoxGraph;
                }
                #[cfg(feature = "cw-debug")]
                Action::CwProbe => {
                    self.operation.stop_scan();
                    #[cfg(feature = "spectrum")]
                    self.scope.stop();
                    self.cw.open();
                    self.f_held = false;
                    self.screen = Screen::Cw;
                }
                #[cfg(feature = "fsk")]
                Action::Fsk => {
                    if !self.operation.cw_selected()
                        && self.operation.tune(self.bank).is_some_and(|tune| !tune.am)
                    {
                        self.operation.stop_scan();
                        #[cfg(feature = "spectrum")]
                        self.scope.stop();
                        let _ = self.operation.configure(Setting::Rx, 1);
                        self.f_held = false;
                        self.screen = Screen::Fsk;
                    } else {
                        self.cue = Some(super::feedback::Cue::Reject);
                    }
                }
                Action::RxSignal => {
                    if self.operation.tx_route().is_some() {
                        self.operation.stop_scan();
                        self.signal_editor = Some(super::tx_signal::Editor::new(
                            self.operation.vfo_rx_signal(),
                        ));
                        self.screen = Screen::RxSignal;
                    } else {
                        self.cue = Some(super::feedback::Cue::Reject);
                    }
                }
                Action::TxSignal => {
                    if self.operation.tx_route().is_some() {
                        self.operation.stop_scan();
                        self.signal_editor = Some(super::tx_signal::Editor::new(
                            self.operation.vfo_signal(),
                        ));
                        self.screen = Screen::TxSignal;
                    } else {
                        self.cue = Some(super::feedback::Cue::Reject);
                    }
                }
                Action::TxRoute => {
                    if let Some(route) = self.operation.tx_route() {
                        self.operation.stop_scan();
                        self.route_editor = Some(super::tx_route::Editor::new(
                            self.operation.active_vfo().frequency,
                            route,
                        ));
                        self.screen = Screen::TxRoute;
                    } else {
                        self.cue = Some(super::feedback::Cue::Reject);
                    }
                }
                Action::ScanRange => {
                    self.operation.disable();
                    self.range_editor = Some(super::scan_range::Editor::new(
                        self.preferences.lower,
                        self.preferences.upper,
                    ));
                    self.screen = Screen::ScanRange;
                }
                Action::Spectrum => {
                    if self.operation.cw_selected() {
                        self.cue = Some(super::feedback::Cue::Reject);
                        return;
                    }

                    #[cfg(feature = "spectrum")]
                    {
                        self.operation.stop_scan();
                        self.scope.start(
                            crate::mcu::tick::snapshot(),
                            self.operation.request(self.bank),
                            self.preferences,
                        );
                        self.screen = Screen::Spectrum;
                    }

                    #[cfg(not(feature = "spectrum"))]
                    {
                        // The selected menu catalog has no Spectrum action. A direct internal request still cannot retune RF.
                        self.cue = Some(super::feedback::Cue::Reject);
                    }
                }
                Action::Frequency => {
                    self.operation.handle(press(Key::Eight), self.bank);
                    self.screen = Screen::Home;
                }
                Action::Scan => {
                    self.operation.handle(press(Key::Nine), self.bank);
                    self.screen = Screen::Home;
                }
                Action::SaveChannel => {
                    self.operation.handle(press(Key::Five), self.bank);
                    self.screen = Screen::Home;
                }
                Action::ChannelList => {
                    self.operation.stop_scan();
                    self.browser.open(self.operation.slot);
                    self.screen = Screen::Channels;
                }
                Action::EditChannel => {
                    self.open_channel_editor(self.operation.slot);
                }
                Action::DeleteChannel => {
                    self.operation.disable();
                    let _ = self.bank.delete(self.operation.slot);
                    self.screen = Screen::Home;
                }
                Action::System => {
                    self.screen = Screen::System;
                }
                Action::Input => {
                    self.screen = Screen::Input;
                }
                Action::Memory => {
                    self.screen = Screen::Memory;
                }
                Action::Storage => {
                    self.ram_reset = false;
                    self.screen = Screen::Files;
                }
                Action::Help => {
                    self.screen = Screen::Help;
                }
                Action::Stacks => {
                    self.screen = Screen::Stacks;
                }
                Action::Power => {
                    self.screen = Screen::Power;
                }
                Action::Radio => {
                    self.screen = Screen::Radio;
                }
                Action::Runtime => {
                    self.screen = Screen::Runtime;
                }
                Action::Layout => {
                    self.screen = Screen::Layout;
                }
                Action::About => {
                    self.screen = Screen::About;
                }
                Action::Serial => {
                    if cfg!(feature = "uart") {
                        self.screen = Screen::Serial;
                    } else {
                        self.cue = Some(super::feedback::Cue::Reject);
                    }
                }
                Action::LastFault => {
                    self.test_refused = false;
                    self.screen = Screen::LastFault;
                }
            },
            Effect::File(action) => {
                self.operation.disable();
                self.file_action = Some(action);
                self.ram_reset = false;
                self.screen = Screen::Files;
            }
            Effect::Test(test) => {
                self.operation.disable();
                self.test_action = Some(test);
                self.test_refused = false;
                self.screen = Screen::LastFault;
            }
        }
    }

    /// Persistent changes are reconciled after dispatch. Draft edits, cursor motion, and cancelled candidates leave the baseline unchanged.
    #[inline(never)]
    pub(super) fn handle(&mut self, event: Event) {
        self.last = Some(event);

        if matches!(event.key, Key::Ptt) {
            return;
        }

        // A single input batch can select a different nested editor. Recheck ownership for each event, not just once per batch.
        #[cfg(feature = "editor-overlay")]
        if self.editor_blocked(event) {
            return;
        }

        if matches!(event.edge, Edge::Down) {
            self.cue = Some(match event.key {
                Key::Menu => super::feedback::Cue::Enter,
                Key::Exit => super::feedback::Cue::Back,
                _ => super::feedback::Cue::Key,
            });
        }

        #[cfg(feature = "cw")]
        let before = (
            self.operation.active,
            self.operation.cw_selected(),
            self.operation.request(self.bank),
        );

        self.dispatch(event);

        // Navigation and any profile/setting operation cannot inherit a voice latch or an automatic request from the preceding UI state.
        if matches!(event.edge, Edge::Down | Edge::Hold | Edge::Repeat) {
            self.cancel_vox();
        }

        #[cfg(feature = "cw")]
        {
            let after = self.operation.request(self.bank);
            if before.0 != self.operation.active
                || before.1 != self.operation.cw_selected()
                || before.2.frequency != after.frequency
                || before.2.enabled != after.enabled
                || before.2.am != after.am
                || before.2.narrow != after.narrow
            {
                self.cw.cancel();
            }
        }

        self.reconcile_settings();
    }

    // Screen dispatch borrows each concrete editor only for its key operation.
    #[inline(never)]
    fn dispatch(&mut self, event: Event) {
        if !cfg!(feature = "cw") && matches!(self.screen, Screen::VoxGraph) {
            let effect = self.vox_editor.as_mut().and_then(|editor| editor.key(event));
            match effect {
                Some(super::vox_editor::Effect::Cancel) => {
                    self.vox_editor = None;
                    self.screen = Screen::Menu;
                }
                Some(super::vox_editor::Effect::Apply(threshold)) => {
                    self.vox.threshold = threshold;
                    self.vox_editor = None;
                    self.screen = Screen::Menu;
                    self.cue = Some(super::feedback::Cue::Apply);
                }
                None => {}
            }
            return;
        }

        #[cfg(feature = "cw")]
        if self.cw_shortcut(event) {
            return;
        }

        #[cfg(feature = "cw")]
        if matches!(self.screen, Screen::CwScope) {
            if matches!(event.edge, Edge::Down | Edge::Repeat) {
                match event.key {
                    Key::Up | Key::Down => {
                        let field = self.cw_scope.field;
                        let step = if self.cw_scope.coarse && field != 1 { 5 } else { 1 };
                        self.cw_controls.shift(field, matches!(event.key, Key::Up), step);
                        self.cw.cancel();
                    }
                    Key::Menu if matches!(event.edge, Edge::Down) => {
                        self.cw_scope.field = (self.cw_scope.field + 1) % 3;
                    }
                    Key::F if matches!(event.edge, Edge::Down) => {
                        self.cw_scope.coarse = !self.cw_scope.coarse;
                    }
                    Key::Exit if matches!(event.edge, Edge::Down) => {
                        self.cw.cancel();
                        self.screen = Screen::Home;
                    }
                    _ => {}
                }
            }
            return;
        }

        #[cfg(feature = "cw")]
        if matches!(self.screen, Screen::Home)
            && self.operation.cw_selected()
            && !self.operation.editing()
            && !self.cw.usb_input()
            && matches!(event.key, Key::Side1)
        {
            return;
        }

        #[cfg(feature = "cw-debug")]
        if matches!(self.screen, Screen::Cw) {
            if matches!(event.edge, Edge::Down) {
                match event.key {
                    Key::Exit => {
                        self.cw.cancel();
                        self.screen = Screen::Home;
                    }
                    Key::Menu => self.open_menu(),
                    Key::Zero => self.cw.clear_text(),
                    _ => {}
                }
            }
            return;
        }

        #[cfg(feature = "fsk")]
        if matches!(self.screen, Screen::Fsk) {
            if self.fsk.key(event) {
                self.screen = Screen::Home;
            }
            return;
        }

        if matches!(self.screen, Screen::TxSignal | Screen::RxSignal) {
            let receive = matches!(self.screen, Screen::RxSignal);
            let effect = self.signal_editor.as_mut().and_then(|editor| editor.key(event));
            match effect {
                Some(super::tx_signal::Effect::Cancel) => {
                    self.signal_editor = None;
                    self.screen = Screen::Menu;
                }
                Some(super::tx_signal::Effect::Apply(value)) => {
                    let applied = if receive {
                        self.operation.set_vfo_rx_signal(value)
                    } else {
                        self.operation.set_vfo_signal(value)
                    };
                    if applied {
                        self.signal_editor = None;
                        self.screen = Screen::Menu;
                        self.cue = Some(super::feedback::Cue::Apply);
                    } else {
                        self.cue = Some(super::feedback::Cue::Reject);
                    }
                }
                None => {}
            }
            return;
        }

        if matches!(self.screen, Screen::TxRoute) {
            let effect = self.route_editor.as_mut().and_then(|editor| editor.key(event));
            match effect {
                Some(super::tx_route::Effect::Refuse) => {
                    self.cue = Some(super::feedback::Cue::Reject);
                }
                Some(super::tx_route::Effect::Cancel) => {
                    self.route_editor = None;
                    self.screen = Screen::Menu;
                }
                Some(super::tx_route::Effect::Apply(route)) => {
                    if self.operation.set_tx_route(route) {
                        self.route_editor = None;
                        self.screen = Screen::Menu;
                        self.cue = Some(super::feedback::Cue::Apply);
                    } else {
                        self.cue = Some(super::feedback::Cue::Reject);
                    }
                }
                None => {}
            }
            return;
        }

        if matches!(self.screen, Screen::Import) {
            if !crate::app::time::reached(
                crate::mcu::tick::snapshot(), self.import_ready_at,
            ) {
                return;
            }

            if matches!(event.edge, Edge::Down) {
                match event.key {
                    Key::Menu => self.import_decision = Some(true),
                    Key::Exit => self.import_decision = Some(false),
                    _ => {}
                }
            }
            return;
        }

        if matches!(self.screen, Screen::ScanRange) {
            let effect = self.range_editor.as_mut().and_then(|editor| editor.key(event));

            match effect {
                Some(super::scan_range::Effect::Refuse) => {
                    self.cue = Some(super::feedback::Cue::Reject);
                }
                Some(super::scan_range::Effect::Cancel) => {
                    self.range_editor = None;
                    self.screen = Screen::Menu;
                }
                Some(super::scan_range::Effect::Apply(lower, upper)) => {
                    self.preferences.lower = lower;
                    self.preferences.upper = upper;
                    self.operation.scan_preferences(self.preferences);
                    self.range_editor = None;
                    self.screen = Screen::Menu;
                }
                None => {}
            }
            return;
        }

        #[cfg(feature = "spectrum")]
        if matches!(self.screen, Screen::Spectrum) {
            let effect = self.scope.key(event, crate::mcu::tick::snapshot());

            match effect {
                Some(super::spectrum::Effect::Exit) => {
                    self.screen = Screen::Home;
                }
                Some(super::spectrum::Effect::Tune(frequency)) => {
                    let _ = self.operation.select_frequency(frequency);
                    self.screen = Screen::Home;
                }
                None => {}
            }
            return;
        }

        if self.unsaved_warning {
            if matches!(event.edge, Edge::Down) {
                match event.key {
                    Key::Menu => {
                        self.operation.disable();
                        self.file_action = Some(FileAction::Save);
                        self.automatic_save = false;
                        self.unsaved_warning = false;
                        self.screen = Screen::Files;
                    }
                    Key::Exit => {
                        self.unsaved_warning = false;
                        self.screen = Screen::Home;
                    }
                    _ => {}
                }
            }

            return;
        }

        if matches!(self.screen, Screen::HamWarning) {
            if matches!(event.edge, Edge::Down) {
                match event.key {
                    Key::Exit => {
                        self.warning_stage = 0;
                        self.screen = Screen::Menu;
                    }
                    Key::Menu if self.warning_stage == 1 => {
                        self.warning_stage = 2;
                    }
                    Key::Menu if self.warning_stage == 2 => {
                        self.ham = false;
                        self.warning_stage = 0;
                        self.screen = Screen::Menu;
                    }
                    _ => {}
                }
            }

            return;
        }

        if matches!(self.screen, Screen::Channels) {
            if let Some(effect) = self.browser.key(event, self.bank) {
                self.apply_channel(effect);
            }

            return;
        }

        if matches!(self.screen, Screen::Channel) {
            let effect = self.channel_editor
                .as_mut()
                .and_then(|editor| editor.key(event));

            match effect {
                Some(super::channel::Effect::Refuse) => {
                    self.cue = Some(super::feedback::Cue::Reject);
                }
                Some(super::channel::Effect::Cancel) => {
                    self.channel_editor = None;
                    self.browser.open(self.operation.slot);
                    self.screen = Screen::Channels;
                }
                Some(super::channel::Effect::Apply(slot, channel)) => {
                    if self.bank.update(slot, channel) {
                        self.cue = Some(super::feedback::Cue::Apply);
                        self.operation.disable();
                        let _ = self.operation.configure(Setting::Slot, slot as u32);
                        let _ = self.operation.configure(Setting::Mode, 1);

                        self.channel_editor = None;
                        self.browser.after_change(slot);
                        self.screen = Screen::Channels;
                    }
                }
                None => {}
            }

            return;
        }

        if matches!(self.screen, Screen::Home) && self.operation.editing() {
            self.operation.handle(event, self.bank);
            if matches!(event.edge, Edge::Down) && self.operation.entry_refused() {
                self.cue = Some(super::feedback::Cue::Reject);
            }
            return;
        }

        if matches!(event.key, Key::Side1) && matches!(event.edge, Edge::Down) {
            self.light = !self.light;
            return;
        }

        if matches!(self.screen, Screen::Menu) {
            let values = self.values();

            if let Some(effect) = self.menu.key(event, values) {
                self.apply(effect);
            }

            return;
        }

        if !matches!(self.screen, Screen::Home) {
            if matches!(event.edge, Edge::Down) {
                match event.key {
                    Key::Menu => self.open_menu(),
                    Key::Exit | Key::Star => self.screen = Screen::Home,
                    _ => {}
                }
            }

            return;
        }

        if matches!(event.key, Key::F) {
            match event.edge {
                Edge::Down => {
                    self.f_held = false;
                }
                Edge::Hold => {
                    self.f_held = true;
                    if !self.operation.cw_selected() {
                        self.operation.handle(press(Key::Zero), self.bank);
                    }
                }
                Edge::Up if !self.f_held => {
                    self.operation.handle(press(Key::Six), self.bank);
                }
                _ => {}
            }

            return;
        }

        if matches!(event.edge, Edge::Down) {
            match event.key {
                Key::Menu => {
                    self.open_menu();
                    return;
                }
                Key::Exit => {
                    self.operation.disable();
                    return;
                }
                Key::Side2 => {
                    self.operation.handle(press(Key::Menu), self.bank);
                    return;
                }
                Key::Star => {
                    self.operation.handle(press(Key::Four), self.bank);
                    return;
                }
                key if digit(key) => {
                    self.operation.handle(press(Key::Eight), self.bank);
                    self.operation.handle(event, self.bank);
                    return;
                }
                _ => {}
            }
        }

        if matches!(event.key, Key::Up | Key::Down) {
            self.operation.handle(event, self.bank);
        }
    }

    #[cfg(feature = "cw")]
    fn cw_shortcut(&mut self, event: Event) -> bool {
        if !matches!(self.screen, Screen::Home)
            || !self.operation.cw_selected()
            || self.operation.editing()
            || self.unsaved_warning
        {
            self.seven = 0;
            return false;
        }
        if !matches!(event.key, Key::Seven) {
            return false;
        }

        let action = match event.edge {
            Edge::Down => {
                self.seven = 1;
                return true;
            }
            Edge::Hold if self.seven == 1 => {
                self.seven = 2;
                self.cw_controls.hold
            }
            Edge::Up => {
                let pending = self.seven == 1;
                self.seven = 0;
                if !pending { return true; }
                if self.cw_controls.tap == 0 {
                    self.operation.handle(press(Key::Eight), self.bank);
                    self.operation.handle(press(Key::Seven), self.bank);
                    return true;
                }
                self.cw_controls.tap
            }
            _ => return true,
        };

        match action {
            0 => {}
            1 => {
                self.operation.stop_scan();
                self.cw.cancel();
                self.cw_scope.open();
                self.screen = Screen::CwScope;
            }
            2..=5 => {
                let setting = match action {
                    2 => Some(Setting::CwRfGain),
                    3 => Some(Setting::CwVolume),
                    4 => Some(Setting::CwThreshold),
                    _ => None,
                };
                self.cw.cancel();
                let values = self.values();
                self.menu.open_cw(setting, values);
                self.screen = Screen::Menu;
            }
            6 => self.cw.clear_text(),
            _ => {}
        }
        true
    }

    pub(super) fn cw_scope_active(&self) -> bool {
        #[cfg(feature = "cw")]
        { matches!(self.screen, Screen::CwScope) }
        #[cfg(not(feature = "cw"))]
        { false }
    }

    /// CW foreground ownership requires an enabled Home VFO with no detached frequency entry or scan. Display scheduling, contact acquisition and RF admission use the same eligibility predicate.
    #[inline(never)]
    pub(super) fn cw_active(&self) -> bool {
        cfg!(feature = "cw")
            && matches!(self.screen, Screen::Home)
            && self.operation.cw_selected()
            && !self.operation.editing()
            && !self.operation.scanning()
            && self.operation.request(self.bank).enabled
    }

    #[cfg(feature = "cw")]
    pub(super) fn cw_controls(&self) -> crate::cw_controls::Controls {
        self.cw_controls
    }

    #[cfg(feature = "cw")]
    pub(super) fn cw_tail_word(&self) -> u8 {
        self.cw_tail.word()
    }

    /// Ordinary CW supplies fixed SYNC and KEEP ALL startup choices. Diagnostics may supply volatile overrides. The transmitter validates and freezes the resulting values for one complete attempt.
    #[cfg(feature = "cw")]
    pub(super) fn cw_start_options(&self) -> (u8, u8) {
        if cfg!(feature = "cw-debug") {
            (self.cw_startup, self.cw_setup_wait)
        } else {
            (0, 0)
        }
    }

    #[cfg(feature = "cw")]
    pub(super) fn cw_qsk(&self) -> bool {
        self.cw_word & (1 << 18) == 0
    }

    #[cfg(feature = "cw")]
    fn cw_inputs(&self) -> bool {
        #[cfg(feature = "cw-debug")]
        {
            matches!(self.screen, Screen::Cw)
        }
        #[cfg(not(feature = "cw-debug"))]
        {
            false
        }
    }

    #[cfg(feature = "cw")]
    pub(super) fn cw_usb(&self) -> bool {
        (self.cw_active() || self.cw_inputs()) && self.cw.usb_input()
    }

    #[cfg(feature = "cw")]
    pub(super) fn cw_drive(
        &mut self,
        now: u32,
        input: &Input,
        transmitter: &crate::drivers::bk4829::transmit::Transmitter,
        eligible: bool,
    ) -> super::cw::Demand {
        if !self.cw_active() || !eligible {
            self.cw.cancel();
            #[cfg(feature = "cw-debug")]
            if self.cw_inputs() {
                self.cw.observe_contacts(input.cw_contacts(now, self.cw.usb_input()));
            }

            return if self.operation.cw_selected() || self.dual_cw() {
                self.cw.idle_demand(true)
            } else {
                super::cw::Demand::off()
            };
        }

        self.cw.drive(
            now, input.cw_contacts(now, self.cw.usb_input()),
            transmitter.engaged(), transmitter.cw_ready(),
            transmitter.cw_mark_ready(), transmitter.cw_prepare_ticks(),
            transmitter.view().error,
        )
    }

    /// RX observations come from the receiver's independent fast envelope. TX observations follow the transmitter's completed foreground step.
    #[cfg(feature = "cw")]
    pub(super) fn observe_cw(
        &mut self,
        now: u32,
        receiver: &crate::drivers::bk4829::receive::Receiver,
        transmitter: &crate::drivers::bk4829::transmit::Transmitter,
    ) {
        if matches!(self.screen, Screen::CwScope) {
            let sample = receiver.cw_sample().map(|(tick, _)| {
                (tick, receiver.view().rssi)
            });
            self.cw_scope.observe(sample);
        }

        if self.operation.cw_selected() || self.cw_inputs() {
            self.cw.observe(
                now,
                receiver.cw_sample(),
                #[cfg(feature = "cw-debug")]
                receiver.cw_probe(),
                transmitter.view(),
                transmitter.cw_ready(),
            );
        }
    }

    /// Zero outside the dedicated probe. Selection is volatile and frozen by the transmitter at a newly admitted PTT attempt.
    #[cfg(feature = "fsk")]
    pub(super) fn fsk_status(&self) -> u8 {
        if matches!(self.screen, Screen::Fsk) { self.fsk.selected() } else { 0 }
    }

    #[cfg(feature = "fsk")]
    pub(super) fn fsk_message(&self) -> Option<crate::link::Message> {
        if matches!(self.screen, Screen::Fsk) {
            self.fsk.message()
        } else {
            None
        }
    }

    /// Automatic responses are admitted on any FSK application tab, not on another radio screen. Manual PTT retains tx_scope and can_send.
    #[cfg(feature = "fsk")]
    pub(super) fn fsk_ack_scope(&self) -> bool {
        let request = self.receive_request();
        matches!(self.screen, Screen::Fsk)
            && request.enabled && !request.am && request.narrow
            && !request.monitor && request.squelch != 0
            && !self.operation.editing() && !self.operation.scanning()
    }

    #[cfg(feature = "fsk")]
    pub(super) fn fsk_ack(&self) -> Option<crate::link::Packet> {
        if matches!(self.screen, Screen::Fsk) {
            self.fsk.ack_packet()
        } else {
            None
        }
    }

    #[cfg(feature = "fsk")]
    pub(super) fn observe_fsk(
        &mut self,
        view: crate::drivers::bk4829::fsk::View,
        packet: Option<crate::link::Packet>,
        transmitter: TxView,
        automatic: bool,
        ack_result: Option<(crate::link::Packet, bool)>,
    ) {
        self.fsk.observe(view, packet, transmitter, automatic, ack_result);
    }

    pub(super) fn export_channels(&self, bytes: &mut [u8]) {
        self.bank.export_wire(bytes);
    }

    pub(super) fn prepare_import(&mut self, bytes: &[u8], version: u8, now: u32) -> bool {
        let count = match Bank::validate_wire(bytes, version) {
            Some(count) => count,
            None => return false,
        };

        self.operation.disable();
        #[cfg(feature = "spectrum")]
        self.scope.stop();
        self.range_editor = None;
        self.route_editor = None;
        self.signal_editor = None;
        self.channel_editor = None;
        self.unsaved_warning = false;
        self.import_count = count;
        self.import_decision = None;
        self.import_ready_at = now.wrapping_add(250);
        self.screen = Screen::Import;

        true
    }

    pub(super) fn take_import_decision(&mut self) -> Option<bool> {
        self.import_decision.take()
    }

    pub(super) fn finish_import(&mut self, bytes: &[u8], version: u8, accept: bool) {
        if accept && self.bank.import_wire(bytes, version) {
            self.cue = Some(super::feedback::Cue::Apply);
            self.operation.disable();
            self.preferences.skipped = 0;
            self.operation.scan_preferences(self.preferences);
            // Bank replacement does not change the independent HAM setting.
            self.browser.open(self.operation.slot);
            self.screen = Screen::Channels;
            self.reconcile_settings();
        } else {
            self.cue = Some(super::feedback::Cue::Reject);
            self.screen = Screen::Home;
        }
    }

    pub(super) fn take_test_action(&mut self) -> Option<crate::debug::Test> {
        self.test_action.take()
    }

    pub(super) fn refuse_test(&mut self) {
        self.test_refused = true;
        self.screen = Screen::LastFault;
    }

    /// Save uses the ordinary journal and its existing exact completion event. Automatic scheduling does not accept a baseline before commit succeeds. The caller excludes carrier activity, PTT, TX, boot cues, and busy I/O.
    pub(super) fn autosave_poll(
        &mut self,
        now: u32,
        eligible: bool,
        journal_busy: bool,
        journal_error: u32,
    ) {
        if self.automatic_save && !journal_busy && journal_error != 0 {
            self.autosave.failed();
            self.automatic_save = false;
        }

        let scope = matches!(self.screen, Screen::Home)
            && !self.operation.editing()
            && !self.operation.scanning()
            && !self.unsaved_warning
            && self.file_action.is_none()
            && !journal_busy
            && journal_error == 0;

        if self.autosave.due(
            now,
            self.preferences.autosave,
            self.changes.dirty(),
            eligible && scope,
        ) {
            self.autosave.attempted(now);
            self.automatic_save = true;
            self.file_action = Some(FileAction::Save);

            // Keep the requested RX state. The foreground temporarily masks it while the journal is busy, then reception resumes normally.
        }
    }

    pub(super) fn take_file_action(&mut self) -> Option<FileAction> {
        self.file_action.take()
    }

    #[inline(never)]
    pub(super) fn saved_state(&self) -> SavedState {
        let mut state = self.operation.snapshot(self.bank, self.light, self.period);

        // Operation owns the low squelch byte. The identification owner supplies the independent nineteen-bit extension.
        state.words[5] |= self.identification.word() << 8;

        state.words[6] = self.sounds.word()
            | (self.voice.word() << 24)
            | ((self.cw_tail.word() as u32) << 26);
        state.words[7] = self.power as u32 | (self.cw_controls.word() << 4);
        self.preferences.write(&mut state.words);
        state.words[108] = self.appearance.word();
        // Operation owns both CW increments above the timeout byte.
        state.words[109] = (state.words[109] & !255) | self.tot as u32;
        state.words[110] = (!self.ham) as u32 | (self.vox.word() << 1);
        state.words[111] = self.dual.enabled() as u32
            | ((self.slope.word() as u32) << 1)
            | (self.cw_word << 13);

        #[cfg(feature = "cw")]
        {
            state.words[111] = (state.words[111] & 0x1FFF)
                | (self.cw.settings_word() << 13);
        }
        state
    }

    pub(super) fn appearance(&self) -> super::appearance::Settings {
        self.appearance
    }

    pub(super) fn take_cue(&mut self) -> Option<super::feedback::Cue> {
        self.cue.take()
    }

    pub(super) fn feedback_scope(&self) -> bool {
        if self.cw_active() {
            return false;
        }

        #[cfg(feature = "fsk")]
        if matches!(self.screen, Screen::Fsk) {
            return false;
        }

        let eligible = !self.dual_active() && !self.operation.scanning()
            && !matches!(self.screen, Screen::Import | Screen::HamWarning | Screen::TxSignal | Screen::RxSignal);

        #[cfg(feature = "spectrum")]
        {
            eligible && !self.scope.active()
                && !matches!(self.screen, Screen::Spectrum)
        }

        #[cfg(not(feature = "spectrum"))]
        {
            eligible
        }
    }

    /// The selected number is global. The receiver and transmitter retain separate operational state and never modify these saved choices.
    #[cfg(feature = "ptt-id")]
    pub(super) fn identification(&self) -> crate::ptt_id::Settings {
        self.identification
    }

    /// A stable single-profile voice Home owns identification reception. Dual Watch and scanning can change destinations independently of the FIFO frame, so neither is eligible for this short packet mode.
    #[cfg(feature = "ptt-id")]
    pub(super) fn identification_rx(&self) -> bool {
        self.identification.receive
            && matches!(self.screen, Screen::Home)
            && !self.operation.cw_selected()
            && !self.operation.editing()
            && !self.operation.scanning()
            && !self.dual_active()
            && !self.unsaved_warning
    }

    pub(super) fn sound_settings(&self) -> super::sound::Settings {
        self.sounds
    }

    pub(super) fn voice_settings(&self) -> crate::voice::Settings {
        self.voice
    }

    #[inline(never)]
    pub(super) fn restore(&mut self, state: &SavedState) -> bool {
        let vox = match crate::vox::Settings::decode(state.words[110] >> 1) {
            Some(value) => value,
            None => return false,
        };
        let cw_controls = match crate::cw_controls::Controls::decode(state.words[7] >> 4) {
            Some(value) => value,
            None => return false,
        };

        let cw_tail = match crate::cw_tail::Settings::decode(state.words[6] >> 26) {
            Some(value) => value,
            None => return false,
        };
        let voice = match crate::voice::Settings::decode(
            (state.words[6] >> 24) & 3,
        ) {
            Some(value) => value,
            None => return false,
        };
        let sounds = match super::sound::Settings::decode(state.words[6]) {
            Some(sounds) => sounds,
            None => return false,
        };

        let identification = match crate::ptt_id::Settings::decode(
            state.words[5] >> 8,
        ) {
            Some(value) => value,
            None => return false,
        };

        let preferences = match super::preferences::Preferences::read(&state.words) {
            Some(preferences) => preferences,
            None => return false,
        };

        let appearance = match super::appearance::Settings::decode(state.words[108]) {
            Some(appearance) => appearance,
            None => return false,
        };

        let slope = match crate::slope::Settings::decode(
            (state.words[111] >> 1) & 0xFFF,
        ) {
            Some(slope) => slope,
            None => return false,
        };
        let cw_word = state.words[111] >> 13;
        if crate::cw::Settings::decode(cw_word).is_none() {
            return false;
        }

        if !self.operation.restore(self.bank, state) {
            return false;
        }

        self.appearance = appearance;
        self.cw_word = cw_word;
        self.cue = None;
        #[cfg(feature = "cw")]
        {
            self.cw = super::cw::Lab::new();
            self.cw.restore_settings(cw_word);
        }
        self.preferences = preferences;
        self.operation.scan_preferences(preferences);
        #[cfg(feature = "spectrum")]
        self.scope.stop();
        self.range_editor = None;
        self.import_decision = None;
        self.unsaved_warning = false;
        self.automatic_save = false;
        self.sounds = sounds;
        self.identification = identification;
        self.voice = voice;
        self.cw_tail = cw_tail;
        self.cw_startup = 0;
        self.cw_setup_wait = 0;
        self.power = (state.words[7] & 15) as u8;
        self.cw_controls = cw_controls;
        self.tot = state.words[109] as u8;
        self.route_editor = None;
        self.signal_editor = None;
        self.dual.set(state.words[111] & 1 != 0);
        self.slope = slope;
        self.ham = state.words[110] & 1 == 0;
        self.vox = vox;
        self.cancel_vox();
        self.vox_sample = None;
        self.vox_editor = None;
        self.warning_stage = 0;
        let _ = self.operation.configure(Setting::Rx, 1);

        self.light = state.words[0] != 0;
        self.period = state.words[1];
        self.file_action = None;
        self.ram_reset = false;
        self.channel_editor = None;
        self.test_action = None;
        self.test_refused = false;
        self.f_held = false;

        self.menu.open();
        self.browser.open(self.operation.slot);
        self.accept_baseline();

        true
    }

    /// Clears the volatile bank without changing the saved-state baseline.
    pub(super) fn reset_ram(&mut self) {
        self.operation = Operation::new();
        let _ = self.operation.configure(Setting::Rx, 1);

        self.power = 0;
        self.tot = crate::app::tx_options::DEFAULT_TOT;
        self.route_editor = None;
        self.signal_editor = None;
        self.dual = super::dual::Watch::new();
        self.ham = true;
        self.warning_stage = 0;
        self.preferences = super::preferences::Preferences::new();
        self.appearance = super::appearance::Settings::new();
        self.cw_word = 0;
        self.cw_controls = crate::cw_controls::Controls::new();
        self.cw_tail = crate::cw_tail::Settings::new();
        self.cw_startup = 0;
        self.cw_setup_wait = 0;
        self.cue = None;
        #[cfg(feature = "cw")]
        {
            self.cw = super::cw::Lab::new();
        }
        self.operation.scan_preferences(self.preferences);
        #[cfg(feature = "spectrum")]
        self.scope.stop();
        self.range_editor = None;
        self.import_decision = None;
        self.unsaved_warning = false;
        self.automatic_save = false;
        self.bank.clear();
        self.light = true;
        self.period = 250;
        self.sounds = super::sound::Settings::new();
        self.identification = crate::ptt_id::Settings::new();
        self.voice = crate::voice::Settings::new();
        self.vox = crate::vox::Settings::new();
        self.cancel_vox();
        self.vox_sample = None;
        self.vox_editor = None;
        self.slope = crate::slope::Settings::new();
        self.file_action = None;
        self.ram_reset = true;
        self.channel_editor = None;
        self.test_action = None;
        self.test_refused = false;
        self.f_held = false;

        self.menu.open();
        self.browser.open(0);
        self.reconcile_settings();
    }

    /// Operational VOX is available only in non-CW firmware compositions. There it remains voice Home only: FSK tabs, drafts, imports, and scanning exclude requests. The threshold graph may observe the comparator without TX permission. CW images retain saved choices but expose neither the graph nor an automatic voice scope.
    pub(super) fn vox_scope(&self) -> bool {
        !cfg!(feature = "cw") && matches!(self.screen, Screen::Home)
            && !self.operation.cw_selected()
            && !self.operation.editing()
            && !self.operation.scanning()
            && !self.unsaved_warning
            && self.operation.request(self.bank).enabled
            && !self.operation.request(self.bank).am
            && !self.operation.request(self.bank).monitor
            && self.operation.squelch != 0
    }

    pub(super) fn vox_graph_active(&self) -> bool {
        !cfg!(feature = "cw") && matches!(self.screen, Screen::VoxGraph)
    }

    /// Zero disables the comparator. Unsupported saved thresholds remain data rather than being silently masked into an admitted threshold.
    pub(super) fn vox_threshold(&self) -> u16 {
        if cfg!(feature = "cw") { return 0; }
        if self.vox_graph_active() {
            return self.vox_editor.as_ref().map_or(0, |editor| editor.threshold());
        }
        if self.vox.enabled && self.vox_scope() {
            self.vox.hardware_threshold().unwrap_or(0)
        } else {
            0
        }
    }

    pub(super) fn cancel_vox(&mut self) {
        if cfg!(feature = "cw") { return; }
        self.vox_gate.cancel();
    }

    /// Normal quiet hold expiry is distinct from a cancelled request. The RF owner still checks the attempt and remaining TOT budget.
    pub(super) fn vox_completed(&self) -> bool {
        !cfg!(feature = "cw") && self.vox_scope() && self.vox_gate.completed()
    }

    /// Presentation follows the actual request gate. It does not equate a detector VOICE latch with admitted RF or measured microphone level.
    fn vox_status(&self, now: u32) -> &'static [u8] {
        if cfg!(feature = "cw") { return b""; }
        if !self.vox.enabled {
            b"VOX OFF"
        } else if self.vox.hardware_threshold().is_none() {
            b"VOX THRESHOLD OUT OF RANGE"
        } else if !self.vox_scope() {
            b"VOX PAUSED"
        } else {
            self.vox_gate.status(now)
        }
    }


    /// RF owners supply comparator observations. Setup is a known bounded handoff: it may retain the original finite hold but cannot renew it. Busy carrier/speaker observations inhibit only initial acquisition; the engaged automatic transmitter has already taken exclusive RF.
    pub(super) fn vox_drive(
        &mut self,
        now: u32,
        sample: Option<crate::vox::Sample>,
        allowed: bool,
        inhibited: bool,
        preparing: bool,
    ) -> bool {
        self.vox_sample = sample;
        if preparing && allowed && self.vox_scope() && !inhibited {
            return self.vox_gate.pause(now);
        }
        self.vox_gate.observe(
            now, self.vox, sample,
            allowed && self.vox_scope(), inhibited,
        )
    }

    /// About accepts two local inspection choices. Zero selects the autonomous sector map; One selects the serial inspection endpoint. Neither choice can originate from a UART command. Consume the event before checking resource availability so it cannot be replayed.
    #[cfg(feature = "flash-read")]
    pub(super) fn take_flash_read(&mut self) -> Option<bool> {
        if !matches!(self.screen, Screen::About) {
            return None;
        }

        let local = match self.last {
            Some(Event { key: Key::Zero, edge: Edge::Down }) => true,
            Some(Event { key: Key::One, edge: Edge::Down }) => false,
            _ => return None,
        };

        self.last = None;
        Some(local)
    }

    pub(super) fn ham_mode(&self) -> bool {
        self.ham
    }

    pub(super) fn power(&self) -> u8 {
        self.power
    }

    pub(super) fn tot_ticks(&self) -> u32 {
        match crate::app::tx_options::timeout_ticks(self.tot) {
            Some(ticks) => ticks,
            None => crate::startup::stop(0x700A),
        }
    }

    pub(super) fn tx_scope(&self) -> bool {
        if self.cw_active() {
            #[cfg(feature = "cw")]
            if self.cw.testing() {
                return false;
            }

            let request = self.receive_request();
            return request.enabled && !request.am
                && !self.operation.editing() && !self.operation.scanning();
        }

        #[cfg(feature = "fsk")]
        if matches!(self.screen, Screen::Fsk) {
            let request = self.receive_request();
            return self.fsk.can_send() && request.enabled && !request.am
                && !self.operation.editing() && !self.operation.scanning();
        }

        matches!(self.screen, Screen::Home)
            && !self.operation.editing()
            && !self.operation.scanning()
            && self.operation.request(self.bank).enabled
    }

    /// Both VFO profiles can be received by this composition and the selected VFO is not CW. A selected CW VFO owns keying, decoding, and break-in restoration, so DW parks there. Without the cw feature a CW request is disabled and would never settle, so any CW VFO excludes DW.
    fn dual_profiles(&self) -> bool {
        !self.operation.cw_selected()
            && (cfg!(feature = "cw")
                || (!self.operation.vfo_cw(0) && !self.operation.vfo_cw(1)))
    }

    /// Receive request for one DW destination. FM and AM profiles are used unchanged. A CW profile becomes narrow baseband without signaling or monitor; its beat offset and speaker gate are selected by the RF task. RF service, settling checks, and the DW screen all use this request.
    #[inline(never)]
    fn dual_request(&self, index: usize) -> Request {
        let mut request = self.operation.vfo_request(index);
        if self.operation.vfo_cw(index) {
            request.narrow = true;
            request.rx_signal = 0;
            request.monitor = false;
        }
        request
    }

    /// DW is currently listening to an unselected CW VFO. The receiver uses its pitch with AUTO gain and a gated speaker; the TX context keeps pitch zero because the selected VFO is not CW.
    #[cfg(feature = "cw")]
    pub(super) fn dual_cw(&self) -> bool {
        self.dual_active() && self.operation.vfo_cw(self.dual.listening())
    }

    /// DW runs only on the normal VFO screen with carrier SQL available. Other modes preserve its session preference but use selected RX.
    #[inline(never)]
    pub(super) fn dual_active(&self) -> bool {
        let request = self.operation.request(self.bank);
        self.dual.enabled()
            && self.dual_profiles()
            && matches!(self.screen, Screen::Home)
            && matches!(self.operation.mode, Mode::Vfo)
            && !self.operation.editing()
            && !self.operation.scanning()
            && !self.scope_active()
            && request.enabled
            && !request.monitor
            && request.squelch != 0
    }

    /// Called before constructing the request used by the RF task.
    pub(super) fn prepare_receive(&mut self, pinned: bool) {
        let eligible = self.dual_active();
        self.dual.prepare(self.operation.active, eligible, pinned);
    }

    /// Construct the effective receive request from the current foreground owner. Temporary CW, Dual Watch and Spectrum selections do not modify the stored tuning profile.
    #[inline(never)]
    pub(super) fn receive_request(&self) -> Request {
        #[cfg(feature = "spectrum")]
        if self.scope.active() {
            return self.scope.request();
        }

        let mut request = if self.dual_active() {
            self.dual_request(self.dual.listening())
        } else {
            self.operation.request(self.bank)
        };
        if matches!(self.screen, Screen::TxRoute | Screen::TxSignal | Screen::RxSignal) {
            request.enabled = false;
        }

        if self.operation.cw_selected() {
            request.enabled &= !request.am && cfg!(feature = "cw");
            request.narrow = true;
            request.rx_signal = 0;
            request.monitor = false;
            if request.squelch == 0 {
                request.squelch = 3;
            }
        }

        #[cfg(feature = "fsk")]
        if matches!(self.screen, Screen::Fsk) {
            // Preserve the saved profile. The FIFO experiment uses one narrow FM path without a competing tone event consumer.
            request.enabled &= !request.am;
            request.narrow = true;
            request.rx_signal = 0;
            request.monitor = false;
        }

        request
    }

    pub(super) fn slope_settings(&self) -> crate::slope::Settings {
        self.slope
    }

    pub(super) fn tx_signal(&self) -> u16 {
        if self.cw_active() {
            return 0;
        }

        #[cfg(feature = "fsk")]
        if matches!(self.screen, Screen::Fsk) {
            return 0;
        }

        if cfg!(feature = "fam") && self.slope.enabled
            && self.operation.request(self.bank).am
        {
            0
        } else {
            self.operation.tx_signal(self.bank)
        }
    }

    pub(super) fn transmit_frequency(&self) -> Result<u32, u32> {
        self.operation.transmit_with(self.bank, self.slope)
    }

    pub(super) fn scope_active(&self) -> bool {
        #[cfg(feature = "spectrum")]
        {
            self.scope.active()
        }

        #[cfg(not(feature = "spectrum"))]
        {
            false
        }
    }

    pub(super) fn observe(&mut self, now: u32, receiver: View, ptt: bool) {
        #[cfg(feature = "spectrum")]
        if self.scope.active() {
            self.scope.observe(now, receiver);
            return;
        }

        if self.dual_active() && !ptt {
            let request = self.dual_request(self.dual.listening());
            let settled = matches!(
                receiver.phase, crate::drivers::bk4829::receive::Phase::Receive
            ) && receiver.frequency == request.frequency
                && receiver.narrow == request.narrow
                && receiver.am == request.am
                && receiver.rx_signal == request.rx_signal;
            self.dual.observe(now, settled, receiver.signal);
        }

        let previous_frequency = self.operation.request(self.bank).frequency;
        let previous_slot = self.operation.slot;

        self.operation.observe(now, receiver, ptt, self.bank);

        let current_frequency = self.operation.request(self.bank).frequency;

        if current_frequency != previous_frequency || self.operation.slot != previous_slot {
            self.reconcile_settings();
        }

        self.operation.publish(now, self.bank);
    }

    #[inline(never)]
    pub(super) fn render(
        &self,
        frame: &mut Frame,
        state: Snapshot,
        input: &Input,
        battery: Reading,
        memory: crate::storage::View,
        receiver: View,
        journal: JournalView,
        transmitter: TxView,
    ) {
        let fsk_screen = {
            #[cfg(feature = "fsk")]
            { matches!(self.screen, Screen::Fsk) }
            #[cfg(not(feature = "fsk"))]
            { false }
        };
        if transmitter.active && !self.cw_active() && !fsk_screen {
            screens::transmit(
                frame, transmitter, battery, memory, self.appearance,
                !cfg!(feature = "cw") && self.vox.enabled,
            );
            return;
        }

        if self.unsaved_warning {
            frame.clear();
            frame.text(2, 0, b"UNSAVED CHANGES");
            frame.fill(0, 8, 128, 1, true);
            frame.text_size(2, 18, b"SETTINGS DIFFER FROM SAVED DATA", ui::font::Size::Small);
            frame.text_size(2, 30, b"MENU SAVES THROUGH THE JOURNAL", ui::font::Size::Small);
            frame.text_size(2, 42, b"EXIT KEEPS CHANGES IN RAM", ui::font::Size::Small);
            frame.text_size(2, 58, b"MENU SAVE / EXIT KEEP", ui::font::Size::Small);
            return;
        }

        #[cfg(feature = "editor-overlay")]
        {
            let id = self.editor_image();

            if !self.editor_window.available(id) {
                frame.clear();

                let error = self.editor_window.error();

                if error == 0 {
                    frame.text(2, 15, b"LOADING EDITOR");
                } else {
                    frame.text(2, 12, b"EDITOR ERROR");
                    frame.hex(2, 25, error);
                    frame.text_size(
                        2, 58, b"EXIT CANCELS DRAFT", ui::font::Size::Small,
                    );
                }

                ui::widgets::number(
                    frame, 2, 39, id as u32, ui::font::Size::Normal,
                );
                return;
            }
        }

        match self.screen {
            Screen::VoxGraph => {
                if cfg!(feature = "cw") {
                    frame.clear();
                    return;
                }
                if let Some(editor) = self.vox_editor.as_ref() {
                    editor.render(
                        frame,
                        self.vox_sample.filter(|sample| {
                            state.tick.wrapping_sub(sample.tick) <= 20
                        }),
                    );
                } else {
                    frame.clear();
                }
            }
            #[cfg(feature = "cw")]
            Screen::CwScope => {
                self.cw_scope.render(frame, self.cw_controls);
            }
            #[cfg(feature = "cw-debug")]
            Screen::Cw => {
                self.cw.render(
                    frame, self.receive_request().frequency, transmitter, receiver,
                );
            }
            #[cfg(feature = "fsk")]
            Screen::Fsk => {
                self.fsk.render(
                    frame, self.receive_request().frequency, receiver,
                    super::power::millivolts(battery.average, memory.calibration),
                );
            }
            Screen::TxSignal | Screen::RxSignal => {
                if let Some(editor) = self.signal_editor.as_ref() {
                    editor.render(frame, matches!(self.screen, Screen::RxSignal));
                } else {
                    frame.clear();
                }
            }
            Screen::TxRoute => {
                if let Some(editor) = self.route_editor.as_ref() {
                    editor.render(frame);
                } else {
                    frame.clear();
                }
            }
            Screen::ScanRange => {
                if let Some(editor) = self.range_editor.as_ref() {
                    editor.render(frame);
                } else {
                    frame.clear();
                }
            }
            #[cfg(feature = "spectrum")]
            Screen::Spectrum => {
                self.scope.render(frame);
            }
            Screen::Import => {
                frame.clear();
                frame.text(2, 0, b"IMPORT CHANNEL BANK");
                frame.fill(0, 8, 128, 1, true);
                frame.text_size(2, 13, b"INCOMING", ui::font::Size::Small);
                ui::widgets::number(
                    frame, 46, 13, self.import_count, ui::font::Size::Small,
                );
                frame.text_size(
                    2, 25, b"ALL SIXTEEN RAM SLOTS REPLACED", ui::font::Size::Small,
                );
                frame.text_size(
                    2, 36, b"ABSENT FILE SLOTS BECOME EMPTY", ui::font::Size::Small,
                );
                frame.text_size(
                    2, 47, b"AUTOSAVE POLICY STILL APPLIES", ui::font::Size::Small,
                );
                frame.text_size(
                    2, 58, b"MENU APPLY / EXIT CANCEL", ui::font::Size::Small,
                );
            }
            Screen::Home => {
                if self.dual.enabled()
                    && self.dual_profiles()
                    && matches!(self.operation.mode, Mode::Vfo)
                    && !self.operation.editing()
                    && !self.operation.scanning()
                {
                    super::home_dual::render(
                        frame, &self.dual, &self.operation,
                        [self.dual_request(0), self.dual_request(1)],
                        receiver, transmitter, battery, memory,
                        self.appearance, self.changes.dirty(), self.slope,
                        !cfg!(feature = "cw") && self.vox.enabled, self.vox_status(state.tick),
                    );
                } else {
                    screens::home(
                        frame,
                        &self.operation,
                        self.bank,
                        input,
                        receiver,
                        transmitter,
                        battery,
                        memory,
                        self.changes.dirty(),
                        self.appearance,
                        self.slope,
                        !cfg!(feature = "cw") && self.vox.enabled,
                        self.vox_status(state.tick),
                        #[cfg(feature = "cw")]
                        if self.operation.cw_selected() {
                            Some({
                let meter_gain = if self.appearance.meter == 3 {
                    Some(self.cw_controls.gain)
                } else {
                    None
                };

                let mut view = self.cw.home_view(meter_gain);
                view.breakin = self.cw_controls.breakin;
                view
            })
                        } else {
                            None
                        },
                    );
                }
            }
            Screen::Channels => {
                self.browser.render(
                    frame,
                    self.bank,
                    self.operation.active_profile(),
                    self.changes.dirty(),
                    self.operation.storable_vfo().is_some(),
                );
            }
            Screen::Channel => {
                if let Some(editor) = self.channel_editor.as_ref() {
                    editor.render(frame);
                } else {
                    frame.clear();
                    frame.text(2, 18, b"NO CHANNEL DRAFT");
                }
            }
            Screen::Menu => {
                self.menu.render(frame, self.values());
            }
            Screen::HamWarning => {
                screens::ham_warning(frame, self.warning_stage);
            }
            Screen::Input => {
                if cfg!(feature = "debug-tools") {
                    screens::inputs(frame, state, input, battery, self.last);
                }
            }
            Screen::System => {
                if cfg!(feature = "debug-tools") {
                    ui::diagnostic(frame, state);
                }
            }
            Screen::Memory => {
                if cfg!(feature = "debug-tools") {
                    screens::memory(frame, memory);
                }
            }
            Screen::Files => {
                screens::files(frame, journal, self.ram_reset, self.changes.dirty());
            }
            Screen::Help => {
                screens::help(frame);
            }
            Screen::Stacks => {
                if cfg!(feature = "diagnostics") {
                    screens::stacks(frame, crate::debug::stack_view());
                }
            }
            Screen::LastFault => {
                if cfg!(feature = "diagnostics") {
                    screens::last_fault(frame, crate::debug::last_fault(), self.test_refused);
                }
            }
            Screen::Power => {
                if cfg!(feature = "diagnostics") {
                    screens::power(frame, battery, memory);
                }
            }
            Screen::Radio => {
                if cfg!(feature = "debug-tools") {
                    screens::radio(frame, receiver, self.operation.squelch);
                }
            }
            Screen::Runtime => {
                if cfg!(feature = "debug-tools") {
                    screens::runtime(frame, crate::debug::timing::view());
                }
            }
            Screen::Layout => {
                if cfg!(feature = "debug-tools") {
                    screens::layout(frame, crate::debug::memory_view(), self.bank);
                }
            }
            Screen::About => {
                screens::about(frame);
            }
            Screen::Serial => {
                if cfg!(feature = "diagnostics") {
                    screens::serial(frame, crate::drivers::uart::diagnostic());
                }
            }
        }
    }
}
