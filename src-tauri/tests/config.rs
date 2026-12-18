use std::fs;
use std::path::Path;
use workbench_lib::core::{config, ops, validate};
use workbench_lib::model::*;

fn make_action(id: &str, action_type: &str) -> WorkspaceAction {
    WorkspaceAction {
        id: id.into(),
        name: format!("动作 {id}"),
        action_type: action_type.into(),
        enabled: true,
        note: None,
        exe_path: None,
        args: None,
        working_dir: None,
        run_as_admin: None,
        window_state: None,
        process_name: None,
        target: Some("https://example.com".into()),
        script_content: None,
        script_timeout_ms: None,
        delay_before_ms: 0,
        single_instance: "focus".into(),
        extra: Default::default(),
    }
}

fn make_workspace(id: &str, name: &str, action_ids: &[&str]) -> Workspace {
    let now = 1_700_000_000_000i64;
    Workspace {
        id: id.into(),
        name: name.into(),
        icon: Some("💻".into()),
        color: None,
        hotkey: Some("Ctrl+Alt+Digit1".into()),
        actions: action_ids.iter().map(|a| make_action(a, "url")).collect(),
        created_at: now,
        updated_at: now,
        extra: Default::default(),
    }
}

fn write_config(dir: &Path, config: &AppConfig) {
    fs::create_dir_all(dir).unwrap();
    fs::write(config::config_file(dir), serde_json::to_string_pretty(config).unwrap()).unwrap();
}

#[test]
fn first_run_writes_default_config() {
    let dir = tempfile::tempdir().unwrap();
    let loaded = config::load(dir.path());
    assert!(loaded.reset_notice.is_none());
    assert_eq!(loaded.config.version, CONFIG_VERSION);
    assert!(loaded.config.workspaces.is_empty());
    assert!(loaded.config.settings.close_to_tray);
    assert_eq!(loaded.config.settings.log_retention_days, 14);
    let file = config::config_file(dir.path());
    assert!(file.exists());
    let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(value["version"], 1);
    assert_eq!(value["workspaces"].as_array().unwrap().len(), 0);
}

#[test]
fn settings_missing_fields_use_defaults() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        config::config_file(dir.path()),
        r#"{ "version": 1, "settings": { "closeToTray": false }, "workspaces": [] }"#,
    )
    .unwrap();
    let loaded = config::load(dir.path());
    assert!(loaded.reset_notice.is_none());
    assert!(!loaded.config.settings.close_to_tray);
    assert!(loaded.config.settings.continue_on_error);
    assert_eq!(loaded.config.settings.theme, "auto");
}

#[test]
fn unknown_fields_roundtrip_is_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let raw = r#"{
      "version": 1,
      "settings": { "closeToTray": false, "futureSetting": true },
      "workspaces": [{
        "id": "ws_aaaaaaaaaa", "name": "编码", "hotkey": "Ctrl+Alt+Digit1",
        "createdAt": 1766000000000, "updatedAt": 1766000000000,
        "windowLayout": { "slots": [1, 2] },
        "actions": [{
          "id": "a_bbbbbbbbbb", "name": "docs", "type": "url", "enabled": true,
          "target": "https://example.com", "healthCheck": { "port": 8080 }
        }]
      }]
    }"#;
    fs::write(config::config_file(dir.path()), raw).unwrap();
    let loaded = config::load(dir.path());
    assert!(loaded.reset_notice.is_none());
    let cfg = loaded.config;
    assert_eq!(cfg.workspaces[0].extra["windowLayout"]["slots"][0], 1);
    assert_eq!(cfg.workspaces[0].actions[0].extra["healthCheck"]["port"], 8080);
    assert_eq!(cfg.settings.extra["futureSetting"], serde_json::json!(true));

    config::save(dir.path(), &cfg).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(config::config_file(dir.path())).unwrap()).unwrap();
    assert_eq!(saved["workspaces"][0]["windowLayout"]["slots"][0], 1);
    assert_eq!(saved["workspaces"][0]["actions"][0]["healthCheck"]["port"], 8080);
    assert_eq!(saved["settings"]["futureSetting"], true);
}

#[test]
fn corrupt_json_is_backed_up_and_reset() {
    let dir = tempfile::tempdir().unwrap();
    let original = "{ this is not valid json";
    fs::write(config::config_file(dir.path()), original).unwrap();
    let loaded = config::load(dir.path());
    let notice = loaded.reset_notice.expect("应有重置提示");
    assert_eq!(notice.reason, "parseFailed");
    let backup = Path::new(&notice.backup_path);
    assert!(backup.exists());
    assert!(backup.file_name().unwrap().to_string_lossy().starts_with("config.corrupt."));
    assert_eq!(fs::read_to_string(backup).unwrap(), original);
    assert!(loaded.config.workspaces.is_empty());
    // 新的默认配置已写入
    let now_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(config::config_file(dir.path())).unwrap()).unwrap();
    assert_eq!(now_value["version"], 1);
}

#[test]
fn structural_invalid_config_is_reset() {
    // 重复动作 id（跨工作区也要求全局唯一）
    let dir = tempfile::tempdir().unwrap();
    let mut bad = AppConfig::default();
    bad.workspaces.push(make_workspace("ws_1", "A", &["a_dup"]));
    bad.workspaces.push(make_workspace("ws_2", "B", &["a_dup"]));
    write_config(dir.path(), &bad);
    let loaded = config::load(dir.path());
    let notice = loaded.reset_notice.expect("应重置");
    assert_eq!(notice.reason, "parseFailed");
    assert!(Path::new(&notice.backup_path).exists());
    assert!(loaded.config.workspaces.is_empty());

    // 空工作区 id
    let dir2 = tempfile::tempdir().unwrap();
    let mut bad2 = AppConfig::default();
    bad2.workspaces.push(make_workspace("", "A", &["a_1"]));
    write_config(dir2.path(), &bad2);
    let loaded2 = config::load(dir2.path());
    assert_eq!(loaded2.reset_notice.unwrap().reason, "parseFailed");

    // 重复工作区 id
    let dir3 = tempfile::tempdir().unwrap();
    let mut bad3 = AppConfig::default();
    bad3.workspaces.push(make_workspace("ws_same", "A", &["a_1"]));
    bad3.workspaces.push(make_workspace("ws_same", "B", &["a_2"]));
    write_config(dir3.path(), &bad3);
    assert_eq!(config::load(dir3.path()).reset_notice.unwrap().reason, "parseFailed");
}

#[test]
fn newer_version_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let original = r#"{ "version": 99, "workspaces": [], "settings": {}, "marker": "keep-me" }"#;
    fs::write(config::config_file(dir.path()), original).unwrap();
    let loaded = config::load(dir.path());
    let notice = loaded.reset_notice.expect("应提示版本过新");
    assert_eq!(notice.reason, "newerVersion");
    let backup = Path::new(&notice.backup_path);
    assert!(backup.exists());
    assert!(backup.file_name().unwrap().to_string_lossy().starts_with("config.newer-version."));
    assert_eq!(fs::read_to_string(backup).unwrap(), original);
    assert_eq!(loaded.config.version, CONFIG_VERSION);
    assert!(loaded.config.workspaces.is_empty());
    // 原配置内容未被覆盖，只是改名保存
    let now_text = fs::read_to_string(config::config_file(dir.path())).unwrap();
    assert!(!now_text.contains("keep-me"));
}

#[test]
fn write_failure_keeps_old_file_intact() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = AppConfig::default();
    cfg.workspaces.push(make_workspace("ws_1", "原始版本", &["a_1"]));
    config::save(dir.path(), &cfg).unwrap();
    let before = fs::read_to_string(config::config_file(dir.path())).unwrap();

    // 在 tmp 路径放一个目录，强制写入失败
    let tmp_path = dir.path().join("config.json.tmp");
    fs::create_dir(&tmp_path).unwrap();
    let mut modified = cfg.clone();
    modified.workspaces[0].name = "修改后不应落盘".into();
    let err = config::save(dir.path(), &modified).unwrap_err();
    assert_eq!(err.code, "CONFIG_WRITE_FAILED");
    let after = fs::read_to_string(config::config_file(dir.path())).unwrap();
    assert_eq!(before, after);

    fs::remove_dir(&tmp_path).unwrap();
    config::save(dir.path(), &modified).unwrap();
    let reloaded = config::load(dir.path());
    assert_eq!(reloaded.config.workspaces[0].name, "修改后不应落盘");
}

#[test]
fn backup_preserves_previous_version() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = AppConfig::default();
    cfg.workspaces.push(make_workspace("ws_1", "v1", &["a_1"]));
    assert!(config::save(dir.path(), &cfg).unwrap().is_none());
    cfg.workspaces[0].name = "v2".into();
    let backup = config::save(dir.path(), &cfg).unwrap().expect("应有备份");
    assert!(backup.exists());
    let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(&backup).unwrap()).unwrap();
    assert_eq!(value["workspaces"][0]["name"], "v1");
    assert_eq!(config::load(dir.path()).config.workspaces[0].name, "v2");
}

#[test]
fn backup_retention_keeps_latest_10() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = AppConfig::default();
    cfg.workspaces.push(make_workspace("ws_1", "v1", &["a_1"]));
    config::save(dir.path(), &cfg).unwrap();
    for i in 2..=12 {
        cfg.workspaces[0].name = format!("v{i}");
        config::save(dir.path(), &cfg).unwrap();
    }
    let bdir = config::backup_dir(dir.path());
    let mut names: Vec<String> = fs::read_dir(&bdir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(names.len(), 10, "备份应只保留最近 10 份: {names:?}");
    names.sort();
    let mut versions: Vec<String> = names
        .iter()
        .map(|n| {
            let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(bdir.join(n)).unwrap()).unwrap();
            v["workspaces"][0]["name"].as_str().unwrap().to_string()
        })
        .collect();
    versions.sort_by_key(|s| s.trim_start_matches('v').parse::<u32>().unwrap_or(0));
    // 写入 v12 之后，保留的备份对应 v2..v11
    let expected: Vec<String> = (2..=11).map(|i| format!("v{i}")).collect();
    assert_eq!(versions, expected);
}

#[test]
fn reorder_actions_validates_permutation() {
    let mut ws = make_workspace("ws_1", "w", &["a_1", "a_2", "a_3"]);
    ops::reorder_actions(&mut ws, &["a_3".into(), "a_1".into(), "a_2".into()]).unwrap();
    let order: Vec<&str> = ws.actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(order, vec!["a_3", "a_1", "a_2"]);

    // 缺失
    let err = ops::reorder_actions(&mut ws, &["a_3".into(), "a_1".into()]).unwrap_err();
    assert_eq!(err.code, "INVALID_ARGUMENT");
    // 未知 id
    let err = ops::reorder_actions(&mut ws, &["a_3".into(), "a_1".into(), "a_x".into()]).unwrap_err();
    assert_eq!(err.code, "INVALID_ARGUMENT");
    // 重复 id
    let err = ops::reorder_actions(&mut ws, &["a_3".into(), "a_1".into(), "a_1".into()]).unwrap_err();
    assert_eq!(err.code, "INVALID_ARGUMENT");
    // 失败时顺序保持不变
    let order: Vec<&str> = ws.actions.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(order, vec!["a_3", "a_1", "a_2"]);
}

#[test]
fn duplicate_workspace_regenerates_ids_and_clears_hotkey() {
    let mut cfg = AppConfig::default();
    cfg.workspaces.push(make_workspace("ws_src", "编码", &["a_1", "a_2"]));
    cfg.workspaces.push(make_workspace("ws_other", "其他", &["a_3"]));

    let dup = ops::duplicate_workspace(&mut cfg, "ws_src", 5000).unwrap();
    assert!(dup.id.starts_with("ws_"));
    assert_ne!(dup.id, "ws_src");
    assert_eq!(dup.name, "编码 副本");
    assert_eq!(dup.hotkey, None);
    assert_eq!(dup.created_at, 5000);
    assert_eq!(dup.updated_at, 5000);
    assert_eq!(dup.actions.len(), 2);
    assert!(dup.actions.iter().all(|a| a.id != "a_1" && a.id != "a_2" && a.id != "a_3"));
    assert_ne!(dup.actions[0].id, dup.actions[1].id);
    assert_eq!(dup.actions[0].name, "动作 a_1");
    // 插入在源工作区之后
    let ids: Vec<&str> = cfg.workspaces.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, vec!["ws_src", dup.id.as_str(), "ws_other"]);

    // 再次复制名称追加序号
    let dup2 = ops::duplicate_workspace(&mut cfg, "ws_src", 6000).unwrap();
    assert_eq!(dup2.name, "编码 副本 2");
    assert_ne!(dup2.id, dup.id);

    let err = ops::duplicate_workspace(&mut cfg, "ws_missing", 7000).unwrap_err();
    assert_eq!(err.code, "WORKSPACE_NOT_FOUND");
}

#[test]
fn validate_action_static_rules() {
    // url 必须是 http/https
    let mut a = make_action("a_1", "url");
    a.target = Some("ftp://example.com".into());
    let r = validate::validate_action(&a);
    assert!(!r.ok);
    assert_eq!(r.code.as_deref(), Some("INVALID_ARGUMENT"));
    a.target = Some("https://example.com/docs".into());
    assert!(validate::validate_action(&a).ok);

    // 未知类型
    let u = make_action("a_2", "mystery");
    let r = validate::validate_action(&u);
    assert!(!r.ok);
    assert_eq!(r.code.as_deref(), Some("UNKNOWN_TYPE"));

    // 脚本为空
    let mut s = make_action("a_3", "script");
    s.script_content = Some("   ".into());
    assert_eq!(validate::validate_action(&s).code.as_deref(), Some("INVALID_ARGUMENT"));
    s.script_content = Some("echo hi".into());
    assert!(validate::validate_action(&s).ok);

    // app 相对路径需要绝对路径
    let mut app = make_action("a_4", "app");
    app.exe_path = Some("notepad.exe".into());
    let r = validate::validate_action(&app);
    assert!(!r.ok);
    assert_eq!(r.code.as_deref(), Some("INVALID_ARGUMENT"));
    assert!(r.message.unwrap().contains("绝对路径"));

    // app 不存在的绝对路径
    app.exe_path = Some("C:\\definitely-not-exists-xyz\\app.exe".into());
    assert_eq!(validate::validate_action(&app).code.as_deref(), Some("EXE_NOT_FOUND"));

    // app 存在的文件 + 非法 singleInstance 提示
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("demo.exe");
    fs::write(&exe, "x").unwrap();
    app.exe_path = Some(exe.to_string_lossy().to_string());
    app.single_instance = "bogus".into();
    let r = validate::validate_action(&app);
    assert!(!r.ok);
    assert_eq!(r.code.as_deref(), Some("INVALID_ARGUMENT"));
    app.single_instance = "new".into();
    assert!(validate::validate_action(&app).ok);

    // folder 不存在
    let mut f = make_action("a_5", "folder");
    f.target = Some("C:\\definitely-not-exists-dir-xyz".into());
    assert_eq!(validate::validate_action(&f).code.as_deref(), Some("TARGET_NOT_FOUND"));
    f.target = Some(dir.path().to_string_lossy().to_string());
    assert!(validate::validate_action(&f).ok);
}
