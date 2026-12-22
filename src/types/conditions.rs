//! The small part of Wallpaper Engine's `condition` language that authors use to show or
//! hide a property: `name.value`, literals, comparisons, `!`, `&&`, `||` and parentheses.

/// `None` when the rule uses anything else, or names a property that is not known.
pub fn evaluate(rule: &str, value_of: &dyn Fn(&str) -> Option<String>) -> Option<bool> {
    let tokens = tokenize(rule)?;
    let mut parser = Parser { tokens: &tokens, at: 0, value_of };
    let result = parser.any()?;
    (parser.at == tokens.len()).then(|| truthy(&result))
}

#[derive(Debug, PartialEq)]
enum Token {
    Word(String),
    Text(String),
    Symbol(&'static str),
}

fn tokenize(rule: &str) -> Option<Vec<Token>> {
    // Longest first, so `===` is not read as `==` and `=`.
    const SYMBOLS: [&str; 13] = ["===", "!==", "==", "!=", "<=", ">=", "&&", "||", "<", ">", "!", "(", ")"];
    let mut tokens = Vec::new();
    let mut rest = rule.trim().trim_end_matches(';');
    while !rest.is_empty() {
        rest = rest.trim_start();
        if let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) {
            tokens.push(Token::Symbol(symbol));
            rest = &rest[symbol.len()..];
        } else if let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
            let end = rest[1..].find(quote)?;
            tokens.push(Token::Text(rest[1..=end].to_string()));
            rest = &rest[end + 2..];
        } else {
            let end = rest.find(|c: char| !(c.is_alphanumeric() || "_.-".contains(c))).unwrap_or(rest.len());
            if end == 0 {
                return None;
            }
            tokens.push(Token::Word(rest[..end].to_string()));
            rest = &rest[end..];
        }
    }
    Some(tokens)
}

/// Booleans are stored as `1` and `0`.
fn truthy(value: &str) -> bool {
    !matches!(value, "" | "0" | "false")
}

fn flag(on: bool) -> String {
    if on { "1" } else { "0" }.to_string()
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    value_of: &'a dyn Fn(&str) -> Option<String>,
}

impl Parser<'_> {
    fn take(&mut self, symbol: &str) -> bool {
        let found = matches!(self.tokens.get(self.at), Some(Token::Symbol(s)) if *s == symbol);
        self.at += usize::from(found);
        found
    }

    fn any(&mut self) -> Option<String> {
        let mut left = self.all()?;
        while self.take("||") {
            let right = self.all()?;
            left = flag(truthy(&left) || truthy(&right));
        }
        Some(left)
    }

    fn all(&mut self) -> Option<String> {
        let mut left = self.comparison()?;
        while self.take("&&") {
            let right = self.comparison()?;
            left = flag(truthy(&left) && truthy(&right));
        }
        Some(left)
    }

    fn comparison(&mut self) -> Option<String> {
        let left = self.single()?;
        let Some(&Token::Symbol(op @ ("==" | "===" | "!=" | "!==" | "<" | ">" | "<=" | ">="))) = self.tokens.get(self.at)
        else {
            return Some(left);
        };
        self.at += 1;
        let right = self.single()?;
        let numbers = left.parse::<f64>().ok().zip(right.parse::<f64>().ok());
        let equal = numbers.map_or(left == right, |(a, b)| a == b);
        Some(flag(match op {
            "==" | "===" => equal,
            "!=" | "!==" => !equal,
            "<" => numbers.map(|(a, b)| a < b)?,
            ">" => numbers.map(|(a, b)| a > b)?,
            "<=" => numbers.map(|(a, b)| a <= b)?,
            _ => numbers.map(|(a, b)| a >= b)?,
        }))
    }

    fn single(&mut self) -> Option<String> {
        if self.take("!") {
            return Some(flag(!truthy(&self.single()?)));
        }
        if self.take("(") {
            let inner = self.any()?;
            return self.take(")").then_some(inner);
        }
        let token = self.tokens.get(self.at)?;
        self.at += 1;
        match token {
            Token::Text(text) => Some(text.clone()),
            Token::Word(word) if word == "true" => Some(flag(true)),
            Token::Word(word) if word == "false" => Some(flag(false)),
            Token::Word(word) if word.parse::<f64>().is_ok() => Some(word.clone()),
            Token::Word(word) => (self.value_of)(word.strip_suffix(".value")?),
            Token::Symbol(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::evaluate;

    #[test]
    fn evaluates_the_usual_rules() {
        let value_of = |name: &str| match name {
            "on" => Some("1".to_string()),
            "mode" => Some("2".to_string()),
            _ => None,
        };
        let check = |rule| evaluate(rule, &value_of);
        assert_eq!(check("on.value"), Some(true));
        assert_eq!(check("!on.value"), Some(false));
        assert_eq!(check("on.value == true && mode.value === '2'"), Some(true));
        assert_eq!(check("(mode.value > 2 || mode.value != 2)"), Some(false));
        assert_eq!(check("missing.value"), None);
        assert_eq!(check("Math.max(1, 2)"), None);
        assert_eq!(check("é == 1 &"), None);
    }
}
