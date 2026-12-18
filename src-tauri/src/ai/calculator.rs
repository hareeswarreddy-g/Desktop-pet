/// Safe pure-Rust mathematical expression & unit conversion evaluator.
pub fn evaluate_math_or_unit(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();

    // 1. Unit conversions ("convert 5 km to miles", "72 f to c", etc.)
    if let Some(conv) = try_unit_conversion(&lower) {
        return Some(conv);
    }

    // 2. Natural percentage phrasing ("15% of 2400", "2400 + 18%")
    if let Some(pct) = try_percentage_phrase(&lower) {
        return Some(pct);
    }

    // 3. Strip conversational prefixes
    let mut expr_str = lower.as_str();
    for prefix in [
        "calculate ",
        "calc ",
        "compute ",
        "evaluate ",
        "what is ",
        "what's ",
        "whats ",
        "solve ",
        "math ",
        "=",
    ] {
        if let Some(rest) = expr_str.strip_prefix(prefix) {
            expr_str = rest.trim();
        }
    }
    expr_str = expr_str.trim_end_matches(&['?', '!', '.', ' '][..]);
    if expr_str.is_empty() || !expr_str.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }

    let tokens = tokenize(expr_str)?;
    let mut parser = Parser { tokens: &tokens, pos: 0 };
    let val = parser.parse_expr()?;
    if parser.pos != parser.tokens.len() || !val.is_finite() {
        return None;
    }
    Some(format!("{expr_str} = {}", format_num(val)))
}

fn format_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e14 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.6}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn try_percentage_phrase(s: &str) -> Option<String> {
    // Pattern: "<X>% of <Y>"
    let clean = s
        .trim_start_matches("what is ")
        .trim_start_matches("calculate ")
        .trim_start_matches("calc ")
        .trim_end_matches('?')
        .trim();

    if let Some(idx) = clean.find("% of ") {
        let left = clean[..idx].trim().parse::<f64>().ok()?;
        let right = clean[idx + 5..].trim().parse::<f64>().ok()?;
        let ans = (left / 100.0) * right;
        return Some(format!("{left}% of {right} = {}", format_num(ans)));
    }
    None
}

fn try_unit_conversion(s: &str) -> Option<String> {
    let cleaned = s
        .trim_start_matches("convert ")
        .trim_end_matches('?')
        .replace(" in ", " to ");
    let parts: Vec<&str> = cleaned.split(" to ").collect();
    if parts.len() != 2 {
        return None;
    }
    let left_tokens: Vec<&str> = parts[0].split_whitespace().collect();
    if left_tokens.len() < 2 {
        return None;
    }
    let val: f64 = left_tokens[0].parse().ok()?;
    let from = normalize_unit(left_tokens[1]);
    let to = normalize_unit(parts[1].split_whitespace().next()?);

    let converted = match (from, to) {
        ("km", "mi") => Some(val * 0.621371),
        ("mi", "km") => Some(val / 0.621371),
        ("m", "ft") => Some(val * 3.28084),
        ("ft", "m") => Some(val / 3.28084),
        ("cm", "in") => Some(val / 2.54),
        ("in", "cm") => Some(val * 2.54),
        ("kg", "lb") => Some(val * 2.20462),
        ("lb", "kg") => Some(val / 2.20462),
        ("c", "f") => Some(val * 9.0 / 5.0 + 32.0),
        ("f", "c") => Some((val - 32.0) * 5.0 / 9.0),
        ("gb", "mb") => Some(val * 1024.0),
        ("mb", "gb") => Some(val / 1024.0),
        ("hr", "min") => Some(val * 60.0),
        ("min", "hr") => Some(val / 60.0),
        _ => None,
    }?;
    Some(format!("{val} {from} = {} {to}", format_num(converted)))
}

fn normalize_unit(u: &str) -> &str {
    match u {
        "km" | "kms" | "kilometer" | "kilometers" => "km",
        "mi" | "mile" | "miles" => "mi",
        "m" | "meter" | "meters" => "m",
        "ft" | "foot" | "feet" => "ft",
        "cm" | "centimeter" | "centimeters" => "cm",
        "in" | "inch" | "inches" => "in",
        "kg" | "kgs" | "kilogram" | "kilograms" => "kg",
        "lb" | "lbs" | "pound" | "pounds" => "lb",
        "c" | "celsius" | "degc" => "c",
        "f" | "fahrenheit" | "degf" => "f",
        "gb" | "gigabyte" | "gigabytes" => "gb",
        "mb" | "megabyte" | "megabytes" => "mb",
        "h" | "hr" | "hrs" | "hour" | "hours" => "hr",
        "min" | "mins" | "minute" | "minutes" => "min",
        other => other,
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Mul,
    Div,
    Mod,
    Pow,
    LParen,
    RParen,
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = s.replace('×', "*").replace('÷', "/").chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num: f64 = chars[start..i].iter().collect::<String>().parse().ok()?;
            out.push(Tok::Num(num));
            continue;
        }
        if ch.is_ascii_alphabetic() {
            let start = i;
            i += 1;
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let id: String = chars[start..i].iter().collect();
            if id == "pi" {
                out.push(Tok::Num(std::f64::consts::PI));
            } else if id == "e" {
                out.push(Tok::Num(std::f64::consts::E));
            } else if id == "x" {
                out.push(Tok::Mul);
            } else {
                out.push(Tok::Ident(id));
            }
            continue;
        }
        match ch {
            '+' => out.push(Tok::Plus),
            '-' => out.push(Tok::Minus),
            '*' => out.push(Tok::Mul),
            '/' => out.push(Tok::Div),
            '%' => out.push(Tok::Mod),
            '^' => out.push(Tok::Pow),
            '(' => out.push(Tok::LParen),
            ')' => out.push(Tok::RParen),
            _ => return None,
        }
        i += 1;
    }
    Some(out)
}

struct Parser<'a> {
    tokens: &'a [Tok],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut lhs = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Plus => {
                    self.pos += 1;
                    lhs += self.parse_term()?;
                }
                Tok::Minus => {
                    self.pos += 1;
                    lhs -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut lhs = self.parse_power()?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Mul => {
                    self.pos += 1;
                    lhs *= self.parse_power()?;
                }
                Tok::Div => {
                    self.pos += 1;
                    let rhs = self.parse_power()?;
                    if rhs.abs() < 1e-15 {
                        return None;
                    }
                    lhs /= rhs;
                }
                Tok::Mod => {
                    self.pos += 1;
                    let rhs = self.parse_power()?;
                    if rhs.abs() < 1e-15 {
                        return None;
                    }
                    lhs %= rhs;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Tok::Pow)) {
            self.pos += 1;
            let exp = self.parse_power()?;
            return Some(base.powf(exp));
        }
        Some(base)
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(Tok::Minus) => {
                self.pos += 1;
                Some(-self.parse_unary()?)
            }
            Some(Tok::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        match self.peek()?.clone() {
            Tok::Num(n) => {
                self.pos += 1;
                Some(n)
            }
            Tok::LParen => {
                self.pos += 1;
                let v = self.parse_expr()?;
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    return None;
                }
                self.pos += 1;
                Some(v)
            }
            Tok::Ident(fn_name) => {
                self.pos += 1;
                if !matches!(self.peek(), Some(Tok::LParen)) {
                    return None;
                }
                self.pos += 1;
                let arg = self.parse_expr()?;
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    return None;
                }
                self.pos += 1;
                match fn_name.as_str() {
                    "sqrt" => Some(arg.sqrt()),
                    "abs" => Some(arg.abs()),
                    "round" => Some(arg.round()),
                    "floor" => Some(arg.floor()),
                    "ceil" => Some(arg.ceil()),
                    "sin" => Some(arg.to_radians().sin()),
                    "cos" => Some(arg.to_radians().cos()),
                    "tan" => Some(arg.to_radians().tan()),
                    "ln" => Some(arg.ln()),
                    "log" => Some(arg.log10()),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::evaluate_math_or_unit;

    #[test]
    fn evaluates_math_and_percentages() {
        assert_eq!(evaluate_math_or_unit("(45 + 15) * 2").as_deref(), Some("(45 + 15) * 2 = 120"));
        assert_eq!(evaluate_math_or_unit("15% of 2400").as_deref(), Some("15% of 2400 = 360"));
        assert_eq!(evaluate_math_or_unit("sqrt(144) + 10").as_deref(), Some("sqrt(144) + 10 = 22"));
    }

    #[test]
    fn evaluates_unit_conversions() {
        let km_mi = evaluate_math_or_unit("convert 10 km to miles").unwrap();
        assert!(km_mi.contains("6.21371 mi"));
        assert_eq!(evaluate_math_or_unit("2 gb to mb").as_deref(), Some("2 gb = 2048 mb"));
    }
}
