use mytoys_lib::modules::paste::config as paste_config;
use mytoys_lib::modules::paste::model::{
    ClipboardSnapshot, SavedHistoryFile, SavedHistoryItem, SAVED_HISTORY_VERSION,
};
use std::fs;
use std::path::Path;

#[test]
fn legacy_paste_config_cleans_hotkey_and_ai_fields() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("modules")).unwrap();
    let legacy = r#"{
        "version": 1,
        "settings": {
            "hotkey": "Super+Shift+KeyV",
            "autoPaste": false,
            "jsonMode": "minify",
            "trimTrailingSpaces": true,
            "stripZeroWidth": true,
            "ai": { "enabled": true, "baseUrl": "https://api.openai.com/v1", "model": "x", "timeoutMs": 20000 }
        }
    }"#;
    fs::write(paste_config::config_file(dir.path()), legacy).unwrap();
    let loaded = paste_config::load(dir.path());
    assert!(loaded.reset_notice.is_none());
    assert!(!loaded.config.settings.extra.contains_key("hotkey"));
    assert!(!loaded.config.settings.extra.contains_key("ai"));
    assert!(!loaded.config.settings.auto_paste);
    assert_eq!(loaded.config.settings.json_mode, "minify");

    paste_config::save(dir.path(), &loaded.config).unwrap();
    let saved = fs::read_to_string(paste_config::config_file(dir.path())).unwrap();
    assert!(!saved.contains("hotkey"));
    assert!(!saved.contains("\"ai\""));
}

#[test]
fn saved_history_roundtrip_and_corrupt_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let empty = paste_config::load_saved(dir.path());
    assert!(empty.reset_notice.is_none());
    assert!(empty.config.items.is_empty());
    assert!(paste_config::saved_history_file(dir.path()).exists());

    let file = SavedHistoryFile {
        version: SAVED_HISTORY_VERSION,
        items: vec![SavedHistoryItem {
            id: "h_1".into(),
            snapshot: ClipboardSnapshot {
                text: Some("长期保存的内容".into()),
                html: Some("<p>长期保存的内容</p>".into()),
                has_image: false,
                too_large: false,
            },
            created_at: 1000,
            saved_at: 2000,
        }],
    };
    paste_config::save_saved(dir.path(), &file).unwrap();
    let again = paste_config::load_saved(dir.path());
    assert_eq!(again.config.items.len(), 1);
    let item = &again.config.items[0];
    assert_eq!(item.id, "h_1");
    assert_eq!(item.saved_at, 2000);
    assert_eq!(item.snapshot.text.as_deref(), Some("长期保存的内容"));
    assert_eq!(item.snapshot.html.as_deref(), Some("<p>长期保存的内容</p>"));

    // 损坏的已保存记录文件只重置该文件，并保留备份
    fs::write(paste_config::saved_history_file(dir.path()), "{ broken").unwrap();
    let reset = paste_config::load_saved(dir.path());
    let notice = reset.reset_notice.expect("应提示重置");
    assert_eq!(notice.reason, "parseFailed");
    assert!(Path::new(&notice.backup_path).exists());
    assert!(reset.config.items.is_empty());
}

#[test]
fn saved_history_filters_invalid_items() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("modules")).unwrap();
    let json = r#"{
        "version": 1,
        "items": [
            { "id": "ok", "snapshot": { "text": "hello" }, "createdAt": 1, "savedAt": 2 },
            { "id": "", "snapshot": { "text": "no id" }, "createdAt": 1, "savedAt": 2 },
            { "id": "empty", "snapshot": {}, "createdAt": 1, "savedAt": 2 },
            { "id": "large", "snapshot": { "text": "x", "tooLarge": true }, "createdAt": 1, "savedAt": 2 }
        ]
    }"#;
    fs::write(paste_config::saved_history_file(dir.path()), json).unwrap();
    let loaded = paste_config::load_saved(dir.path());
    assert_eq!(loaded.config.items.len(), 1);
    assert_eq!(loaded.config.items[0].id, "ok");
}
