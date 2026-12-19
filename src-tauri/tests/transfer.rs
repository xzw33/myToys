use mytoys_lib::app::commands::transfer_cmd::{
    apply_import_workbench, build_export_file, build_preview, parse_export_text, workbench_brief,
};
use mytoys_lib::app::model::ExportFile;
use mytoys_lib::modules::workbench::model::*;
use std::collections::HashMap;

fn action(id: &str, name: &str, action_type: &str, target: Option<&str>) -> WorkspaceAction {
    WorkspaceAction {
        id: id.into(),
        name: name.into(),
        action_type: action_type.into(),
        enabled: true,
        note: None,
        exe_path: target.map(|s| s.to_string()),
        args: None,
        working_dir: None,
        run_as_admin: None,
        window_state: None,
        process_name: None,
        target: target.map(|s| s.to_string()),
        script_content: target.map(|s| s.to_string()),
        script_timeout_ms: None,
        delay_before_ms: 0,
        single_instance: "focus".into(),
        extra: Default::default(),
    }
}

fn workspace(id: &str, name: &str) -> Workspace {
    Workspace {
        id: id.into(),
        name: name.into(),
        icon: Some("💻".into()),
        color: None,
        hotkey: Some("Ctrl+Alt+Digit1".into()),
        actions: vec![
            action("a_url", "文档", "url", Some("https://example.com")),
            action("a_script", "启动脚本", "script", Some("echo hi")),
            action("a_bad", "失效程序", "app", Some("C:\\definitely-not-exists\\x.exe")),
        ],
        created_at: 1,
        updated_at: 1,
        extra: Default::default(),
    }
}

fn workbench_config() -> WorkbenchConfig {
    WorkbenchConfig {
        version: WORKBENCH_CONFIG_VERSION,
        settings: WorkbenchSettings {
            continue_on_error: false,
            show_window_on_hotkey: true,
            last_workspace_id: Some("ws_1".into()),
            extra: Default::default(),
        },
        workspaces: vec![workspace("ws_1", "编码")],
        extra: Default::default(),
    }
}

#[test]
fn export_file_is_enveloped_and_excludes_app_settings() {
    let cfg = workbench_config();
    let file = build_export_file("workbench", &cfg).unwrap();
    assert_eq!(file.kind, "mytoys-export");
    assert_eq!(file.format_version, 1);
    assert!(file.exported_at > 0);
    assert!(file.modules.contains_key("workbench"));
    assert_eq!(file.modules.len(), 1);

    let value: serde_json::Value = serde_json::to_value(&file).unwrap();
    assert_eq!(value["kind"], "mytoys-export");
    assert!(value.get("settings").is_none());
    assert!(value.get("workspaces").is_none());
    assert_eq!(value["modules"]["workbench"]["settings"]["continueOnError"], false);
    assert_eq!(value["modules"]["workbench"]["workspaces"][0]["id"], "ws_1");

    // scope=all 与 scope=workbench 目前等价
    let all = build_export_file("all", &cfg).unwrap();
    assert_eq!(all.modules.len(), 1);
    // 未知模块返回 MODULE_NOT_FOUND
    let err = build_export_file("nope", &cfg).unwrap_err();
    assert_eq!(err.code, "MODULE_NOT_FOUND");
}

#[test]
fn parse_export_text_validates_kind_and_format_version() {
    let file = build_export_file("all", &workbench_config()).unwrap();
    let text = serde_json::to_string_pretty(&file).unwrap();
    let parsed = parse_export_text(&text).unwrap();
    assert_eq!(parsed.kind, "mytoys-export");
    assert_eq!(parsed.modules.len(), 1);

    assert_eq!(parse_export_text("not json").unwrap_err().code, "IMPORT_FAILED");
    assert_eq!(parse_export_text("[]").unwrap_err().code, "IMPORT_FAILED");

    let wrong_kind = r#"{"kind":"other","formatVersion":1,"exportedAt":1,"modules":{}}"#;
    assert_eq!(parse_export_text(wrong_kind).unwrap_err().code, "IMPORT_FAILED");

    let newer = r#"{"kind":"mytoys-export","formatVersion":99,"exportedAt":1,"modules":{}}"#;
    let err = parse_export_text(newer).unwrap_err();
    assert_eq!(err.code, "IMPORT_FAILED");
    assert!(err.message.contains("formatVersion"));
}

#[test]
fn preview_reports_workbench_summary_and_scripts() {
    let file = build_export_file("all", &workbench_config()).unwrap();
    let preview = build_preview(&file).unwrap();
    assert_eq!(preview.format_version, 1);
    assert_eq!(preview.modules.len(), 1);
    let brief = &preview.modules[0];
    assert_eq!(brief.module_id, "workbench");
    assert_eq!(brief.name, "工作台");
    assert!(brief.supported);
    assert_eq!(brief.version, 1);

    let summary: WorkbenchImportBrief = serde_json::from_value(brief.summary.clone()).unwrap();
    assert_eq!(summary.workspace_count, 1);
    assert_eq!(summary.action_count, 3);
    assert_eq!(summary.invalid_action_count, 1);
    assert_eq!(summary.workspaces.len(), 1);
    let ws = &summary.workspaces[0];
    assert_eq!(ws.id, "ws_1");
    assert_eq!(ws.action_count, 3);
    assert_eq!(ws.script_count, 1);
    assert_eq!(ws.script_names, vec!["启动脚本".to_string()]);

    // workbench_brief 纯函数与预览一致
    let direct = workbench_brief(&workbench_config());
    assert_eq!(direct.invalid_action_count, 1);
}

#[test]
fn preview_marks_unknown_modules_unsupported() {
    let mut file = build_export_file("all", &workbench_config()).unwrap();
    file.modules.insert(
        "future_tool".into(),
        serde_json::json!({ "version": 2, "anything": true }),
    );
    let preview = build_preview(&file).unwrap();
    assert_eq!(preview.modules.len(), 2);
    let future = preview.modules.iter().find(|m| m.module_id == "future_tool").unwrap();
    assert!(!future.supported);
    assert_eq!(future.version, 2);
    assert!(future.summary.is_null());
}

#[test]
fn preview_rejects_invalid_or_newer_workbench_config() {
    let mut bad = WorkbenchConfig::default();
    bad.workspaces.push(workspace("ws_1", "A"));
    bad.workspaces.push(workspace("ws_1", "B")); // 重复工作区 id
    let mut modules = HashMap::new();
    modules.insert("workbench".to_string(), serde_json::to_value(&bad).unwrap());
    let file = ExportFile {
        kind: "mytoys-export".into(),
        format_version: 1,
        exported_at: 1,
        modules,
    };
    let err = build_preview(&file).unwrap_err();
    assert_eq!(err.code, "IMPORT_FAILED");

    let newer = serde_json::json!({ "version": 99, "workspaces": [], "settings": {} });
    let mut modules = HashMap::new();
    modules.insert("workbench".to_string(), newer);
    let file = ExportFile {
        kind: "mytoys-export".into(),
        format_version: 1,
        exported_at: 1,
        modules,
    };
    let err = build_preview(&file).unwrap_err();
    assert_eq!(err.code, "IMPORT_FAILED");
    assert!(err.message.contains("version"));
}

#[test]
fn merge_preserves_local_settings_and_merges_workspaces_by_id() {
    let current = WorkbenchConfig {
        version: WORKBENCH_CONFIG_VERSION,
        settings: WorkbenchSettings {
            continue_on_error: false,
            show_window_on_hotkey: true,
            last_workspace_id: Some("ws_1".into()),
            extra: Default::default(),
        },
        workspaces: vec![workspace("ws_1", "本地编码"), workspace("ws_local", "本地保留")],
        extra: Default::default(),
    };
    let mut imported = WorkbenchConfig::default(); // 导入设置与本地不同
    imported.settings.continue_on_error = true;
    imported.settings.show_window_on_hotkey = false;
    imported.settings.last_workspace_id = None;
    imported.workspaces = vec![workspace("ws_1", "导入编码"), workspace("ws_2", "导入新增")];

    let (merged, added, updated) = apply_import_workbench(&current, &imported, "merge");
    assert_eq!(added, 1);
    assert_eq!(updated, 1);
    // 本机工作台设置保留
    assert!(!merged.settings.continue_on_error);
    assert!(merged.settings.show_window_on_hotkey);
    assert_eq!(merged.settings.last_workspace_id.as_deref(), Some("ws_1"));
    let ids: Vec<&str> = merged.workspaces.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, vec!["ws_1", "ws_local", "ws_2"]);
    assert_eq!(merged.workspaces[0].name, "导入编码");
    assert_eq!(merged.workspaces[2].name, "导入新增");
}

#[test]
fn replace_replaces_whole_workbench_module_data() {
    let current = WorkbenchConfig {
        version: WORKBENCH_CONFIG_VERSION,
        settings: WorkbenchSettings {
            continue_on_error: false,
            show_window_on_hotkey: true,
            last_workspace_id: Some("ws_1".into()),
            extra: Default::default(),
        },
        workspaces: vec![workspace("ws_1", "本地编码")],
        extra: Default::default(),
    };
    let mut imported = WorkbenchConfig::default();
    imported.settings.continue_on_error = true;
    imported.workspaces = vec![workspace("ws_new", "导入编码")];

    let (replaced, added, updated) = apply_import_workbench(&current, &imported, "replace");
    assert_eq!(added, 1);
    assert_eq!(updated, 0);
    assert_eq!(replaced.workspaces.len(), 1);
    assert_eq!(replaced.workspaces[0].id, "ws_new");
    assert!(replaced.settings.continue_on_error);
    assert_eq!(replaced.version, WORKBENCH_CONFIG_VERSION);
}
