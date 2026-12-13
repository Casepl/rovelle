pub fn valid_revision(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Parse one journal-replay output line for the expected application/environment.
pub fn parse_assignment<'a>(line: &'a str, expected: &str) -> Result<&'a str, String> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let invalid = || "неверный формат назначения".to_string();
    let (target, id) = line.split_once(' ').ok_or_else(invalid)?;
    let (app, env) = target.split_once('/').ok_or_else(invalid)?;
    if app.is_empty()
        || env.is_empty()
        || env.contains('/')
        || target.contains(char::is_whitespace)
        || id.is_empty()
        || id.contains(char::is_whitespace)
    {
        return Err(invalid());
    }
    if target != expected {
        return Err(format!("ожидалось {expected}, получено {target}"));
    }
    if !valid_revision(id) {
        return Err("неверный ID ревизии".into());
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "799484352c735c4a492bf4bc69d62c0e3e75a446a93f88350f7674fa553b258c";
    const LOCAL: &str = "demo/local";

    #[test]
    fn assignment_local() {
        let line = format!("{LOCAL} {ID}\n");
        assert_eq!(parse_assignment(&line, LOCAL).unwrap(), ID);
    }

    #[test]
    fn assignment_foreign() {
        for target in ["demo/prod", "other/local", "demo/local2"] {
            assert_eq!(
                parse_assignment(&format!("{target} {ID}\n"), LOCAL).unwrap_err(),
                format!("ожидалось {LOCAL}, получено {target}")
            );
        }
    }

    #[test]
    fn assignment_without_newline() {
        assert_eq!(
            parse_assignment(&format!("{LOCAL} {ID}"), LOCAL).unwrap(),
            ID
        );
    }

    fn assert_bad_format(line: &str) {
        assert_eq!(
            parse_assignment(line, LOCAL).unwrap_err(),
            "неверный формат назначения"
        );
    }

    #[test]
    fn assignment_missing_field() {
        for line in ["", LOCAL, "demo/local ", "demo/local\n", "demo/local  abc"] {
            assert_bad_format(line);
        }
    }

    #[test]
    fn assignment_extra_field() {
        assert_bad_format(&format!("{LOCAL} {ID} extra"));
    }

    #[test]
    fn assignment_multiple_lines() {
        let line = format!("{LOCAL} {ID}\n");
        assert_bad_format(&format!("{line}{line}"));
        assert_bad_format(&format!("{line}\n"));
    }

    #[test]
    fn assignment_invalid_revision() {
        for id in [
            "abc".to_string(),
            ID.to_uppercase(),
            "g".repeat(64),
            "0".repeat(65),
        ] {
            assert_eq!(
                parse_assignment(&format!("{LOCAL} {id}"), LOCAL).unwrap_err(),
                "неверный ID ревизии"
            );
        }
    }
}
