use mytoys_lib::app::config as app_config;
use mytoys_lib::app::model::{AppConfig, APP_CONFIG_VERSION};
use mytoys_lib::modules::workbench::model::*;
use mytoys_lib::modules::workbench::{config as wb_config, ops, validate};
use std::fs;
use std::path::Path;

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

fn write_text(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn write_wb_config(dir: &Path, config: &WorkbenchConfig) {
    write_text(
        &wb_config::config_file(dir),
        &serde_json::to_string_pretty(config).unwrap(),
    );
}

fn backup_files_starting(dir: &Path, prefix: &str) -> Vec<String> {
    let bdir = app_config::backup_dir(dir);
    let Ok(entries) = fs::read_dir(&bdir) else { return vec![] };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with(prefix) && n.ends_with(".json"))
        .collect();
    names.sort();
    names
}

#[test]
fn first_run_writes_default_configs() {
    let dir = tempfile::tempdir().unwrap();

    let app = app_config::load(dir.path());
    assert!(app.reset_notice.is_none());
    assert_eq!(app.config.version, APP_CONFIG_VERSION);
    assert!(app.config.last_module.is_none());
    assert!(app.config.settings.close_to_tray);
    assert_eq!(app.config.settings.log_retention_days, 14);
    assert!(app.config.settings.auto_check_update);

    let app_file = app_config::config_file(dir.path());
    assert!(app_file.exists());
    let app_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&app_file).unwrap()).unwrap();
    assert_eq!(app_value["version"], 1);
    assert!(app_value.get("workspaces").is_none());
    assert_eq!(app_value["settings"]["closeToTray"], true);

    let wb = wb_config::load(dir.path());
    assert!(wb.reset_notice.is_none());
    assert_eq!(wb.config.version, WORKBENCH_CONFIG_VERSION);
    assert!(wb.config.workspaces.is_empty());
    assert!(wb.config.settings.continue_on_error);
    assert!(!wb.config.settings.show_window_on_hotkey);
    assert!(wb.config.settings.last_workspace_id.is_none());

    let wb_file = wb_config::config_file(dir.path());
    assert!(wb_file.exists());
    assert_eq!(wb_file, dir.path().join("modules").join("workbench.json"));
    let wb_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&wb_file).unwrap()).unwrap();
    assert_eq!(wb_value["version"], 1);
    assert_eq!(wb_value["workspaces"].as_array().unwrap().len(), 0);
    assert_eq!(wb_value["settings"]["continueOnError"], true);
}

#[test]
fn settings_missing_fields_use_defaults() {
    let dir = tempfile::tempdir().unwrap();
    write_text(
        &app_config::config_file(dir.path()),
        r#"{ "version": 1, "settings": { "closeToTray": false } }"#,
    );
    let app = app_config::load(dir.path());
    assert!(app.reset_notice.is_none());
    assert!(!app.config.settings.close_to_tray);
    assert_eq!(app.config.settings.theme, "auto");
    assert_eq!(app.config.settings.log_retention_days, 14);
    assert!(!app.config.settings.start_in_tray);
    assert!(app.config.last_module.is_none());

    write_text(
        &wb_config::config_file(dir.path()),
        r#"{ "version": 1, "settings": { "showWindowOnHotkey": true }, "workspaces": [] }"#,
    );
    let wb = wb_config::load(dir.path());
    assert!(wb.reset_notice.is_none());
    assert!(wb.config.settings.continue_on_error);
    assert!(wb.config.settings.show_window_on_hotkey);
    assert!(wb.config.settings.last_workspace_id.is_none());
}

#[test]
fn unknown_fields_roundtrip_is_preserved() {
    let dir = tempfile::tempdir().unwrap();
    write_text(
        &app_config::config_file(dir.path()),
        r#"{
          "version": 1,
          "lastModule": "workbench",
          "settings": { "theme": "dark", "futureSetting": true },
          "topExtra": { "a": 1 }
        }"#,
    );
    let app = app_config::load(dir.path());
    assert!(app.reset_notice.is_none());
    assert_eq!(app.config.settings.extra["futureSetting"], serde_json::json!(true));
    assert_eq!(app.config.extra["topExtra"]["a"], 1);

    app_config::save(dir.path(), &app.config).unwrap();
    let app_saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(app_config::config_file(dir.path())).unwrap()).unwrap();
    assert_eq!(app_saved["settings"]["futureSetting"], true);
    assert_eq!(app_saved["topExtra"]["a"], 1);
    assert_eq!(app_saved["lastModule"], "workbench");

    let raw = r#"{
      "version": 1,
      "settings": { "continueOnError": false, "futureSetting": true },
      "futureTop": { "x": 2 },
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
    write_text(&wb_config::config_file(dir.path()), raw);
    let wb = wb_config::load(dir.path());
    assert!(wb.reset_notice.is_none());
    let cfg = wb.config;
    assert_eq!(cfg.workspaces[0].extra["windowLayout"]["slots"][0], 1);
    assert_eq!(cfg.workspaces[0].actions[0].extra["healthCheck"]["port"], 8080);
    assert_eq!(cfg.settings.extra["futureSetting"], serde_json::json!(true));
    assert_eq!(cfg.extra["futureTop"]["x"], 2);

    wb_config::save(dir.path(), &cfg).unwrap();
    let wb_saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(wb_config::config_file(dir.path())).unwrap()).unwrap();
    assert_eq!(wb_saved["workspaces"][0]["windowLayout"]["slots"][0], 1);
    assert_eq!(wb_saved["workspaces"][0]["actions"][0]["healthCheck"]["port"], 8080);
    assert_eq!(wb_saved["settings"]["futureSetting"], true);
    assert_eq!(wb_saved["futureTop"]["x"], 2);
}

#[test]
fn corrupt_app_config_resets_only_app_not_workbench() {
    let dir = tempfile::tempdir().unwrap();
    // 先保存有效工作台配置与自定义应用设置
    let mut wb = WorkbenchConfig::default();
    wb.workspaces.push(make_workspace("ws_1", "编码", &["a_1"]));
    wb_config::save(dir.path(), &wb).unwrap();
    let mut app = AppConfig::default();
    app.settings.theme = "dark".into();
    app.settings.close_to_tray = false;
    app_config::save(dir.path(), &app).unwrap();

    let original = "{ this is not valid json";
    write_text(&app_config::config_file(dir.path()), original);
    let loaded = app_config::load(dir.path());
    let notice = loaded.reset_notice.expect("应有重置提示");
    assert_eq!(notice.reason, "parseFailed");
    let backup = Path::new(&notice.backup_path);
    assert!(backup.exists());
    assert!(backup.file_name().unwrap().to_string_lossy().starts_with("config.corrupt."));
    assert_eq!(fs::read_to_string(backup).unwrap(), original);
    // 应用配置恢复默认
    assert_eq!(loaded.config.settings.theme, "auto");
    assert!(loaded.config.settings.close_to_tray);

    // 工作台配置完好无损
    let wb_reloaded = wb_config::load(dir.path());
    assert!(wb_reloaded.reset_notice.is_none());
    assert_eq!(wb_reloaded.config.workspaces.len(), 1);
    assert_eq!(wb_reloaded.config.workspaces[0].name, "编码");
}

#[test]
fn corrupt_workbench_config_resets_only_workbench_not_app() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = AppConfig::default();
    app.last_module = Some("workbench".into());
    app.settings.theme = "dark".into();
    app.settings.log_retention_days = 30;
    app_config::save(dir.path(), &app).unwrap();
    let app_before = fs::read_to_string(app_config::config_file(dir.path())).unwrap();

    let original = "{ broken workbench json";
    write_text(&wb_config::config_file(dir.path()), original);
    let loaded = wb_config::load(dir.path());
    let notice = loaded.reset_notice.expect("应有工作台重置提示");
    assert_eq!(notice.reason, "parseFailed");
    let backup = Path::new(&notice.backup_path);
    assert!(backup.exists());
    assert_eq!(backup.parent().unwrap(), dir.path().join("modules").as_path());
    assert!(backup.file_name().unwrap().to_string_lossy().starts_with("workbench.corrupt."));
    assert_eq!(fs::read_to_string(backup).unwrap(), original);
    assert!(loaded.config.workspaces.is_empty());

    // 新默认工作台配置已写入
    let now_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(wb_config::config_file(dir.path())).unwrap()).unwrap();
    assert_eq!(now_value["version"], 1);

    // 应用配置毫发无损
    let app_reloaded = app_config::load(dir.path());
    assert!(app_reloaded.reset_notice.is_none());
    assert_eq!(app_reloaded.config.settings.theme, "dark");
    assert_eq!(app_reloaded.config.settings.log_retention_days, 30);
    assert_eq!(
        fs::read_to_string(app_config::config_file(dir.path())).unwrap(),
        app_before
    );
}

#[test]
fn structural_invalid_workbench_config_is_reset() {
    // 重复动作 id（跨工作区也要求全局唯一）
    let dir = tempfile::tempdir().unwrap();
    let mut bad = WorkbenchConfig::default();
    bad.workspaces.push(make_workspace("ws_1", "A", &["a_dup"]));
    bad.workspaces.push(make_workspace("ws_2", "B", &["a_dup"]));
    write_wb_config(dir.path(), &bad);
    let loaded = wb_config::load(dir.path());
    let notice = loaded.reset_notice.expect("应重置");
    assert_eq!(notice.reason, "parseFailed");
    assert!(Path::new(&notice.backup_path).exists());
    assert!(loaded.config.workspaces.is_empty());

    // 空工作区 id
    let dir2 = tempfile::tempdir().unwrap();
    let mut bad2 = WorkbenchConfig::default();
    bad2.workspaces.push(make_workspace("", "A", &["a_1"]));
    write_wb_config(dir2.path(), &bad2);
    let loaded2 = wb_config::load(dir2.path());
    assert_eq!(loaded2.reset_notice.unwrap().reason, "parseFailed");

    // 重复工作区 id
    let dir3 = tempfile::tempdir().unwrap();
    let mut bad3 = WorkbenchConfig::default();
    bad3.workspaces.push(make_workspace("ws_same", "A", &["a_1"]));
    bad3.workspaces.push(make_workspace("ws_same", "B", &["a_2"]));
    write_wb_config(dir3.path(), &bad3);
    assert_eq!(wb_config::load(dir3.path()).reset_notice.unwrap().reason, "parseFailed");
}

#[test]
fn newer_version_is_not_overwritten() {
    // 应用配置版本过新
    let dir = tempfile::tempdir().unwrap();
    // 顶层不含 workspaces（新格式），测试应用配置版本过新
    let app_original = r#"{ "version": 99, "settings": {}, "marker": "keep-me" }"#;
    write_text(&app_config::config_file(dir.path()), app_original);
    let loaded = app_config::load(dir.path());
    let notice = loaded.reset_notice.expect("应提示版本过新");
    assert_eq!(notice.reason, "newerVersion");
    let backup = Path::new(&notice.backup_path);
    assert!(backup.exists());
    assert!(backup.file_name().unwrap().to_string_lossy().starts_with("config.newer-version."));
    assert_eq!(fs::read_to_string(backup).unwrap(), app_original);
    assert_eq!(loaded.config.version, APP_CONFIG_VERSION);
    assert_eq!(loaded.config.last_module, None);
    let now_text = fs::read_to_string(app_config::config_file(dir.path())).unwrap();
    assert!(!now_text.contains("keep-me"));

    // 工作台模块配置版本过新
    let wb_original = r#"{ "version": 99, "workspaces": [], "settings": {}, "marker": "keep-me" }"#;
    write_text(&wb_config::config_file(dir.path()), wb_original);
    let wb_loaded = wb_config::load(dir.path());
    let wb_notice = wb_loaded.reset_notice.expect("应提示工作台配置版本过新");
    assert_eq!(wb_notice.reason, "newerVersion");
    let wb_backup = Path::new(&wb_notice.backup_path);
    assert!(wb_backup.exists());
    assert!(wb_backup
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("workbench.newer-version."));
    assert_eq!(fs::read_to_string(wb_backup).unwrap(), wb_original);
    assert_eq!(wb_loaded.config.version, WORKBENCH_CONFIG_VERSION);
    assert!(wb_loaded.config.workspaces.is_empty());
    let wb_now = fs::read_to_string(wb_config::config_file(dir.path())).unwrap();
    assert!(!wb_now.contains("keep-me"));
}

#[test]
fn write_failure_keeps_old_file_intact() {
    // 工作台模块配置原子写
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = WorkbenchConfig::default();
    cfg.workspaces.push(make_workspace("ws_1", "原始版本", &["a_1"]));
    wb_config::save(dir.path(), &cfg).unwrap();
    let before = fs::read_to_string(wb_config::config_file(dir.path())).unwrap();

    let tmp_path = dir.path().join("modules").join("workbench.json.tmp");
    fs::create_dir(&tmp_path).unwrap();
    let mut modified = cfg.clone();
    modified.workspaces[0].name = "修改后不应落盘".into();
    let err = wb_config::save(dir.path(), &modified).unwrap_err();
    assert_eq!(err.code, "CONFIG_WRITE_FAILED");
    let after = fs::read_to_string(wb_config::config_file(dir.path())).unwrap();
    assert_eq!(before, after);

    fs::remove_dir(&tmp_path).unwrap();
    wb_config::save(dir.path(), &modified).unwrap();
    let reloaded = wb_config::load(dir.path());
    assert_eq!(reloaded.config.workspaces[0].name, "修改后不应落盘");

    // 应用配置原子写
    let app_dir = tempfile::tempdir().unwrap();
    let mut app = AppConfig::default();
    app.settings.theme = "dark".into();
    app_config::save(app_dir.path(), &app).unwrap();
    let before = fs::read_to_string(app_config::config_file(app_dir.path())).unwrap();
    let app_tmp = app_dir.path().join("config.json.tmp");
    fs::create_dir(&app_tmp).unwrap();
    let mut modified_app = app.clone();
    modified_app.settings.theme = "light".into();
    let err = app_config::save(app_dir.path(), &modified_app).unwrap_err();
    assert_eq!(err.code, "CONFIG_WRITE_FAILED");
    assert_eq!(fs::read_to_string(app_config::config_file(app_dir.path())).unwrap(), before);
    fs::remove_dir(&app_tmp).unwrap();
    app_config::save(app_dir.path(), &modified_app).unwrap();
    assert_eq!(app_config::load(app_dir.path()).config.settings.theme, "light");
}

#[test]
fn backup_preserves_previous_version() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = WorkbenchConfig::default();
    cfg.workspaces.push(make_workspace("ws_1", "v1", &["a_1"]));
    assert!(wb_config::save(dir.path(), &cfg).unwrap().is_none());
    cfg.workspaces[0].name = "v2".into();
    let backup = wb_config::save(dir.path(), &cfg).unwrap().expect("应有备份");
    assert!(backup.exists());
    assert!(backup.file_name().unwrap().to_string_lossy().starts_with("workbench-"));
    let value: serde_json::Value = serde_json::from_str(&fs::read_to_string(&backup).unwrap()).unwrap();
    assert_eq!(value["workspaces"][0]["name"], "v1");
    assert_eq!(wb_config::load(dir.path()).config.workspaces[0].name, "v2");

    // 应用配置备份使用 app- 前缀，且不影响工作台备份
    let mut app = AppConfig::default();
    assert!(app_config::save(dir.path(), &app).unwrap().is_none());
    app.settings.theme = "dark".into();
    let app_backup = app_config::save(dir.path(), &app).unwrap().expect("应有应用备份");
    assert!(app_backup
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("app-"));
    assert_eq!(backup_files_starting(dir.path(), "workbench-").len(), 1);
    assert_eq!(backup_files_starting(dir.path(), "app-").len(), 1);
}

#[test]
fn backup_retention_keeps_latest_10_per_prefix() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = WorkbenchConfig::default();
    cfg.workspaces.push(make_workspace("ws_1", "v1", &["a_1"]));
    wb_config::save(dir.path(), &cfg).unwrap();
    for i in 2..=12 {
        cfg.workspaces[0].name = format!("v{i}");
        wb_config::save(dir.path(), &cfg).unwrap();
    }
    let names = backup_files_starting(dir.path(), "workbench-");
    assert_eq!(names.len(), 10, "工作台备份应只保留最近 10 份: {names:?}");
    let bdir = app_config::backup_dir(dir.path());
    let mut versions: Vec<String> = names
        .iter()
        .map(|n| {
            let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(bdir.join(n)).unwrap()).unwrap();
            v["workspaces"][0]["name"].as_str().unwrap().to_string()
        })
        .collect();
    versions.sort_by_key(|s| s.trim_start_matches('v').parse::<u32>().unwrap_or(0));
    let expected: Vec<String> = (2..=11).map(|i| format!("v{i}")).collect();
    assert_eq!(versions, expected);
}

#[test]
fn legacy_single_file_config_migrates_idempotently() {
    let dir = tempfile::tempdir().unwrap();
    let legacy_raw = r#"{
      "version": 1,
      "settings": {
        "startMinimized": false,
        "startInTray": true,
        "closeToTray": false,
        "autoStart": true,
        "continueOnError": false,
        "showWindowOnHotkey": true,
        "theme": "dark",
        "logRetentionDays": 7,
        "lastWorkspaceId": "ws_1",
        "futureSetting": 42
      },
      "workspaces": [{
        "id": "ws_1", "name": "编码", "icon": "💻", "hotkey": "Ctrl+Alt+Digit1",
        "createdAt": 1766000000000, "updatedAt": 1766000000000,
        "windowLayout": { "slots": [1, 2] },
        "actions": [{
          "id": "a_1", "name": "docs", "type": "url", "enabled": true,
          "target": "https://example.com", "delayBeforeMs": 0, "singleInstance": "focus",
          "healthCheck": { "port": 8080 }
        }]
      }],
      "legacyTop": { "x": 1 }
    }"#;
    write_text(&app_config::config_file(dir.path()), legacy_raw);

    let app_loaded = app_config::load(dir.path());
    assert!(app_loaded.reset_notice.is_none(), "迁移成功不应产生重置提示");
    let app = app_loaded.config;
    assert_eq!(app.version, APP_CONFIG_VERSION);
    assert!(app.last_module.is_none());
    assert!(!app.settings.start_minimized);
    assert!(app.settings.start_in_tray);
    assert!(!app.settings.close_to_tray);
    assert!(app.settings.auto_start);
    assert_eq!(app.settings.theme, "dark");
    assert_eq!(app.settings.log_retention_days, 7);

    // 旧文件已按约定备份
    let legacy_backups = backup_files_starting(dir.path(), "config-legacy-v1-");
    assert_eq!(legacy_backups.len(), 1);
    let backup_content = fs::read_to_string(app_config::backup_dir(dir.path()).join(&legacy_backups[0])).unwrap();
    assert_eq!(backup_content, legacy_raw);

    // 新 config.json 已是 AppConfig 结构
    let app_file_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(app_config::config_file(dir.path())).unwrap()).unwrap();
    assert!(app_file_value.get("workspaces").is_none());
    assert_eq!(app_file_value["settings"]["theme"], "dark");
    assert_eq!(app_file_value["settings"]["closeToTray"], false);

    // 工作台配置已拆出到 modules/workbench.json
    let wb_loaded = wb_config::load(dir.path());
    assert!(wb_loaded.reset_notice.is_none());
    let wb = wb_loaded.config;
    assert_eq!(wb.version, WORKBENCH_CONFIG_VERSION);
    assert_eq!(wb.workspaces.len(), 1);
    assert_eq!(wb.workspaces[0].id, "ws_1");
    assert_eq!(wb.workspaces[0].extra["windowLayout"]["slots"][0], 1);
    assert_eq!(wb.workspaces[0].actions[0].extra["healthCheck"]["port"], 8080);
    assert_eq!(wb.extra["legacyTop"]["x"], 1);
    assert!(!wb.settings.continue_on_error);
    assert!(wb.settings.show_window_on_hotkey);
    assert_eq!(wb.settings.last_workspace_id.as_deref(), Some("ws_1"));
    assert_eq!(wb.settings.extra["futureSetting"], serde_json::json!(42));

    // 再次加载是幂等的：不再迁移、不再新增旧版备份
    let app_again = app_config::load(dir.path());
    assert!(app_again.reset_notice.is_none());
    let wb_again = wb_config::load(dir.path());
    assert!(wb_again.reset_notice.is_none());
    assert_eq!(app_again.config.settings.theme, "dark");
    assert_eq!(wb_again.config.workspaces.len(), 1);
    assert_eq!(backup_files_starting(dir.path(), "config-legacy-v1-").len(), 1);
}

#[test]
fn legacy_migration_failure_preserves_original() {
    let dir = tempfile::tempdir().unwrap();
    // 旧配置结构非法：动作 id 跨工作区重复
    let legacy_raw = r#"{
      "version": 1,
      "settings": { "theme": "dark" },
      "workspaces": [
        { "id": "ws_1", "name": "A", "createdAt": 1, "updatedAt": 1,
          "actions": [{ "id": "a_dup", "name": "x", "type": "url", "enabled": true, "target": "https://a.com", "delayBeforeMs": 0, "singleInstance": "focus" }] },
        { "id": "ws_2", "name": "B", "createdAt": 1, "updatedAt": 1,
          "actions": [{ "id": "a_dup", "name": "y", "type": "url", "enabled": true, "target": "https://b.com", "delayBeforeMs": 0, "singleInstance": "focus" }] }
      ]
    }"#;
    write_text(&app_config::config_file(dir.path()), legacy_raw);

    let loaded = app_config::load(dir.path());
    let notice = loaded.reset_notice.expect("迁移失败应按损坏恢复处理");
    assert_eq!(notice.reason, "parseFailed");
    let backup = Path::new(&notice.backup_path);
    assert!(backup.exists());
    assert!(backup.file_name().unwrap().to_string_lossy().starts_with("config.corrupt."));
    // 原文件内容被完整保留
    assert_eq!(fs::read_to_string(backup).unwrap(), legacy_raw);
    // 运行中的配置为默认值
    assert_eq!(loaded.config.version, APP_CONFIG_VERSION);
    assert_eq!(loaded.config.settings.theme, "auto");
    assert!(!wb_config::config_file(dir.path()).exists(), "迁移失败不应写出工作台配置");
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
    let mut cfg = WorkbenchConfig::default();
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
