/// 轻量计算器：只支持 + - * / % ^、括号、小数与一元正负号；不使用任何 eval。
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    LParen,
    RParen,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '%' => {
                tokens.push(Token::Percent);
                i += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            _ if c.is_ascii_digit() || c == '.' => {
                let start = i;
                let mut seen_dot = false;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    if chars[i] == '.' {
                        if seen_dot {
                            return Err("表达式无效".into());
                        }
                        seen_dot = true;
                    }
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                if s == "." {
                    return Err("表达式无效".into());
                }
                let n: f64 = s.parse().map_err(|_| "表达式无效".to_string())?;
                tokens.push(Token::Num(n));
            }
            _ => return Err(format!("无法识别的字符：{c}")),
        }
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        let mut left = self.parse_term()?;
        loop {
            match self.peek() {
                Some(Token::Plus) => {
                    self.next();
                    left += self.parse_term()?;
                }
                Some(Token::Minus) => {
                    self.next();
                    left -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Token::Star) => {
                    self.next();
                    left *= self.parse_unary()?;
                }
                Some(Token::Slash) => {
                    self.next();
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return Err("除数不能为 0".into());
                    }
                    left /= rhs;
                }
                Some(Token::Percent) => {
                    self.next();
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return Err("除数不能为 0".into());
                    }
                    left %= rhs;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Token::Minus) => {
                self.next();
                Ok(-self.parse_unary()?)
            }
            Some(Token::Plus) => {
                self.next();
                self.parse_unary()
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<f64, String> {
        let base = self.parse_primary()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.next();
            let exp = self.parse_unary()?; // 右结合，且允许 2^-3
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_primary(&mut self) -> Result<f64, String> {
        match self.next() {
            Some(Token::Num(n)) => Ok(n),
            Some(Token::LParen) => {
                let v = self.parse_expr()?;
                match self.next() {
                    Some(Token::RParen) => Ok(v),
                    _ => Err("括号不匹配".into()),
                }
            }
            _ => Err("表达式无效".into()),
        }
    }
}

pub fn format_number(v: f64) -> String {
    if !v.is_finite() {
        return "NaN".into();
    }
    if v == 0.0 {
        return "0".into();
    }
    if (v - v.round()).abs() < 1e-10 && v.abs() < 1e15 {
        return format!("{}", v.round() as i64);
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

/// 求值，返回格式化结果；失败返回错误说明（前端展示为「表达式无效」）
pub fn eval(expression: &str) -> Result<String, String> {
    let trimmed = expression.trim();
    if trimmed.is_empty() {
        return Err("表达式为空".into());
    }
    if trimmed.len() > 128 {
        return Err("表达式过长".into());
    }
    let tokens = tokenize(trimmed)?;
    if tokens.is_empty() {
        return Err("表达式无效".into());
    }
    let mut parser = Parser { tokens, pos: 0 };
    let value = parser.parse_expr()?;
    if parser.pos < parser.tokens.len() {
        return Err("表达式无效".into());
    }
    if !value.is_finite() {
        return Err("结果无效".into());
    }
    Ok(format_number(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_precedence_and_parentheses() {
        assert_eq!(eval("1+2*3").unwrap(), "7");
        assert_eq!(eval("(1+2)*3").unwrap(), "9");
        assert_eq!(eval("10/4").unwrap(), "2.5");
        assert_eq!(eval("2^3^2").unwrap(), "512");
        assert_eq!(eval("-3 + +5").unwrap(), "2");
        assert_eq!(eval("17 % 5").unwrap(), "2");
        assert_eq!(eval("2^-2").unwrap(), "0.25");
        assert_eq!(eval("2 * -3").unwrap(), "-6");
        assert_eq!(eval("0.1 + 0.2").unwrap(), "0.3");
    }

    #[test]
    fn invalid_expressions_are_rejected() {
        assert!(eval("").is_err());
        assert!(eval("1/0").is_err());
        assert!(eval("(1+2").is_err());
        assert!(eval("1+").is_err());
        assert!(eval("1..2").is_err());
        assert!(eval("abc").is_err());
        assert!(eval("1e999999").is_err());
    }
}
