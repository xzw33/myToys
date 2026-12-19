use mytoys_lib::modules::picker::capture::Snapshot;
use mytoys_lib::modules::picker::config as picker_config;
use std::fs;
use std::path::Path;

fn make_snapshot() -> Snapshot {
    let width = 2u32;
    let height = 2u32;
    // 4 像素：红、绿、蓝、白
    let pixels = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    Snapshot { origin_x: -100, origin_y: -50, width, height, pixels }
}

#[test]
fn snapshot_pixel_lookup_handles_negative_origin_and_bounds() {
    let snap = make_snapshot();
    assert_eq!(snap.pixel_at(-100, -50), Some((255, 0, 0)));
    assert_eq!(snap.pixel_at(-99, -50), Some((0, 255, 0)));
    assert_eq!(snap.pixel_at(-100, -49), Some((0, 0, 255)));
    assert_eq!(snap.pixel_at(-99, -49), Some((255, 255, 255)));
    assert_eq!(snap.pixel_at(-101, -50), None);
    assert_eq!(snap.pixel_at(-98, -50), None);
    assert_eq!(snap.pixel_at(-100, -48), None);
    assert_eq!(snap.pixel_at(0, 0), None);
}

#[test]
fn picker_config_defaults_corrupt_and_legacy_hotkey_cleaned() {
    let dir = tempfile::tempdir().unwrap();
    let loaded = picker_config::load(dir.path());
    assert!(loaded.reset_notice.is_none());
    assert_eq!(loaded.config.settings.copy_format, "hex");
    assert!(loaded.config.settings.hex_upper_case);
    assert_eq!(loaded.config.settings.magnifier_cells, 11);
    assert!(picker_config::config_file(dir.path()).exists());

    // 旧版本保存的 hotkey 字段读取时应被清理，不再回写
    let legacy = r#"{"version":1,"settings":{"hotkey":"Super+Shift+KeyC","copyFormat":"rgb","hexUpperCase":false,"magnifierCells":9}}"#;
    fs::write(picker_config::config_file(dir.path()), legacy).unwrap();
    let from_legacy = picker_config::load(dir.path());
    assert!(from_legacy.reset_notice.is_none());
    assert_eq!(from_legacy.config.settings.copy_format, "rgb");
    assert_eq!(from_legacy.config.settings.magnifier_cells, 9);
    assert!(!from_legacy.config.settings.extra.contains_key("hotkey"));
    picker_config::save(dir.path(), &from_legacy.config).unwrap();
    let saved_text = fs::read_to_string(picker_config::config_file(dir.path())).unwrap();
    assert!(!saved_text.contains("hotkey"));

    // 保存并重新读取
    let mut cfg = loaded.config.clone();
    cfg.settings.copy_format = "hsl".into();
    cfg.settings.magnifier_cells = 15;
    picker_config::save(dir.path(), &cfg).unwrap();
    let again = picker_config::load(dir.path());
    assert_eq!(again.config.settings.copy_format, "hsl");
    assert_eq!(again.config.settings.magnifier_cells, 15);

    // 损坏只重置 picker 模块
    fs::write(picker_config::config_file(dir.path()), "{ broken").unwrap();
    let reset = picker_config::load(dir.path());
    let notice = reset.reset_notice.expect("应提示重置");
    assert_eq!(notice.reason, "parseFailed");
    assert!(Path::new(&notice.backup_path).exists());
    assert_eq!(reset.config.settings.copy_format, "hex");
}

#[test]
fn png_encoding_produces_valid_signature() {
    let snap = make_snapshot();
    let png = mytoys_lib::modules::picker::capture::encode_png(&snap).unwrap();
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
    assert!(png.len() > 20);
}

#[test]
#[ignore = "需要交互式 Windows 桌面"]
fn screen_capture_smoke() {
    let snap = mytoys_lib::modules::picker::capture::capture_virtual_screen().unwrap();
    assert!(snap.width > 0 && snap.height > 0);
    assert_eq!(snap.pixels.len(), (snap.width as usize) * (snap.height as usize) * 4);
    // 第一像素 alpha 应为 255
    assert_eq!(snap.pixels[3], 255);
    let png = mytoys_lib::modules::picker::capture::encode_png(&snap).unwrap();
    assert!(png.len() > 200);
}
