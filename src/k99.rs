//! MCHOSE K99 V3 2.4G, GLW configuration interface.
use crate::device::{Kind, Observation, State};
use hidapi::{HidApi, HidDevice};
use std::time::{Duration, Instant};

pub fn scan(api: &HidApi) -> Option<Observation> {
    let info = api.device_list().find(|i| {
        (i.vendor_id(), i.product_id(), i.usage_page(), i.usage()) == (0x3837, 0x3033, 1, 0)
            && i.product_string() == Some("MCHOSE K99 V3 2.4G")
    })?;
    let state = match info.open_device(api).and_then(|dev| read(&dev)) {
        Ok(Some(raw)) => {
            let percent = raw & 127;
            let charging = raw & 128 != 0;
            crate::diag::event("k99", format!("{percent}% charging={charging}"));
            State::Battery { percent, charging }
        }
        result => {
            crate::diag::event("k99", format!("no battery reply: {result:?}"));
            State::Unreachable
        }
    };
    Some(Observation {
        id: "mchose:3033:k99v3".into(),
        name: Some("MCHOSE K99 V3".into()),
        kind: Some(Kind::Keyboard),
        state,
    })
}

fn read(dev: &HidDevice) -> hidapi::HidResult<Option<u8>> {
    // Unnumbered HID report. Read the first 56 bytes of profile 0 (command 5).
    let mut request = [0; 65];
    request[..9].copy_from_slice(&[0, 0x55, 5, 0, 56, 56, 0, 0, 0]);
    dev.write(&request)?;
    let end = Instant::now() + Duration::from_millis(400);
    let mut buf = [0; 64];
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        let n = dev.read_timeout(&mut buf, left.as_millis() as i32)?;
        if n == 0 { break; }
        if n == 64 && buf[..2] == [0xaa, 5] && buf[4..7] == [56, 0, 0] {
            // Payload byte 32 packs charge status in bit 7.
            return Ok((buf[40] & 127 <= 100).then_some(buf[40]));
        }
    }
    Ok(None)
}
