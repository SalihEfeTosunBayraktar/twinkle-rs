use super::*;

fn sample_targets() -> Vec<DisplayTargetInfo> {
    vec![
        DisplayTargetInfo {
            normalized_id: r"DISPLAY\BOE0B9E\5&C450223&1&UID4353".to_string(),
            raw_device_path:
                r"\\?\DISPLAY#BOE0B9E#5&c450223&1&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
                    .to_string(),
            friendly_name: "BOE0B9E".to_string(),
            gdi_device_name: r"\\.\DISPLAY1".to_string(),
            is_internal: true,
        },
        DisplayTargetInfo {
            normalized_id: r"DISPLAY\HKC2507\5&C450223&1&UID4354".to_string(),
            raw_device_path:
                r"\\?\DISPLAY#HKC2507#5&c450223&1&UID4354#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
                    .to_string(),
            friendly_name: "H25T7".to_string(),
            gdi_device_name: r"\\.\DISPLAY2".to_string(),
            is_internal: false,
        },
    ]
}

#[test]
fn merges_wmi_and_ddc_without_duplicates_and_uses_friendly_names() {
    let targets = sample_targets();
    let wmi = vec![WmiBrightnessSample {
        instance_name: r"DISPLAY\BOE0B9E\5&c450223&1&UID4353_0".to_string(),
        normalized_id: r"DISPLAY\BOE0B9E\5&C450223&1&UID4353".to_string(),
        brightness: 70,
    }];
    let ddc = vec![
        DdcMonitorSample {
            gdi_device_name: r"\\.\DISPLAY1".to_string(),
            description: "Duplicate Internal".to_string(),
            brightness: 50,
            contrast: None,
        },
        DdcMonitorSample {
            gdi_device_name: r"\\.\DISPLAY2".to_string(),
            description: "Generic PnP Monitor".to_string(),
            brightness: 85,
            contrast: Some(50),
        },
    ];

    let merged = merge_discovered_monitors(&targets, &wmi, None, &ddc);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].info.backend, MonitorBackend::Wmi);
    assert_eq!(merged[0].info.brightness.value(), 70);
    assert_eq!(merged[0].info.contrast, None);
    assert_eq!(merged[1].info.backend, MonitorBackend::DdcCi);
    assert_eq!(merged[1].info.name, "H25T7");
    assert_eq!(merged[1].info.brightness.value(), 85);
    assert_eq!(merged[1].info.contrast.map(BrightnessLevel::value), Some(50));
}

#[test]
fn preserves_unmatched_wmi_instance_instead_of_dropping_it() {
    let wmi = vec![WmiBrightnessSample {
        instance_name: r"DISPLAY\BOE0B9E\5&c450223&1&UID4353_0".to_string(),
        normalized_id: r"DISPLAY\BOE0B9E\5&C450223&1&UID4353".to_string(),
        brightness: 60,
    }];
    let merged = merge_discovered_monitors(&[], &wmi, None, &[]);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].info.name, "BOE0B9E");
    assert_eq!(merged[0].info.brightness.value(), 60);
}

#[test]
fn uses_lcd_ioctl_fallback_when_wmi_is_empty() {
    let targets = sample_targets();
    let merged = merge_discovered_monitors(&targets, &[], Some(45), &[]);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].route, MonitorRoute::LcdIoctl);
    assert_eq!(merged[0].info.brightness.value(), 45);
}
