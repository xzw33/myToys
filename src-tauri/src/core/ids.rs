use rand::Rng;

const CHARSET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// 生成 {prefix}{10 位 [0-9A-Za-z]}
pub fn gen_id(prefix: &str) -> String {
    let mut rng = rand::rng();
    let mut s = String::with_capacity(prefix.len() + 10);
    s.push_str(prefix);
    for _ in 0..10 {
        let idx = rng.random_range(0..CHARSET.len());
        s.push(CHARSET[idx] as char);
    }
    s
}

pub fn new_workspace_id() -> String {
    gen_id("ws_")
}

pub fn new_action_id() -> String {
    gen_id("a_")
}

pub fn new_run_id() -> String {
    gen_id("r_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_format() {
        for (prefix, id) in [("ws_", new_workspace_id()), ("a_", new_action_id()), ("r_", new_run_id())] {
            assert!(id.starts_with(prefix));
            let rest = &id[prefix.len()..];
            assert_eq!(rest.chars().count(), 10);
            assert!(rest.chars().all(|c| c.is_ascii_alphanumeric()));
        }
    }
}
