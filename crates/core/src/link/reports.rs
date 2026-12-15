//! Packets to state: each report the pods send lands in the fields its row names, one report per packet.

use pods_proto::addr::BdAddr;
use pods_proto::control::{ControlCommand, ControlId};
use pods_proto::heart_rate::{ERROR_BAD_ARGUMENT, HeartRatePacket, HeartRateService};
use pods_proto::keys::ProximityKeys;
use pods_proto::model::Model;
use pods_proto::packet::{Incoming, classify};
use pods_proto::packets::REQUEST_PROXIMITY_KEYS;

use std::time::Duration;

use super::commands::Setting;
use super::{Action, Machine, Phase, Signal};
use crate::state::{HeartRate, State};

/// Proximity keys and the BlueZ device that supplied them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedKeys {
    pub keys: ProximityKeys,
    /// Absent in key files written before the device was recorded.
    pub device: Option<BdAddr>,
}

impl Machine {
    /// Applies the report in one packet to `state`; a control report held back by an earlier write is dropped.
    pub(super) fn report(&mut self, state: &mut State, sdu: &[u8], now: Duration) -> Vec<Action> {
        // A packet no parser here reads, or one its parser refuses, changes nothing and is not logged.
        let Ok(incoming) = classify(sdu) else {
            return Vec::new();
        };
        match incoming {
            Incoming::Battery(report) => {
                state.batteries.apply(&report);
                self.case_reading = report.batteries.case;
                // corner: a report that names no primary bud keeps the last one, as `Batteries::apply` keeps a missing part.
                if let Some(primary) = report.primary {
                    state.primary = Some(primary);
                }
                self.battery_seen = true;
                if let Phase::Up { rerequest: Some(_) } = self.phase {
                    self.enter(state, Phase::Up { rerequest: None });
                }
                Vec::new()
            }
            Incoming::Ear(report) => {
                self.worn_on_link |= report.any_in_ear();
                state.ear = report;
                if state.heart_rate.is_enabled() && !report.any_in_ear() {
                    self.stop_heart_rate_actions(state, HeartRate::NotWorn)
                } else {
                    if state.heart_rate == HeartRate::NotWorn && report.any_in_ear() {
                        state.heart_rate = HeartRate::Off;
                    }
                    Vec::new()
                }
            }
            Incoming::Control(control) => {
                let settings = &mut self.channel_settings;
                match Setting::read(control) {
                    Some(setting) if settings.admit(setting, now) => settings.show(state, setting),
                    Some(_) => {}
                    None => apply_unheld(settings, control),
                }
                Vec::new()
            }
            Incoming::Metadata(metadata) => {
                state.model = Model::from_number(&metadata.model_number);
                self.worn_on_link |= !state.capabilities().ear_detection;
                state.model_number = metadata.model_number;
                state.device_name = metadata.name;
                // As the C++ daemon asks, with no wait and no retry: pods that never answer cost nothing.
                vec![Action::Send(REQUEST_PROXIMITY_KEYS.to_vec())]
            }
            Incoming::Keys(keys) => self
                .active
                .map(|device| {
                    Action::Signal(Signal::Keys(SavedKeys {
                        keys,
                        device: Some(device),
                    }))
                })
                .into_iter()
                .collect(),
            Incoming::UplinkState(uplink) => vec![Action::Signal(Signal::Uplink(uplink))],
            Incoming::Awareness(awareness) => vec![Action::Signal(Signal::Awareness(awareness))],
            Incoming::HeartRate(packet) => self.heart_rate_packet(state, packet),
            Incoming::Uplink(_) | Incoming::Other { .. } | Incoming::Foreign => Vec::new(),
        }
    }
}

impl Machine {
    /// Applies one `0x0017` heart-rate report or service ACK while monitoring is enabled.
    fn heart_rate_packet(&mut self, state: &mut State, packet: HeartRatePacket) -> Vec<Action> {
        if !state.heart_rate.is_enabled() {
            return Vec::new();
        }
        match packet {
            HeartRatePacket::Ack(ack) => {
                if ack.service == HeartRateService::V2
                    && ack.error == Some(ERROR_BAD_ARGUMENT)
                    && !self.heart_rate_tried_fallback
                {
                    self.heart_rate_service = Some(HeartRateService::V1);
                    self.heart_rate_tried_fallback = true;
                    return vec![Action::Send(HeartRateService::V1.start_packet().to_vec())];
                }
                if ack.error.is_none() && state.heart_rate == HeartRate::Starting {
                    self.heart_rate_service = Some(ack.service);
                    state.heart_rate = HeartRate::Measuring { confidence: 0 };
                }
                Vec::new()
            }
            HeartRatePacket::Report(report) => {
                self.heart_rate_service = Some(report.service);
                if report.is_locked() {
                    state.heart_rate = HeartRate::Streaming {
                        bpm: report.bpm,
                        confidence: report.confidence,
                        side: report.side,
                    };
                } else if let HeartRate::Streaming { bpm, side, .. } = state.heart_rate {
                    state.heart_rate = HeartRate::Streaming {
                        bpm,
                        confidence: report.confidence,
                        side,
                    };
                } else {
                    state.heart_rate = HeartRate::Measuring {
                        confidence: report.confidence,
                    };
                }
                Vec::new()
            }
        }
    }

    /// Takes every report a passed hold held back, so the state ends on the pods' last report.
    pub(super) fn release_held(&mut self, state: &mut State, now: Duration) {
        let settings = &mut self.channel_settings;
        for setting in settings.release(now) {
            settings.show(state, setting);
        }
    }
}

/// Tracks unheld control reports for this channel: `04 00 04 00 09 00 34 01 00 00 00` means Off is already unlocked.
fn apply_unheld(settings: &mut super::commands::ChannelSettings, control: ControlCommand) {
    // A held identifier with a value out of range lands here and changes nothing.
    if control.id == ControlId::ALLOW_OFF_OPTION
        && let Some(offered) = control.state()
    {
        settings.off_option_enabled = offered;
    }
}
