use mytoys_lib::modules::launcher::actions::{workbench_actions, ActionTarget, PaletteAction};
use mytoys_lib::modules::launcher::config as launcher_config;
use mytoys_lib::modules::launcher::hotkey as launcher_hotkey;
use mytoys_lib::modules::launcher::model::*;
use mytoys_lib::modules::launcher::search;
use mytoys_lib::modules::launcher::state::{AppEntry, AppSource, FileEntry, LauncherState};
use std::fs;
use std::path::Path;

fn make_state() -> LauncherState {
    let state = LauncherState::new(LauncherConfig::default(), None);
    state.apps.write().unwrap().push(AppEntry {
        id: "app:code".into(),
        title: "Visual Studio Code".into(),
        subtitle: "C:\\Apps\\Code.exe".into(),
        path: "C:\\Apps\\Code.exe".into(),
        args: None,
        source: AppSource::StartMenu,
    });
    state.apps.write().unwrap().push(AppEntry {
        id: "app:notepad".into(),
        title: "Notepad".into(),
        subtitle: "C:\\Windows\\notepad.exe".into(),
        path: "C:\\Windows\\notepad.exe".into(),
        args: Some(vec!["C:\\a.txt".into()]),
        source: AppSource::Alias,
    });
    state.files.write().unwrap().push(FileEntry {
        id: "file:report".into(),
        title: "report.docx".into(),
        subtitle: "C:\\Users\\me\\Documents".into(),
        path: "C:\\Users\\me\\Documents\\report.docx".into(),
        name_lower: "report.docx".into(),
        dir_lower: "c:\\users\\me\\documents".into(),
    });
    state.recent_files.write().unwrap().push(FileEntry {
        id: "file:recent".into(),
        title: "最新草稿".into(),
        subtitle: "最近使用".into(),
        path: "C:\\Users\\me\\Recent\\最新草稿.lnk".into(),
        name_lower: "最新草稿".into(),
        dir_lower: String::new(),
    });
    state.set_module_actions(
        "workbench",
        vec![PaletteAction {
            module: "workbench".into(),
            action_id: "run-workspace:ws_1".into(),
            title: "运行工作区「编码工作区」".into(),
            subtitle: "工作台".into(),
            keywords: vec!["编码工作区".into(), "运行".into(), "工作区".into()],
            target: ActionTarget::WorkbenchRunWorkspace("ws_1".into()),
        }],
    );
    state
}

#[test]
fn search_result_serializes_to_frontend_contract() {
    let r = SearchResult::ModuleAction {
        id: "module:workbench:run-workspace:ws_1".into(),
        title: "运行工作区".into(),
        subtitle: "工作台".into(),
        score: 1.5,
        module: "workbench".into(),
        action_id: "run-workspace:ws_1".into(),
    };
    let v = serde_json::to_value(&r).unwrap();
    assert_eq!(v["kind"], "moduleAction");
    assert_eq!(v["module"], "workbench");
    assert_eq!(v["actionId"], "run-workspace:ws_1");
    assert!(v.get("action_id").is_none());

    let app = SearchResult::App {
        id: "app:1".into(),
        title: "Code".into(),
        subtitle: "path".into(),
        score: 1.0,
        path: "C:\\Code.exe".into(),
        args: Some(vec!["--new-window".into()]),
    };
    let v = serde_json::to_value(&app).unwrap();
    assert_eq!(v["kind"], "app");
    assert_eq!(v["args"][0], "--new-window");
    // 前端传回 launcher_execute 时可反序列化
    let back: SearchResult = serde_json::from_value(v).unwrap();
    assert_eq!(back, app);
}

#[test]
fn query_calc_and_prefix_syntax() {
    let state = make_state();
    let res = search::run_query(&state, "=1+2*3");
    assert_eq!(res.len(), 1);
    match &res[0] {
        SearchResult::Calc { value, expression, .. } => {
            assert_eq!(value, "7");
            assert_eq!(expression, "1+2*3");
        }
        other => panic!("unexpected: {:?}", other),
    }
    let bad = search::run_query(&state, "=1/0");
    match &bad[0] {
        SearchResult::Calc { value, .. } => assert!(value.contains("表达式无效")),
        other => panic!("unexpected: {:?}", other),
    }

    // 网页搜索（? 与关键字引擎）
    let res = search::run_query(&state, "?rust lang");
    match &res[0] {
        SearchResult::Web { url, .. } => {
            assert!(url.starts_with("https://www.bing.com/search?q="));
            assert!(url.contains("rust%20lang"));
        }
        other => panic!("unexpected: {:?}", other),
    }
    let res = search::run_query(&state, "baidu 中文 搜索");
    match &res[0] {
        SearchResult::Web { url, .. } => {
            assert!(url.starts_with("https://www.baidu.com/s?wd="));
            assert!(url.contains("%E4%B8%AD%E6%96%87"));
        }
        other => panic!("unexpected: {:?}", other),
    }

    // URL / 裸域名
    let res = search::run_query(&state, "https://example.com/a");
    match &res[0] {
        SearchResult::Url { url, .. } => assert_eq!(url, "https://example.com/a"),
        other => panic!("unexpected: {:?}", other),
    }
    let res = search::run_query(&state, "example.com");
    match &res[0] {
        SearchResult::Url { url, .. } => assert_eq!(url, "https://example.com"),
        other => panic!("unexpected: {:?}", other),
    }

    // 不存在的绝对路径不会当作文件返回
    let res = search::run_query(&state, "C:\\definitely\\not\\exists.exe");
    assert!(res.is_empty() || !matches!(res[0], SearchResult::File { .. }));
}

#[test]
fn query_commands_actions_and_mixed_search() {
    let state = make_state();
    let res = search::run_query(&state, "> 设置");
    assert!(res.iter().any(|r| matches!(r, SearchResult::Command { action_id, .. } if action_id == "open-settings")));

    let res = search::run_query(&state, "> 运行");
    assert!(res.iter().any(|r| matches!(r, SearchResult::ModuleAction { module, action_id, .. } if module == "workbench" && action_id == "run-workspace:ws_1")));

    let res = search::run_query(&state, "code");
    assert!(matches!(res[0], SearchResult::App { ref title, .. } if title == "Visual Studio Code"));

    let res = search::run_query(&state, "report");
    assert!(res.iter().any(|r| matches!(r, SearchResult::File { path, .. } if path.ends_with("report.docx"))));

    let res = search::run_query(&state, "编码");
    assert!(res.iter().any(|r| matches!(r, SearchResult::ModuleAction { .. })));

    // 空查询：最近文件 + 模块动作
    let res = search::run_query(&state, "   ");
    assert!(res.iter().any(|r| matches!(r, SearchResult::File { title, .. } if title == "最新草稿")));
    assert!(res.iter().any(|r| matches!(r, SearchResult::ModuleAction { .. })));

    // 超过最大结果数
    let state2 = make_state();
    let config = state2.snapshot();
    let mut cfg = config.clone();
    cfg.settings.max_results = 5;
    *state2.lock_config() = cfg;
    for i in 0..20 {
        state2.apps.write().unwrap().push(AppEntry {
            id: format!("app:{i}"),
            title: format!("Tool {i}"),
            subtitle: "x".into(),
            path: "x".into(),
            args: None,
            source: AppSource::Alias,
        });
    }
    let res = search::run_query(&state2, "tool");
    assert!(res.len() <= 5);
}

#[test]
fn launcher_config_defaults_corrupt_isolation_and_hotkey_def() {
    let dir = tempfile::tempdir().unwrap();
    let loaded = launcher_config::load(dir.path());
    assert!(loaded.reset_notice.is_none());
    assert_eq!(loaded.config.settings.hotkey, "Alt+Space");
    assert_eq!(loaded.config.settings.max_results, 10);
    assert_eq!(loaded.config.settings.default_engine_id, "bing");
    assert!(launcher_config::config_file(dir.path()).exists());

    // 热键定义收集
    let defs = launcher_hotkey::collect_hotkey_defs(&loaded.config);
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].module, "launcher");
    assert_eq!(defs[0].owner_id, "global");
    assert_eq!(defs[0].hotkey, "Alt+Space");

    // 损坏只重置启动器模块
    fs::write(launcher_config::config_file(dir.path()), "{ broken").unwrap();
    let reset = launcher_config::load(dir.path());
    let notice = reset.reset_notice.expect("应提示重置");
    assert_eq!(notice.reason, "parseFailed");
    assert!(Path::new(&notice.backup_path).exists());
    assert_eq!(reset.config.settings.hotkey, "Alt+Space");

    // 保存并读取设置
    let mut cfg = reset.config.clone();
    cfg.settings.hide_on_blur = false;
    cfg.usage.insert("app:1".into(), UsageStat { count: 2, last_used_at: 123 });
    launcher_config::save(dir.path(), &cfg).unwrap();
    let again = launcher_config::load(dir.path());
    assert!(!again.config.settings.hide_on_blur);
    assert_eq!(again.config.usage["app:1"].count, 2);
}

#[test]
fn workbench_actions_build_from_workspaces() {
    use mytoys_lib::modules::workbench::model::WorkbenchConfig;
    let mut cfg = WorkbenchConfig::default();
    cfg.workspaces.push(mytoys_lib::modules::workbench::model::Workspace {
        id: "ws_1".into(),
        name: "编码工作区".into(),
        icon: None,
        color: None,
        hotkey: None,
        actions: vec![],
        created_at: 1,
        updated_at: 1,
        extra: Default::default(),
    });
    let actions = workbench_actions(&cfg);
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].module, "workbench");
    assert_eq!(actions[0].action_id, "run-workspace:ws_1");
    assert!(actions[0].title.contains("编码工作区"));
}
