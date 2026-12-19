use crate::modules::paste::model::{
    ClipboardSnapshot, HistoryItem, PasteSettings, SavedHistoryItem,
};
use crate::modules::paste::state::HistoryEntry;
use crate::modules::paste::transform;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// 内存中最多保留的“未保存”条目数量，超出后丢弃最旧的未保存条目；已保存条目不受限。
pub const MAX_UNSAVED_ENTRIES: usize = 80;
const PREVIEW_MAX_CHARS: usize = 300;
static HISTORY_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn new_id(now: i64) -> String {
    format!("h_{}_{}", now, HISTORY_SEQ.fetch_add(1, Ordering::Relaxed))
}

pub fn content_hash(snapshot: &ClipboardSnapshot) -> u64 {
    let mut hasher = DefaultHasher::new();
    snapshot.text.hash(&mut hasher);
    snapshot.html.hash(&mut hasher);
    hasher.finish()
}

fn same_content(a: &ClipboardSnapshot, b: &ClipboardSnapshot) -> bool {
    a.text == b.text && a.html == b.html
}

/// 生成用于列表/预览的摘要文本，返回 (预览文本, 是否被截断)
pub fn preview_for(snapshot: &ClipboardSnapshot, settings: &PasteSettings) -> (String, bool) {
    let plain = transform::transform_with_output(snapshot, "plain", settings)
        .0
        .or_else(|| snapshot.text.clone())
        .unwrap_or_default();
    let normalized = plain.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim();
    let truncated = trimmed.chars().count() > PREVIEW_MAX_CHARS;
    let mut out: String = trimmed.chars().take(PREVIEW_MAX_CHARS).collect();
    if truncated {
        out.push('…');
    }
    (out, truncated)
}

pub fn source_kind(snapshot: &ClipboardSnapshot) -> &'static str {
    if snapshot.html.is_some() {
        "html"
    } else if snapshot.text.is_some() {
        "text"
    } else {
        "empty"
    }
}

pub fn to_item(entry: &HistoryEntry) -> HistoryItem {
    HistoryItem {
        id: entry.id.clone(),
        source_kind: source_kind(&entry.snapshot).to_string(),
        preview: entry.preview.clone(),
        preview_truncated: entry.preview_truncated,
        text_length: entry
            .snapshot
            .text
            .as_ref()
            .map(|s| s.chars().count() as u32)
            .unwrap_or(0),
        html_length: entry
            .snapshot
            .html
            .as_ref()
            .map(|s| s.chars().count() as u32)
            .unwrap_or(0),
        created_at: entry.created_at,
        saved: entry.saved,
        saved_at: entry.saved_at,
    }
}

/// 追加一条剪贴板快照：
/// - 相同内容已存在时移到最前并刷新时间，保留其保存状态与 id；
/// - 新内容插入最前；
/// - 未保存条目超过上限时从尾部丢弃最旧的未保存条目（已保存条目永不自动丢弃）。
pub fn add_snapshot(
    history: &mut Vec<HistoryEntry>,
    snapshot: ClipboardSnapshot,
    settings: &PasteSettings,
    now: i64,
) -> bool {
    if !snapshot.has_text_or_html() || snapshot.too_large {
        return false;
    }
    let hash = content_hash(&snapshot);
    let (preview, preview_truncated) = preview_for(&snapshot, settings);
    if let Some(idx) = history
        .iter()
        .position(|e| e.hash == hash && same_content(&e.snapshot, &snapshot))
    {
        let mut existing = history.remove(idx);
        existing.created_at = now;
        existing.preview = preview;
        existing.preview_truncated = preview_truncated;
        history.insert(0, existing);
        return true;
    }
    let entry = HistoryEntry {
        id: new_id(now),
        snapshot,
        preview,
        preview_truncated,
        created_at: now,
        saved: false,
        saved_at: None,
        hash,
    };
    history.insert(0, entry);
    prune_unsaved(history);
    true
}

fn prune_unsaved(history: &mut Vec<HistoryEntry>) {
    let mut unsaved_kept = 0usize;
    history.retain(|entry| {
        if entry.saved {
            true
        } else {
            unsaved_kept += 1;
            unsaved_kept <= MAX_UNSAVED_ENTRIES
        }
    });
}

pub fn entry_from_saved(item: SavedHistoryItem, settings: &PasteSettings) -> HistoryEntry {
    let (preview, preview_truncated) = preview_for(&item.snapshot, settings);
    let hash = content_hash(&item.snapshot);
    HistoryEntry {
        id: item.id,
        snapshot: item.snapshot,
        preview,
        preview_truncated,
        created_at: item.created_at,
        saved: true,
        saved_at: Some(item.saved_at),
        hash,
    }
}

pub fn saved_items_from_history(history: &[HistoryEntry]) -> Vec<SavedHistoryItem> {
    history
        .iter()
        .filter(|e| e.saved)
        .map(|e| SavedHistoryItem {
            id: e.id.clone(),
            snapshot: e.snapshot.clone(),
            created_at: e.created_at,
            saved_at: e.saved_at.unwrap_or(e.created_at),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_snapshot(text: &str) -> ClipboardSnapshot {
        ClipboardSnapshot { text: Some(text.into()), ..Default::default() }
    }

    #[test]
    fn dedupes_same_content_moves_to_top_and_keeps_saved_flag() {
        let settings = PasteSettings::default();
        let mut history = Vec::new();
        assert!(add_snapshot(&mut history, text_snapshot("a"), &settings, 100));
        assert!(add_snapshot(&mut history, text_snapshot("b"), &settings, 200));
        assert!(add_snapshot(&mut history, text_snapshot("c"), &settings, 300));
        // 保存 "a"
        if let Some(e) = history.iter_mut().find(|e| e.preview == "a") {
            e.saved = true;
            e.saved_at = Some(150);
        }
        // 再次复制 "a"：不新增，移到最前，时间刷新，保存状态保留
        assert!(add_snapshot(&mut history, text_snapshot("a"), &settings, 400));
        assert_eq!(history.len(), 3);
        assert_eq!(history[0].preview, "a");
        assert_eq!(history[0].created_at, 400);
        assert!(history[0].saved);
        assert_eq!(history[0].saved_at, Some(150));
        assert_eq!(history[1].preview, "c");
        assert_eq!(history[2].preview, "b");
    }

    #[test]
    fn empty_or_too_large_snapshot_is_ignored() {
        let settings = PasteSettings::default();
        let mut history = Vec::new();
        assert!(!add_snapshot(&mut history, ClipboardSnapshot::default(), &settings, 1));
        assert!(!add_snapshot(
            &mut history,
            ClipboardSnapshot { text: Some("x".into()), too_large: true, ..Default::default() },
            &settings,
            2
        ));
        assert!(history.is_empty());
    }

    #[test]
    fn prunes_only_oldest_unsaved_entries() {
        let settings = PasteSettings::default();
        let mut history = Vec::new();
        // 最早的条目设为已保存，其余均为未保存
        add_snapshot(&mut history, text_snapshot("saved-one"), &settings, 1);
        history[0].saved = true;
        history[0].saved_at = Some(1);
        for i in 0..(MAX_UNSAVED_ENTRIES + 5) {
            add_snapshot(&mut history, text_snapshot(&format!("u{i}")), &settings, 10 + i as i64);
        }
        let unsaved_count = history.iter().filter(|e| !e.saved).count();
        assert_eq!(unsaved_count, MAX_UNSAVED_ENTRIES);
        assert!(history.iter().any(|e| e.saved && e.preview == "saved-one"));
        // 最旧的未保存条目已被丢弃
        assert!(!history.iter().any(|e| e.preview == "u0"));
        assert!(history.iter().any(|e| e.preview == format!("u{}", MAX_UNSAVED_ENTRIES + 4)));
    }

    #[test]
    fn saved_roundtrip_keeps_content_and_preview() {
        let settings = PasteSettings::default();
        let mut history = Vec::new();
        add_snapshot(&mut history, text_snapshot("hello"), &settings, 10);
        history[0].saved = true;
        history[0].saved_at = Some(11);
        let saved = saved_items_from_history(&history);
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].id, history[0].id);
        let restored = entry_from_saved(saved[0].clone(), &settings);
        assert!(restored.saved);
        assert_eq!(restored.saved_at, Some(11));
        assert_eq!(restored.preview, "hello");
        assert_eq!(restored.snapshot.text.as_deref(), Some("hello"));
        assert_eq!(restored.id, history[0].id);
    }

    #[test]
    fn source_kind_and_preview_for_html() {
        let settings = PasteSettings::default();
        let snap = ClipboardSnapshot {
            html: Some("<p>Hello&nbsp;<b>World</b></p>".into()),
            ..Default::default()
        };
        assert_eq!(source_kind(&snap), "html");
        let (preview, truncated) = preview_for(&snap, &settings);
        assert!(preview.contains("Hello"));
        assert!(preview.contains("World"));
        assert!(!truncated);
        let long = ClipboardSnapshot { text: Some("字".repeat(PREVIEW_MAX_CHARS + 10)), ..Default::default() };
        let (long_preview, long_truncated) = preview_for(&long, &settings);
        assert!(long_truncated);
        assert_eq!(long_preview.chars().count(), PREVIEW_MAX_CHARS + 1);
        let item_entry = HistoryEntry {
            id: "h1".into(),
            snapshot: snap,
            preview: preview.clone(),
            preview_truncated: truncated,
            created_at: 1,
            saved: false,
            saved_at: None,
            hash: 0,
        };
        let item = to_item(&item_entry);
        assert_eq!(item.source_kind, "html");
        assert_eq!(item.text_length, 0);
        assert!(item.html_length > 0);
        assert!(!item.saved);
        assert!(!item.preview_truncated);
    }
}
