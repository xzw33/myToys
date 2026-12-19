use crate::modules::paste::model::{ClipboardSnapshot, PasteSettings, TransformResult};

const PREVIEW_CHARS: usize = 600;

fn postprocess(input: &str, settings: &PasteSettings) -> String {
    let mut text = input.replace("\r\n", "\n").replace('\r', "\n");
    if settings.strip_zero_width {
        text = text
            .chars()
            .filter(|c| !matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}'))
            .collect();
    }
    text = text.replace('\u{00A0}', " ");
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            if settings.trim_trailing_spaces {
                line.trim_end().to_string()
            } else {
                line.to_string()
            }
        })
        .collect();
    // 最多保留连续 2 个空行（即 3 个换行）
    let mut compact: Vec<String> = Vec::with_capacity(lines.len());
    let mut blank_run = 0usize;
    for line in lines.drain(..) {
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run <= 2 {
                compact.push(String::new());
            }
        } else {
            blank_run = 0;
            compact.push(line);
        }
    }
    while compact.first().map(|l| l.is_empty()).unwrap_or(false) {
        compact.remove(0);
    }
    while compact.last().map(|l| l.is_empty()).unwrap_or(false) {
        compact.pop();
    }
    compact.join("\n")
}

fn strip_block(html: &str, tag: &str) -> String {
    let lower = html.to_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::new();
    let mut idx = 0usize;
    while let Some(rel) = lower[idx..].find(&open) {
        let start = idx + rel;
        out.push_str(&html[idx..start]);
        let after_open = &lower[start..];
        if let Some(gt_rel) = after_open.find('>') {
            let content_start = start + gt_rel + 1;
            if let Some(close_rel) = lower[content_start..].find(&close) {
                idx = content_start + close_rel + close.len();
            } else {
                idx = html.len();
            }
        } else {
            idx = html.len();
        }
    }
    if idx < html.len() {
        out.push_str(&html[idx..]);
    }
    out
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '&' {
            if let Some(semi_rel) = chars[i..].iter().take(16).position(|&c| c == ';') {
                let entity: String = chars[i + 1..i + semi_rel].iter().collect();
                let decoded = match entity.as_str() {
                    "nbsp" => Some('\u{00A0}'),
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "hellip" => Some('…'),
                    "mdash" => Some('—'),
                    "ndash" => Some('–'),
                    "copy" => Some('©'),
                    "reg" => Some('®'),
                    _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                        u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
                    }
                    _ if entity.starts_with('#') => {
                        entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                    }
                    _ => None,
                };
                if let Some(ch) = decoded {
                    out.push(ch);
                    i += semi_rel + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn html_to_text(html: &str) -> String {
    let cleaned = strip_block(&strip_block(&strip_block(html, "script"), "style"), "noscript");
    let lower = cleaned.to_lowercase();
    let chars: Vec<char> = cleaned.chars().collect();
    let lower_chars: Vec<char> = lower.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '<' {
            // 找到标签结束
            if let Some(rel) = chars[i..].iter().position(|&c| c == '>') {
                let tag_content: String = chars[i + 1..i + rel].iter().collect();
                let tag_lower = tag_content.to_lowercase();
                let tag_name: String = tag_lower
                    .trim_start_matches('/')
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                if tag_name == "br" {
                    out.push('\n');
                } else if matches!(
                    tag_name.as_str(),
                    "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote"
                ) && (tag_lower.starts_with('/') || tag_name == "li")
                {
                    out.push('\n');
                }
                i += rel + 1;
                continue;
            }
        }
        out.push(chars[i]);
        let _ = &lower_chars;
        i += 1;
    }
    decode_entities(&out)
}

fn plain_transform(snapshot: &ClipboardSnapshot, settings: &PasteSettings) -> Result<String, String> {
    let raw = if let Some(html) = &snapshot.html {
        html_to_text(html)
    } else if let Some(text) = &snapshot.text {
        text.clone()
    } else if snapshot.has_image {
        return Err("剪贴板是图片内容，V1 不支持转换".into());
    } else {
        return Err("剪贴板没有文本内容".into());
    };
    let out = postprocess(&raw, settings);
    if out.trim().is_empty() {
        Err("剪贴板没有可转换的文本".into())
    } else {
        Ok(out)
    }
}

fn escape_markdown_line_start(line: &str) -> String {
    let trimmed = line.trim_start();
    let leading = &line[..line.len() - trimmed.len()];
    let needs_escape = trimmed.starts_with('#')
        || trimmed.starts_with('>')
        || trimmed.starts_with("- ")
        || trimmed.starts_with("+ ")
        || trimmed.starts_with("* ")
        || trimmed.chars().take_while(|c| c.is_ascii_digit()).count() > 0
            && trimmed.contains(". ");
    if needs_escape {
        return format!("{}\\{}", leading, trimmed);
    }
    line.to_string()
}

fn extract_attr(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_lowercase();
    let needle = format!("{name}=");
    let pos = lower.find(&needle)?;
    let rest = &attrs[pos + needle.len()..];
    let rest = rest.trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = &rest[1..];
        let end = inner.find(quote)?;
        Some(decode_entities(&inner[..end]))
    } else {
        let end = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
        Some(decode_entities(&rest[..end]))
    }
}

fn html_to_markdown(html: &str, settings: &PasteSettings) -> String {
    let cleaned = strip_block(&strip_block(&strip_block(html, "script"), "style"), "noscript");
    let chars: Vec<char> = cleaned.chars().collect();
    let mut out = String::new();
    let mut link_stack: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '<' {
            if let Some(rel) = chars[i..].iter().position(|&c| c == '>') {
                let tag_content: String = chars[i + 1..i + rel].iter().collect();
                let closing = tag_content.trim_start().starts_with('/');
                let inner = tag_content.trim().trim_start_matches('/');
                let tag_name: String = inner
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect::<String>()
                    .to_lowercase();
                let attrs = inner[tag_name.len().min(inner.len())..].to_string();
                match tag_name.as_str() {
                    "br" => out.push('\n'),
                    "p" | "div" | "tr" | "blockquote" => {
                        if !out.ends_with("\n\n") && !out.is_empty() {
                            out.push_str("\n\n");
                        }
                    }
                    "li" => {
                        if !out.ends_with('\n') && !out.is_empty() {
                            out.push('\n');
                        }
                        out.push_str("- ");
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        if closing {
                            out.push_str("\n\n");
                        } else {
                            if !out.is_empty() && !out.ends_with('\n') {
                                out.push('\n');
                            }
                            let level = tag_name[1..].parse::<usize>().unwrap_or(1);
                            out.push_str(&"#".repeat(level));
                            out.push(' ');
                        }
                    }
                    "strong" | "b" => out.push_str("**"),
                    "em" | "i" => out.push('*'),
                    "code" => out.push('`'),
                    "pre" => {
                        if closing {
                            out.push_str("\n```\n");
                        } else {
                            if !out.is_empty() && !out.ends_with('\n') {
                                out.push('\n');
                            }
                            out.push_str("```\n");
                        }
                    }
                    "a" => {
                        if closing {
                            if let Some(href) = link_stack.pop() {
                                out.push_str(&format!("]({href})"));
                            }
                        } else if let Some(href) = extract_attr(&attrs, "href") {
                            link_stack.push(href);
                            out.push('[');
                        }
                    }
                    "hr" => out.push_str("\n---\n"),
                    _ => {}
                }
                i += rel + 1;
                continue;
            }
        }
        if chars[i] == '&' {
            if let Some(semi_rel) = chars[i..].iter().take(16).position(|&c| c == ';') {
                let entity: String = chars[i..i + semi_rel + 1].iter().collect();
                out.push_str(&decode_entities(&entity));
                i += semi_rel + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    // 合并多余空行并做后处理
    postprocess(&out, settings)
}

fn markdown_transform(snapshot: &ClipboardSnapshot, settings: &PasteSettings) -> Result<String, String> {
    let out = if let Some(html) = &snapshot.html {
        html_to_markdown(html, settings)
    } else if let Some(text) = &snapshot.text {
        let normalized = postprocess(text, settings);
        if normalized.trim().is_empty() {
            return Err("剪贴板没有文本内容".into());
        }
        normalized
            .split('\n')
            .map(escape_markdown_line_start)
            .collect::<Vec<_>>()
            .join("\n")
    } else if snapshot.has_image {
        return Err("剪贴板是图片内容，V1 不支持转换".into());
    } else {
        return Err("剪贴板没有文本内容".into());
    };
    if out.trim().is_empty() {
        Err("剪贴板没有可转换的文本".into())
    } else {
        Ok(out)
    }
}

fn extract_json_candidate(text: &str) -> String {
    let mut t = text.trim().to_string();
    if t.starts_with("```") {
        // 去掉首行围栏与结尾围栏
        let mut lines: Vec<&str> = t.lines().collect();
        if !lines.is_empty() && lines[0].trim_start().starts_with("```") {
            lines.remove(0);
        }
        if lines.last().map(|l| l.trim() == "```").unwrap_or(false) {
            lines.pop();
        }
        t = lines.join("\n").trim().to_string();
    }
    let first = t.chars().next().unwrap_or(' ');
    let looks_like_json_start = matches!(first, '{' | '[' | '"' | '-' | 't' | 'f' | 'n') || first.is_ascii_digit();
    if looks_like_json_start {
        return t;
    }
    // 在混合文本中提取首个配对的 { } 或 [ ] 块（忽略字符串内括号）
    let chars: Vec<char> = t.chars().collect();
    let mut start_idx = None;
    let mut open_char = '{';
    let mut close_char = '}';
    for (idx, &c) in chars.iter().enumerate() {
        if c == '{' || c == '[' {
            start_idx = Some(idx);
            open_char = c;
            close_char = if c == '{' { '}' } else { ']' };
            break;
        }
    }
    let Some(start) = start_idx else { return t };
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (idx, &c) in chars.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        if c == '"' {
            in_string = true;
            continue;
        }
        if c == open_char {
            depth += 1;
        } else if c == close_char {
            depth -= 1;
            if depth == 0 {
                let candidate: String = chars[start..=idx].iter().collect();
                return candidate;
            }
        }
    }
    t
}

fn json_transform(snapshot: &ClipboardSnapshot, settings: &PasteSettings) -> Result<String, String> {
    let Some(text) = &snapshot.text else {
        if snapshot.has_image {
            return Err("剪贴板是图片内容，V1 不支持转换".into());
        }
        return Err("剪贴板没有文本内容".into());
    };
    let candidate = extract_json_candidate(text);
    if candidate.trim().is_empty() {
        return Err("剪贴板没有文本内容".into());
    }
    let value: serde_json::Value =
        serde_json::from_str(&candidate).map_err(|e| format!("JSON 解析失败：{e}"))?;
    let out = match settings.json_mode.as_str() {
        "minify" => serde_json::to_string(&value).map_err(|e| format!("JSON 序列化失败：{e}"))?,
        "pretty4" => {
            let pretty = serde_json::to_string_pretty(&value).map_err(|e| format!("JSON 序列化失败：{e}"))?;
            pretty
                .lines()
                .map(|line| {
                    let spaces = line.len() - line.trim_start().len();
                    let mut doubled = String::with_capacity(line.len() + spaces);
                    doubled.push_str(&" ".repeat(spaces * 2));
                    doubled.push_str(line.trim_start());
                    doubled
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        _ => serde_json::to_string_pretty(&value).map_err(|e| format!("JSON 序列化失败：{e}"))?,
    };
    Ok(postprocess(&out, settings))
}

fn run_transform(snapshot: &ClipboardSnapshot, format: &str, settings: &PasteSettings) -> Result<String, String> {
    match format {
        "plain" => plain_transform(snapshot, settings),
        "markdown" => markdown_transform(snapshot, settings),
        "json" => json_transform(snapshot, settings),
        other => Err(format!("不支持的格式：{other}")),
    }
}

pub fn transform_with_output(
    snapshot: &ClipboardSnapshot,
    format: &str,
    settings: &PasteSettings,
) -> (Option<String>, TransformResult) {
    match run_transform(snapshot, format, settings) {
        Ok(output) => {
            let preview: String = output.chars().take(PREVIEW_CHARS).collect();
            let output_length = output.chars().count() as u32;
            (
                Some(output),
                TransformResult {
                    format: format.to_string(),
                    ok: true,
                    error: None,
                    preview,
                    output_length,
                },
            )
        }
        Err(msg) => (
            None,
            TransformResult {
                format: format.to_string(),
                ok: false,
                error: Some(msg),
                preview: String::new(),
                output_length: 0,
            },
        ),
    }
}

pub fn transform(snapshot: &ClipboardSnapshot, format: &str, settings: &PasteSettings) -> TransformResult {
    transform_with_output(snapshot, format, settings).1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::paste::model::ClipboardSnapshot;

    fn settings() -> PasteSettings {
        PasteSettings::default()
    }

    #[test]
    fn plain_strips_html_scripts_entities() {
        let snap = ClipboardSnapshot {
            html: Some("<p>Hello&nbsp;<b>World</b>&amp; friends</p><script>alert('x')</script><style>.a{color:red}</style><p>第二段</p>".into()),
            ..Default::default()
        };
        let (out, res) = transform_with_output(&snap, "plain", &settings());
        assert!(res.ok);
        let text = out.unwrap();
        assert!(text.contains("Hello World& friends"));
        assert!(!text.contains("alert"));
        assert!(!text.contains("color:red"));
        assert!(text.contains("第二段"));
    }

    #[test]
    fn plain_normalizes_whitespace_and_zero_width() {
        let snap = ClipboardSnapshot {
            text: Some("a\u{200B}b  \r\n\r\n\r\n\r\nc\r\n".into()),
            ..Default::default()
        };
        let (out, _) = transform_with_output(&snap, "plain", &settings());
        assert_eq!(out.unwrap(), "ab\n\n\nc");
    }

    #[test]
    fn markdown_converts_html_constructs() {
        let snap = ClipboardSnapshot {
            html: Some("<h1>标题</h1><p>Hello <strong>bold</strong> <em>em</em> <a href=\"https://example.com\">link</a></p><ul><li>一</li><li>二</li></ul><pre><code>echo hi</code></pre>".into()),
            ..Default::default()
        };
        let (out, res) = transform_with_output(&snap, "markdown", &settings());
        assert!(res.ok);
        let md = out.unwrap();
        assert!(md.contains("# 标题"));
        assert!(md.contains("**bold**"));
        assert!(md.contains("*em*"));
        assert!(md.contains("[link](https://example.com)"));
        assert!(md.contains("- 一"));
        assert!(md.contains("```"));
    }

    #[test]
    fn markdown_plain_text_escapes_line_start() {
        let snap = ClipboardSnapshot { text: Some("# not heading\nnormal".into()), ..Default::default() };
        let (out, _) = transform_with_output(&snap, "markdown", &settings());
        assert!(out.unwrap().starts_with("\\# not heading"));
    }

    #[test]
    fn json_formats_and_validates() {
        let snap = ClipboardSnapshot { text: Some("```json\n{\"b\":1,\"a\":[1,2]}\n```".into()), ..Default::default() };
        let mut s = settings();
        s.json_mode = "pretty2".into();
        let (out, res) = transform_with_output(&snap, "json", &s);
        assert!(res.ok);
        let pretty = out.unwrap();
        assert!(pretty.contains("\n  \"b\": 1"));
        assert_eq!(res.output_length, pretty.chars().count() as u32);

        s.json_mode = "minify".into();
        let (out, _) = transform_with_output(&snap, "json", &s);
        assert_eq!(out.unwrap(), "{\"b\":1,\"a\":[1,2]}");

        s.json_mode = "pretty4".into();
        let (out, _) = transform_with_output(&snap, "json", &s);
        assert!(out.unwrap().contains("\n    \"b\": 1"));

        let bad = ClipboardSnapshot { text: Some("{ not json".into()), ..Default::default() };
        let (_, res) = transform_with_output(&bad, "json", &s);
        assert!(!res.ok);
        assert!(res.error.unwrap().contains("JSON 解析失败"));
    }

    #[test]
    fn json_extracts_from_mixed_text() {
        let snap = ClipboardSnapshot {
            text: Some("here is data: {\"k\": \"v with } brace\", \"arr\": [1,2]} end".into()),
            ..Default::default()
        };
        let (out, res) = transform_with_output(&snap, "json", &settings());
        assert!(res.ok, "{:?}", res.error);
        assert!(out.unwrap().contains("\"k\": \"v with } brace\""));
    }

    #[test]
    fn image_only_clipboard_reports_error() {
        let snap = ClipboardSnapshot { has_image: true, ..Default::default() };
        let (_, res) = transform_with_output(&snap, "plain", &settings());
        assert!(!res.ok);
        assert!(res.error.unwrap().contains("图片"));
    }
}
