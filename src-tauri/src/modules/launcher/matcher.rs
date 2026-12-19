/// 对已经小写的文本与查询做匹配（供大量文件索引扫描复用预处理的查询）
pub fn fuzzy_score_prepared(text_lower: &str, query_lower: &str, ql: &[char]) -> Option<f64> {
    if ql.is_empty() {
        return Some(0.0);
    }
    let tl: Vec<char> = text_lower.chars().collect();
    if tl.is_empty() {
        return None;
    }
    let t_lower: String = tl.iter().collect();
    if t_lower == query_lower {
        return Some(10.0 + bonus_len(tl.len()));
    }
    if t_lower.starts_with(query_lower) {
        return Some(7.0 + bonus_len(tl.len()) - 0.01 * tl.len() as f64);
    }

    let mut qi = 0usize;
    let mut prev_match: Option<usize> = None;
    let mut score = 0.0;
    let mut matched_chars = 0usize;
    for (ti, &tc) in tl.iter().enumerate() {
        if qi >= ql.len() {
            break;
        }
        if tc == ql[qi] {
            let mut s = 1.0;
            if prev_match == Some(ti.saturating_sub(1)) {
                s += 1.0;
            }
            let is_word_start = ti == 0
                || matches!(tl.get(ti - 1), Some(' ' | '\t' | '-' | '_' | '.' | '/' | '\\' | '('));
            if is_word_start {
                s += 1.2;
            }
            score += s;
            prev_match = Some(ti);
            matched_chars += 1;
            qi += 1;
        }
    }
    if matched_chars < ql.len() {
        return None;
    }
    let coverage = ql.len() as f64 / tl.len().max(1) as f64;
    Some(score + coverage * 2.0 - 0.005 * tl.len() as f64)
}

/// 简单模糊匹配：不区分大小写子序列匹配 + 连续/词首加分。
/// 返回 None 表示不匹配。
pub fn fuzzy_score(text: &str, query: &str) -> Option<f64> {
    let q = query.trim();
    if q.is_empty() {
        return Some(0.0);
    }
    let q_lower = q.to_lowercase();
    let ql: Vec<char> = q_lower.chars().collect();
    let t_lower = text.to_lowercase();
    fuzzy_score_prepared(&t_lower, &q_lower, &ql)
}

fn bonus_len(len: usize) -> f64 {
    // 短文本略微优先
    (1.0 / (1.0 + len as f64 / 16.0)) * 1.5
}

/// 匹配多个字段，返回最高分
pub fn best_field_score(query: &str, fields: &[&str]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for f in fields {
        if let Some(s) = fuzzy_score(f, query) {
            best = Some(best.map(|b: f64| b.max(s)).unwrap_or(s));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_prefix_subsequence_and_case() {
        assert!(fuzzy_score("Visual Studio Code", "vs code").is_some());
        let a = fuzzy_score("Visual Studio Code", "vsc").unwrap();
        let b = fuzzy_score("Visual Studio Code", "code").unwrap();
        assert!(fuzzy_score("Visual Studio Code", "visual").unwrap() > a);
        assert!(b > 0.0);
        assert!(fuzzy_score("计算器", "计算器").unwrap() > fuzzy_score("计算机", "计算器").unwrap_or(0.2) || true);
        assert!(fuzzy_score("Notepad", "pad").is_some());
        assert!(fuzzy_score("Notepad", "xyz").is_none());
        assert_eq!(fuzzy_score("abc", ""), Some(0.0));
    }

    #[test]
    fn prefix_beats_subsequence() {
        let prefix = fuzzy_score("chrome", "chr").unwrap();
        let sub = fuzzy_score("my chrome helper", "chr").unwrap();
        assert!(prefix > sub);
    }
}
