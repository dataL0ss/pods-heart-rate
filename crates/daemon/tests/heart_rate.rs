//! End-to-end AirPods Pro 3 heart-rate monitoring through the built daemon binary.

// Inside cfg(test) so the lint table lets helpers unwrap, as it lets the tests themselves.
#[cfg(test)]
#[expect(
    dead_code,
    reason = "each suite uses part of the shared support, so the rest goes unused here"
)]
mod support;

#[cfg(test)]
mod tests {
    use pods_fake::Profile;
    use pods_proto::heart_rate::{HEART_RATE_OFF, HEART_RATE_ON, HeartRateService};
    use pods_samples::Placed;

    use super::support::rig::{Device, Rig};
    use super::support::settings::wait_settings;
    use super::support::wait_for;

    const PRO3_MODEL_NUMBER: &str = "A3064";
    const PRO2_MODEL_NUMBER: &str = "A3048";

    // Sample input: clean ACK for RTBuddy service 0x14.
    const ACK_V2: [u8; 21] = [
        0x04, 0x00, 0x04, 0x00, 0x17, 0x00, 0x00, 0x00, 0x10, 0x00, 0x09, 0x00, 0x08, 0x9b, 0x26,
        0x10, 0x01, 0x4a, 0x02, 0x08, 0x14,
    ];

    // Sample input: warmup report (flags != 0x00001000) carrying transient BPM 169.
    const WARMUP_V2: [u8; 41] = [
        0x04, 0x00, 0x04, 0x00, 0x17, 0x00, 0x00, 0x00, 0x10, 0x00, 0x1d, 0x00, 0x08, 0x9b, 0x49,
        0x10, 0x01, 0x3a, 0x16, 0x08, 0x14, 0x1a, 0x12, 0x01, 0xa9, 0x14, 0x00, 0x00, 0x02, 0x10,
        0xc5, 0x2e, 0xd1, 0xbb, 0x19, 0x00, 0x00, 0x01, 0x10, 0x82, 0x81,
    ];

    // Sample input: locked report (flags == 0x00001000) carrying 72 BPM on the right bud.
    const LOCKED_V2: [u8; 41] = [
        0x04, 0x00, 0x04, 0x00, 0x17, 0x00, 0x00, 0x00, 0x10, 0x00, 0x1d, 0x00, 0x08, 0x92, 0x64,
        0x10, 0x01, 0x3a, 0x16, 0x08, 0x14, 0x1a, 0x12, 0x01, 0x48, 0xee, 0x32, 0x00, 0x02, 0x40,
        0xba, 0x68, 0x75, 0xc7, 0x19, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00,
    ];

    fn up_with_model(model_number: &str, primary: Placed, secondary: Placed) -> (Rig, Device) {
        let mut rig = Rig::new();
        let profile = Profile {
            model_number: model_number.to_owned(),
            primary,
            secondary,
            ..Profile::default()
        };
        let device = rig.add_pods(profile);
        rig.start();
        rig.link_up(&device);
        rig.wait_filled();
        (rig, device)
    }

    #[test]
    fn pro3_streams_heart_rate_filters_warmup_and_stops_when_removed() {
        let (rig, device) = up_with_model(PRO3_MODEL_NUMBER, Placed::InEar, Placed::InEar);

        let status = rig.cli_status();
        assert_eq!(status["supports_heart_rate"], true, "{status}");
        assert_eq!(status["heart_rate_enabled"], false, "{status}");
        assert_eq!(status["heart_rate_state"], "off", "{status}");
        assert_eq!(status["heart_rate_auto_off"], "5m", "{status}");

        let output = rig.client(&["set", "heart_rate", "true"]);
        assert!(output.status.success(), "{output:?}");
        rig.wait_status("heart_rate starting", |current| {
            current["heart_rate_enabled"] == true && current["heart_rate_state"] == "starting"
        });
        wait_for("start frames heard by fake pods", || {
            let heard = device.pods.heard();
            let has_on = heard.iter().any(|frame| frame.sdu == HEART_RATE_ON);
            let has_start = heard
                .iter()
                .any(|frame| frame.sdu == HeartRateService::V2.start_packet());
            (has_on && has_start).then_some(())
        });

        device.pods.send(&ACK_V2);
        rig.wait_status("heart_rate measuring", |current| {
            current["heart_rate_state"] == "measuring" && current["heart_rate_bpm"] == 0
        });

        // Warmup frame updates confidence without leaking an unlocked BPM reading.
        device.pods.send(&WARMUP_V2);
        rig.wait_status("warmup confidence without bpm", |current| {
            current["heart_rate_state"] == "measuring"
                && current["heart_rate_confidence"] == 0x14
                && current["heart_rate_bpm"] == 0
        });

        // Locked frame transitions to streaming with live BPM and side.
        device.pods.send(&LOCKED_V2);
        rig.wait_status("locked streaming bpm", |current| {
            current["heart_rate_state"] == "streaming"
                && current["heart_rate_bpm"] == 72
                && current["heart_rate_side"] == "right"
        });

        // Removing both buds stops the sensor and writes STOP + HEART_RATE_OFF.
        device.pods.set_ear(Placed::OutOfEar, Placed::OutOfEar);
        rig.wait_status("stopped as not_worn", |current| {
            current["heart_rate_enabled"] == false
                && current["heart_rate_state"] == "not_worn"
                && current["heart_rate_bpm"] == 0
        });
        wait_for("stop frames heard by fake pods", || {
            let heard = device.pods.heard();
            let has_stop = heard
                .iter()
                .any(|frame| frame.sdu == HeartRateService::V2.stop_packet());
            let has_off = heard.iter().any(|frame| frame.sdu == HEART_RATE_OFF);
            (has_stop && has_off).then_some(())
        });

        // Re-enabling while not worn is refused.
        let refused = rig.client(&["set", "heart_rate", "true"]);
        assert_eq!(refused.status.code(), Some(1), "{refused:?}");
        rig.finish();
    }

    #[test]
    fn non_pro3_refuses_heart_rate_as_not_supported() {
        let (rig, _device) = up_with_model(PRO2_MODEL_NUMBER, Placed::InEar, Placed::InEar);
        let status = rig.cli_status();
        assert_eq!(status["supports_heart_rate"], false, "{status}");

        let output = rig.client(&["set", "heart_rate", "true"]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        rig.finish();
    }

    #[test]
    fn heart_rate_auto_off_persists_and_rejects_bad_values() {
        let mut rig = Rig::new();
        rig.start();

        let bad = rig.client(&["set", "heart_rate_auto_off", "10m"]);
        assert_eq!(bad.status.code(), Some(1), "{bad:?}");
        let stderr = String::from_utf8(bad.stderr).unwrap();
        assert!(stderr.contains("off, 2m, 5m, 15m, 30m"), "{stderr}");

        let ok = rig.client(&["set", "heart_rate_auto_off", "15m"]);
        assert!(ok.status.success(), "{ok:?}");
        let saved = wait_settings(rig.session(), "heart_rate_auto_off", "15m");
        assert_eq!(saved["heart_rate_auto_off"], "15m");
        assert_eq!(rig.cli_status()["heart_rate_auto_off"], "15m");

        rig.finish();
    }
}
