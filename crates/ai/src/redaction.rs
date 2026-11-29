//! Pattern assistance only; unlabelled names and contextual identifiers need review.
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Redacted {
    pub text: String,
    pub replacements: usize,
}
pub fn redact(text: &str, manual: &str) -> Result<Redacted, String> {
    if text.len() > crate::MAX_TEXT || manual.len() > 8192 {
        return Err("Choose fewer passages or shorter redaction entries.".into());
    }
    let mut output = text.to_owned();
    let mut count = 0;
    // Longest literal first prevents a shorter name exposing part of a longer one.
    let mut terms: Vec<_> = manual
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    terms.sort_by_key(|s| std::cmp::Reverse(s.len()));
    terms.dedup();
    for (term_index, term) in terms.iter().enumerate() {
        if term.chars().count() < 2 {
            return Err("Each manual redaction must contain at least two characters.".into());
        }
        let pattern = Regex::new(&format!("(?i){}", regex::escape(term)))
            .map_err(|_| "Invalid redaction entry.")?;
        count += pattern.find_iter(&output).count();
        output = pattern
            .replace_all(&output, format!("[REDACTED_{}]", term_index + 1))
            .into_owned();
    }
    for (kind, pattern) in [
        (
            "EMAIL",
            r"(?i)\b[A-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[A-Z0-9](?:[A-Z0-9.-]*[A-Z0-9])?\.[A-Z]{2,63}\b",
        ),
        ("PHONE", r"(?:\+63[ -]?9|\b09)\d{2}[ -]?\d{3}[ -]?\d{4}\b"),
        (
            "IDENTIFIER",
            r"(?im)\b(?:TIN|SSS|PhilHealth|Pag-IBIG)\s*(?:no\.?|number|ID)?\s*[:#=-]\s*\d(?:[ -]*\d){6,14}\b",
        ),
        (
            "IDENTIFIER",
            r"(?im)\b(?:UMID|passport|employee\s*(?:ID|number))\s*(?:no\.?|number)?\s*[:#=-]\s*[A-Z0-9][A-Z0-9-]{3,30}\b",
        ),
        (
            "NAME",
            r"(?im)\b(?:employee name|employer name|full name|name of employee|name of employer)\s*:\s*[^\r\n;]{2,100}",
        ),
    ] {
        let regex =
            Regex::new(pattern).map_err(|_| "The local redaction pattern is unavailable.")?;
        let replaced = regex.replace_all(&output, |_: &regex::Captures<'_>| {
            count += 1;
            format!("[{kind}_{count}]")
        });
        output = replaced.into_owned();
    }
    Ok(Redacted {
        text: output,
        replacements: count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_literals_ids_contacts_and_numeric_terms_remain_distinct() {
        let result=redact("Employee name: José Dela Cruz\nTIN: 123-456-789\nContact: juan@example.ph, +63 917 123 4567\nJosé earns 8 hours; overtime is 25 percent.","José\nJosé Dela Cruz").unwrap();
        assert!(!result.text.contains("José"));
        assert!(!result.text.contains("123-456"));
        assert!(!result.text.contains("example.ph"));
        assert!(!result.text.contains("917 123"));
        assert!(result.text.contains("8 hours; overtime is 25 percent"));
        assert!(result.replacements >= 4);
        assert!(redact("text", "a").is_err());
    }
    #[test]
    fn contribution_rates_are_not_mistaken_for_account_identifiers() {
        let facts = "SSS: 15 percent; PhilHealth: 5 percent; Pag-IBIG: 2 percent";
        assert_eq!(redact(facts, "").unwrap().text, facts);
        let text = redact(
            "SSS: 12-3456789-0\nEmployee ID: EMP0042\nPassport: P1234567",
            "",
        )
        .unwrap();
        assert_eq!(text.replacements, 3);
        assert!(
            !text.text.contains("3456789")
                && !text.text.contains("EMP0042")
                && !text.text.contains("P1234567")
        );
    }
    #[test]
    fn unlabelled_names_are_not_promised_as_automatically_redacted() {
        assert_eq!(
            redact("Maria works eight hours.", "").unwrap().text,
            "Maria works eight hours."
        );
        assert!(
            !redact("Maria works eight hours.", "Maria")
                .unwrap()
                .text
                .contains("Maria")
        );
    }
}
