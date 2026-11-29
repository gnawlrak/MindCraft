fn take_group(chars: &[char], i: &mut usize) -> String {
    while *i < chars.len() && chars[*i].is_whitespace() {
        *i += 1;
    }
    if *i >= chars.len() {
        return String::new();
    }
    if chars[*i] == '{' {
        *i += 1;
        let mut depth = 1usize;
        let start = *i;
        while *i < chars.len() && depth > 0 {
            match chars[*i] {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth > 0 {
                *i += 1;
            }
        }
        let s: String = chars[start..*i].iter().collect();
        if *i < chars.len() && chars[*i] == '}' {
            *i += 1;
        }
        s
    } else {
        let ch = chars[*i];
        *i += 1;
        ch.to_string()
    }
}

fn sup_char(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴',
        '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', '9' => '⁹',
        '+' => '⁺', '-' => '⁻', '=' => '⁼', '(' => '⁽', ')' => '⁾',
        'n' => 'ⁿ', 'i' => 'ⁱ',
        _ => return None,
    })
}

fn sub_char(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '₀', '1' => '₁', '2' => '₂', '3' => '₃', '4' => '₄',
        '5' => '₅', '6' => '₆', '7' => '₇', '8' => '₈', '9' => '₉',
        '+' => '₊', '-' => '₋', '=' => '₌', '(' => '₍', ')' => '₎',
        'a' => 'ₐ', 'e' => 'ₑ', 'i' => 'ᵢ', 'n' => 'ₙ', 'o' => 'ₒ', 'x' => 'ₓ',
        _ => return None,
    })
}

fn symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "alpha" => "α", "beta" => "β", "gamma" => "γ", "delta" => "δ", "epsilon" => "ε",
        "zeta" => "ζ", "eta" => "η", "theta" => "θ", "iota" => "ι", "kappa" => "κ",
        "lambda" => "λ", "mu" => "μ", "nu" => "ν", "xi" => "ξ", "pi" => "π",
        "rho" => "ρ", "sigma" => "σ", "tau" => "τ", "phi" => "φ", "chi" => "χ",
        "psi" => "ψ", "omega" => "ω",
        "Alpha" => "Α", "Beta" => "Β", "Gamma" => "Γ", "Delta" => "Δ", "Theta" => "Θ",
        "Lambda" => "Λ", "Pi" => "Π", "Sigma" => "Σ", "Phi" => "Φ", "Omega" => "Ω",
        "sum" => "∑", "prod" => "∏", "int" => "∫", "infty" => "∞", "pm" => "±",
        "times" => "×", "div" => "÷", "cdot" => "·", "le" | "leq" => "≤", "ge" | "geq" => "≥",
        "ne" | "neq" => "≠", "approx" => "≈", "equiv" => "≡",
        "rightarrow" | "to" => "→", "leftarrow" => "←", "Rightarrow" => "⇒", "Leftarrow" => "⇐",
        "forall" => "∀", "exists" => "∃", "in" => "∈", "notin" => "∉",
        "subset" => "⊂", "subseteq" => "⊆", "cup" => "∪", "cap" => "∩",
        "partial" => "∂", "nabla" => "∇", "degree" => "°",
        _ => return None,
    })
}

pub fn format_latex(expr: &str) -> String {
    let chars: Vec<char> = expr.trim().chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                i += 1;
                let start = i;
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let cmd: String = chars[start..i].iter().collect();
                match cmd.as_str() {
                    "frac" => {
                        let a = format_latex(&take_group(&chars, &mut i));
                        let b = format_latex(&take_group(&chars, &mut i));
                        out.push_str(&format!("({a})/({b})"));
                    }
                    "sqrt" => {
                        let a = format_latex(&take_group(&chars, &mut i));
                        out.push_str(&format!("√({a})"));
                    }
                    _ => {
                        if let Some(sym) = symbol(&cmd) {
                            out.push_str(sym);
                        } else if !cmd.is_empty() {
                            out.push_str(&cmd);
                        }
                    }
                }
            }
            '^' => {
                i += 1;
                let grp = format_latex(&take_group(&chars, &mut i));
                if grp.chars().all(|c| sup_char(c).is_some()) {
                    for c in grp.chars() { out.push(sup_char(c).unwrap()); }
                } else {
                    out.push('^');
                    out.push_str(&grp);
                }
            }
            '_' => {
                i += 1;
                let grp = format_latex(&take_group(&chars, &mut i));
                if grp.chars().all(|c| sub_char(c).is_some()) {
                    for c in grp.chars() { out.push(sub_char(c).unwrap()); }
                } else {
                    out.push('_');
                    out.push_str(&grp);
                }
            }
            '{' | '}' => i += 1,
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_common_latex_expressions() {
        assert_eq!(format_latex(r"\frac{a^2 + b^2}{c}"), "(a² + b²)/(c)");
        assert_eq!(format_latex(r"\sqrt{x_1 + \pi} \ge 0"), "√(x₁ + π) ≥ 0");
        assert_eq!(format_latex(r"\sum_{i=1}^n x_i \to \infty"), "∑ᵢ₌₁ⁿ xᵢ → ∞");
    }
}
