use indexmap::IndexMap;
use regex::Regex;
use std::collections::{BTreeSet, HashSet};
use std::sync::OnceLock;

use crate::ir::{
    sanitize_id, ArtifactConfig, Concurrency, EnvValue, EnvironmentConfig, IncludeRef, Job,
    ManualInput, MatrixStrategy, PipelineIr, Step, StepKind, Trigger,
};
use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};
use crate::parsers::ParseOutput;
use crate::secrets::{find_secret_token_patterns, is_sensitive_key};
use crate::yaml_safe::LineIndex;

struct JenkinsRegexes {
    library_block: Regex,
    node_or_scripted: Regex,
    stage_call: Regex,
    groovy_def: Regex,
    env_dot_assign: Regex,
    def_assign: Regex,
    cred_func: Regex,
    cred_id_named: Regex,
    named_arg_int: Regex,
}

fn jregex() -> &'static JenkinsRegexes {
    static RE: OnceLock<JenkinsRegexes> = OnceLock::new();
    RE.get_or_init(|| JenkinsRegexes {
        library_block: Regex::new(r"@Library\s*\(([^)]*)\)").unwrap(),
        node_or_scripted: Regex::new(r"\bnode\s*(?:\([^)]*\))?\s*\{").unwrap(),
        stage_call: Regex::new(r#"\bstage\s*\(\s*['"]"#).unwrap(),
        groovy_def: Regex::new(r"(?m)^\s*def\s+[A-Za-z_][A-Za-z0-9_]*\b").unwrap(),
        env_dot_assign: Regex::new(
            r#"\benv\.([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(?:'([^'\n]*)'|"([^"\n]*)")"#,
        )
        .unwrap(),
        def_assign: Regex::new(
            r#"\bdef\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(?:'([^'\n]*)'|"([^"\n]*)")"#,
        )
        .unwrap(),
        cred_func: Regex::new(r#"credentials\s*\(\s*['"]([^'"]+)['"]\s*\)"#).unwrap(),
        cred_id_named: Regex::new(r#"credentialsId\s*:\s*['"]([^'"]+)['"]"#).unwrap(),
        named_arg_int: Regex::new(r"\btime\s*:\s*(\d+)").unwrap(),
    })
}

/// Strip `//` line comments and `/* ... */` block comments outside Groovy string literals
/// while preserving exact byte/line structure (`\n` count at every offset is unchanged).
fn strip_groovy_comments(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = Vec::with_capacity(len);
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];
        // Line comment: // ...
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            out.push(b' ');
            out.push(b' ');
            i += 2;
            while i < len && bytes[i] != b'\n' {
                out.push(b' ');
                i += 1;
            }
            continue;
        }
        // Block comment: /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            out.push(b' ');
            out.push(b' ');
            i += 2;
            while i < len {
                if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    out.push(b' ');
                    out.push(b' ');
                    i += 2;
                    break;
                }
                if bytes[i] == b'\n' {
                    out.push(b'\n');
                } else {
                    out.push(b' ');
                }
                i += 1;
            }
            continue;
        }
        // Triple-quoted string: '''...''' or """..."""
        if (b == b'\'' || b == b'"')
            && i + 2 < len
            && bytes[i + 1] == b
            && bytes[i + 2] == b
        {
            let q = b;
            out.extend_from_slice(&bytes[i..i + 3]);
            i += 3;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    out.push(bytes[i]);
                    out.push(bytes[i + 1]);
                    i += 2;
                } else if bytes[i] == q
                    && i + 2 < len
                    && bytes[i + 1] == q
                    && bytes[i + 2] == q
                {
                    out.extend_from_slice(&bytes[i..i + 3]);
                    i += 3;
                    break;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            continue;
        }
        // Single or double quoted string
        if b == b'\'' || b == b'"' {
            let q = b;
            out.push(b);
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    out.push(bytes[i]);
                    out.push(bytes[i + 1]);
                    i += 2;
                } else if bytes[i] == q {
                    out.push(bytes[i]);
                    i += 1;
                    break;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            continue;
        }

        out.push(b);
        i += 1;
    }

    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

fn line_at_offset(cleaned: &str, offset: usize) -> usize {
    let clamped = offset.min(cleaned.len());
    1 + cleaned.as_bytes()[..clamped]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Skip a Groovy string literal starting at `start` (`'`, `"`, `'''`, or `"""`), returning index after closing quote.
fn skip_groovy_string(s: &str, start: usize) -> usize {
    let bytes = s.as_bytes();
    let len = bytes.len();
    if start >= len {
        return len;
    }
    let q = bytes[start];
    if q != b'\'' && q != b'"' {
        return start + 1;
    }
    // Triple-quoted
    if start + 2 < len && bytes[start + 1] == q && bytes[start + 2] == q {
        let mut i = start + 3;
        while i < len {
            if bytes[i] == b'\\' && i + 1 < len {
                i += 2;
            } else if bytes[i] == q && i + 2 < len && bytes[i + 1] == q && bytes[i + 2] == q {
                return i + 3;
            } else {
                i += 1;
            }
        }
        return len;
    }
    // Single/double quoted
    let mut i = start + 1;
    while i < len {
        if bytes[i] == b'\\' && i + 1 < len {
            i += 2;
        } else if bytes[i] == q {
            return i + 1;
        } else {
            i += 1;
        }
    }
    len
}

/// Parse a Groovy string literal starting at `start`, returning `(unescaped_value, end_offset)`.
fn parse_groovy_string_at(s: &str, start: usize) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let len = bytes.len();
    if start >= len {
        return None;
    }
    let q = bytes[start];
    if q != b'\'' && q != b'"' {
        return None;
    }

    let (is_triple, content_start) =
        if start + 2 < len && bytes[start + 1] == q && bytes[start + 2] == q {
            (true, start + 3)
        } else {
            (false, start + 1)
        };

    let mut out = String::new();
    let mut i = content_start;
    while i < len {
        if bytes[i] == b'\\' && i + 1 < len {
            let next = bytes[i + 1];
            match next {
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'\\' => out.push('\\'),
                b'\'' => out.push('\''),
                b'"' => out.push('"'),
                b'$' => out.push('$'),
                other => {
                    out.push('\\');
                    out.push(other as char);
                }
            }
            i += 2;
            continue;
        }
        if is_triple {
            if bytes[i] == q && i + 2 < len && bytes[i + 1] == q && bytes[i + 2] == q {
                return Some((out, i + 3));
            }
        } else if bytes[i] == q {
            return Some((out, i + 1));
        }

        // Preserve UTF-8 character cleanly
        if let Some(ch) = s[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    Some((out, len))
}

/// Find matching closing delimiter (`}`, `)`, `]`) for an opening delimiter at `open_idx`.
fn find_matching_delim(s: &str, open_idx: usize, open: u8, close: u8) -> Option<usize> {
    let bytes = s.as_bytes();
    let len = bytes.len();
    if open_idx >= len || bytes[open_idx] != open {
        return None;
    }
    let mut depth = 0usize;
    let mut i = open_idx;
    while i < len {
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            i = skip_groovy_string(s, i);
            continue;
        }
        if b == open {
            depth += 1;
        } else if b == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn extract_all_strings(s: &str) -> Vec<String> {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < len {
        if bytes[i] == b'\'' || bytes[i] == b'"' {
            if let Some((val, end)) = parse_groovy_string_at(s, i) {
                out.push(val);
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn extract_first_string(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'\'' || bytes[i] == b'"' {
            if let Some((val, _)) = parse_groovy_string_at(s, i) {
                return Some(val);
            }
        }
        i += 1;
    }
    None
}

/// Extract a named string argument `key: '...'` or `key: '''...'''` outside other string literals.
fn extract_named_arg_string(args: &str, key: &str) -> Option<String> {
    let bytes = args.as_bytes();
    let len = bytes.len();
    let key_bytes = key.as_bytes();
    let mut i = 0usize;

    while i < len {
        if bytes[i] == b'\'' || bytes[i] == b'"' {
            i = skip_groovy_string(args, i);
            continue;
        }
        if i + key_bytes.len() <= len && &bytes[i..i + key_bytes.len()] == key_bytes {
            let prev_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let after_key = i + key_bytes.len();
            let next_ok = after_key >= len || !is_ident_byte(bytes[after_key]);
            if prev_ok && next_ok {
                let mut j = after_key;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b':' {
                    j += 1;
                    while j < len && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if let Some((val, _)) = parse_groovy_string_at(args, j) {
                        return Some(val);
                    }
                }
            }
        }
        i += 1;
    }
    None
}

/// Extract a named boolean/bare scalar argument `key: true` or `key: false`.
fn extract_named_arg_bare(args: &str, key: &str) -> Option<String> {
    let bytes = args.as_bytes();
    let len = bytes.len();
    let key_bytes = key.as_bytes();
    let mut i = 0usize;

    while i < len {
        if bytes[i] == b'\'' || bytes[i] == b'"' {
            i = skip_groovy_string(args, i);
            continue;
        }
        if i + key_bytes.len() <= len && &bytes[i..i + key_bytes.len()] == key_bytes {
            let prev_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let after_key = i + key_bytes.len();
            let next_ok = after_key >= len || !is_ident_byte(bytes[after_key]);
            if prev_ok && next_ok {
                let mut j = after_key;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b':' {
                    j += 1;
                    while j < len && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j < len && (bytes[j] == b'\'' || bytes[j] == b'"') {
                        return parse_groovy_string_at(args, j).map(|(v, _)| v);
                    }
                    let val_start = j;
                    while j < len
                        && !bytes[j].is_ascii_whitespace()
                        && bytes[j] != b','
                        && bytes[j] != b')'
                    {
                        j += 1;
                    }
                    if j > val_start {
                        return Some(args[val_start..j].to_string());
                    }
                }
            }
        }
        i += 1;
    }
    None
}

/// Find all depth-0 named blocks `name { inner }` inside `body`.
/// Returns `(abs_start_offset, inner_slice, abs_inner_offset)`.
fn find_all_named_blocks<'a>(
    body: &'a str,
    base_offset: usize,
    name: &str,
) -> Vec<(usize, &'a str, usize)> {
    let bytes = body.as_bytes();
    let len = bytes.len();
    let name_bytes = name.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut results = Vec::new();

    while i < len {
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            i = skip_groovy_string(body, i);
            continue;
        }
        if b == b'{' {
            depth += 1;
            i += 1;
            continue;
        }
        if b == b'}' {
            depth = depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if depth == 0 && i + name_bytes.len() <= len && &bytes[i..i + name_bytes.len()] == name_bytes
        {
            let prev_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let after = i + name_bytes.len();
            let next_ok = after >= len || !is_ident_byte(bytes[after]);
            if prev_ok && next_ok {
                let mut j = after;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b'{' {
                    if let Some(close_idx) = find_matching_delim(body, j, b'{', b'}') {
                        results.push((base_offset + i, &body[j + 1..close_idx], base_offset + j + 1));
                        i = close_idx + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    results
}

fn find_named_block<'a>(
    body: &'a str,
    base_offset: usize,
    name: &str,
) -> Option<(usize, &'a str, usize)> {
    find_all_named_blocks(body, base_offset, name)
        .into_iter()
        .next()
}

/// Find all depth-0 call blocks `name(args) { inner }` inside `body`.
/// Returns `(abs_start_offset, args_slice, inner_slice, abs_inner_offset)`.
fn find_all_call_blocks<'a>(
    body: &'a str,
    base_offset: usize,
    name: &str,
) -> Vec<(usize, &'a str, &'a str, usize)> {
    let bytes = body.as_bytes();
    let len = bytes.len();
    let name_bytes = name.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut results = Vec::new();

    while i < len {
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            i = skip_groovy_string(body, i);
            continue;
        }
        if b == b'{' {
            depth += 1;
            i += 1;
            continue;
        }
        if b == b'}' {
            depth = depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if depth == 0 && i + name_bytes.len() <= len && &bytes[i..i + name_bytes.len()] == name_bytes
        {
            let prev_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let after = i + name_bytes.len();
            let next_ok = after >= len || !is_ident_byte(bytes[after]);
            if prev_ok && next_ok {
                let mut j = after;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b'(' {
                    if let Some(close_paren) = find_matching_delim(body, j, b'(', b')') {
                        let mut k = close_paren + 1;
                        while k < len && bytes[k].is_ascii_whitespace() {
                            k += 1;
                        }
                        if k < len && bytes[k] == b'{' {
                            if let Some(close_brace) = find_matching_delim(body, k, b'{', b'}') {
                                results.push((
                                    base_offset + i,
                                    &body[j + 1..close_paren],
                                    &body[k + 1..close_brace],
                                    base_offset + k + 1,
                                ));
                                i = close_brace + 1;
                                continue;
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }

    results
}

/// Find all `name(args)` calls anywhere in `body` (at depth 0 of braces).
fn find_all_calls<'a>(body: &'a str, base_offset: usize, name: &str) -> Vec<(usize, &'a str)> {
    let bytes = body.as_bytes();
    let len = bytes.len();
    let name_bytes = name.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut results = Vec::new();

    while i < len {
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            i = skip_groovy_string(body, i);
            continue;
        }
        if b == b'{' {
            depth += 1;
            i += 1;
            continue;
        }
        if b == b'}' {
            depth = depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if depth == 0 && i + name_bytes.len() <= len && &bytes[i..i + name_bytes.len()] == name_bytes
        {
            let prev_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let after = i + name_bytes.len();
            let next_ok = after >= len || !is_ident_byte(bytes[after]);
            if prev_ok && next_ok {
                let mut j = after;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b'(' {
                    if let Some(close_paren) = find_matching_delim(body, j, b'(', b')') {
                        results.push((base_offset + i, &body[j + 1..close_paren]));
                        i = close_paren + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }

    results
}

fn parse_agent_block(body: &str, base_offset: usize) -> (Option<String>, Option<String>) {
    // Returns (docker_image, runner_label)
    if let Some((_, agent_body, agent_inner_off)) = find_named_block(body, base_offset, "agent") {
        // Check docker { image '...' }
        if let Some((_, docker_body, _)) = find_named_block(agent_body, agent_inner_off, "docker") {
            let img = extract_directive_string(docker_body, "image")
                .or_else(|| extract_first_string(docker_body));
            return (img, None);
        }
        // Check kubernetes / node { label '...' }
        if let Some((_, node_body, _)) = find_named_block(agent_body, agent_inner_off, "node") {
            let lbl = extract_directive_string(node_body, "label");
            return (None, lbl);
        }
        // Check direct `docker '...'` or `label '...'` inside agent { ... }
        if let Some(img) = extract_directive_string(agent_body, "docker") {
            return (Some(img), None);
        }
        if let Some(lbl) = extract_directive_string(agent_body, "label") {
            return (None, Some(lbl));
        }
    }
    (None, None)
}

/// Extract string value for a simple Jenkins directive like `image 'node:20'`, `branch 'main'`, `label 'linux'`.
fn extract_directive_string(body: &str, directive: &str) -> Option<String> {
    let bytes = body.as_bytes();
    let len = bytes.len();
    let d_bytes = directive.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;

    while i < len {
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            i = skip_groovy_string(body, i);
            continue;
        }
        if b == b'{' {
            depth += 1;
            i += 1;
            continue;
        }
        if b == b'}' {
            depth = depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if depth == 0 && i + d_bytes.len() <= len && &bytes[i..i + d_bytes.len()] == d_bytes {
            let prev_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let after = i + d_bytes.len();
            let next_ok = after >= len || !is_ident_byte(bytes[after]);
            if prev_ok && next_ok {
                let mut j = after;
                while j < len && (bytes[j] == b' ' || bytes[j] == b'\t' || bytes[j] == b'(') {
                    j += 1;
                }
                if let Some((val, _)) = parse_groovy_string_at(body, j) {
                    return Some(val);
                }
            }
        }
        i += 1;
    }
    None
}

fn parse_timeout_minutes(options_body: &str, base_offset: usize) -> Option<u32> {
    for (_, args) in find_all_calls(options_body, base_offset, "timeout") {
        if let Some(cap) = jregex().named_arg_int.captures(args) {
            if let Ok(n) = cap[1].parse::<u32>() {
                let unit = extract_named_arg_string(args, "unit")
                    .unwrap_or_else(|| "MINUTES".to_string())
                    .to_ascii_uppercase();
                let mins = match unit.as_str() {
                    "HOURS" => n.saturating_mul(60),
                    "DAYS" => n.saturating_mul(1440),
                    "SECONDS" => n.div_ceil(60).max(1),
                    _ => n.max(1),
                };
                return Some(mins);
            }
        }
    }
    None
}

fn parse_environment_block(
    env_body: &str,
    env_map: &mut IndexMap<String, EnvValue>,
    secrets_referenced: &mut BTreeSet<String>,
) {
    let re = jregex();
    for raw_line in env_body.lines() {
        // Support semicolon-separated assignments on one line
        for stmt in split_outside_quotes(raw_line, b';') {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((lhs, rhs)) = trimmed.split_once('=') else {
                continue;
            };
            let key = lhs.trim();
            if key.is_empty()
                || !key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                continue;
            }
            let rhs_trim = rhs.trim();
            if let Some(cap) = re.cred_func.captures(rhs_trim) {
                let cred_id = cap[1].to_string();
                secrets_referenced.insert(cred_id.clone());
                env_map.insert(key.to_string(), EnvValue::SecretRef(cred_id));
            } else if let Some((val, _)) = parse_groovy_string_at(rhs_trim, 0) {
                env_map.insert(key.to_string(), EnvValue::Literal(val));
            } else if !rhs_trim.is_empty() {
                env_map.insert(key.to_string(), EnvValue::Literal(rhs_trim.to_string()));
            }
        }
    }
}

fn split_outside_quotes(s: &str, delim: u8) -> Vec<&str> {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'\'' || bytes[i] == b'"' {
            i = skip_groovy_string(s, i);
            continue;
        }
        if bytes[i] == delim {
            parts.push(&s[start..i]);
            start = i + 1;
        }
        i += 1;
    }
    parts.push(&s[start..]);
    parts
}

fn parse_with_credentials_args(
    args: &str,
    env_map: &mut IndexMap<String, EnvValue>,
    secrets_referenced: &mut BTreeSet<String>,
) {
    // Parse binding calls like:
    // string(credentialsId: 'FOO', variable: 'BAR')
    // usernamePassword(credentialsId: 'CREDS', usernameVariable: 'U', passwordVariable: 'P')
    // file(credentialsId: 'K', variable: 'V')
    // sshUserPrivateKey(credentialsId: 'SSH', keyFileVariable: 'KEY')
    let binding_kinds = [
        "string",
        "usernamePassword",
        "usernameColonPassword",
        "file",
        "sshUserPrivateKey",
        "certificate",
        "gitUsernamePassword",
    ];
    let mut found_any = false;
    for kind in binding_kinds {
        for (_, call_args) in find_all_calls(args, 0, kind) {
            if let Some(cred_id) = extract_named_arg_string(call_args, "credentialsId") {
                found_any = true;
                secrets_referenced.insert(cred_id.clone());
                if let Some(var) = extract_named_arg_string(call_args, "variable") {
                    env_map.insert(var, EnvValue::SecretRef(cred_id.clone()));
                }
                if let Some(uvar) = extract_named_arg_string(call_args, "usernameVariable") {
                    env_map.insert(uvar, EnvValue::SecretRef(cred_id.clone()));
                }
                if let Some(pvar) = extract_named_arg_string(call_args, "passwordVariable") {
                    env_map.insert(pvar, EnvValue::SecretRef(cred_id.clone()));
                }
                if let Some(kvar) = extract_named_arg_string(call_args, "keyFileVariable") {
                    env_map.insert(kvar, EnvValue::SecretRef(cred_id.clone()));
                }
                if let Some(kvar) = extract_named_arg_string(call_args, "keystoreVariable") {
                    env_map.insert(kvar, EnvValue::SecretRef(cred_id.clone()));
                }
            }
        }
    }
    // Fallback: capture any credentialsId: '...' even in custom binding plugins
    if !found_any {
        for cap in jregex().cred_id_named.captures_iter(args) {
            let cred_id = cap[1].to_string();
            secrets_referenced.insert(cred_id.clone());
            env_map
                .entry(cred_id.clone())
                .or_insert(EnvValue::SecretRef(cred_id));
        }
    }
}

fn extract_inline_env_and_secret_defs(
    code: &str,
    env_map: &mut IndexMap<String, EnvValue>,
    secrets_referenced: &mut BTreeSet<String>,
) {
    let re = jregex();
    for cap in re.env_dot_assign.captures_iter(code) {
        let key = cap[1].to_string();
        let val = cap
            .get(2)
            .or_else(|| cap.get(3))
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
        env_map.insert(key, EnvValue::Literal(val));
    }
    for cap in re.def_assign.captures_iter(code) {
        let key = cap[1].to_string();
        let val = cap
            .get(2)
            .or_else(|| cap.get(3))
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
        if is_sensitive_key(&key) || !find_secret_token_patterns(&val).is_empty() {
            env_map.insert(key, EnvValue::Literal(val));
        }
    }
    for cap in re.cred_func.captures_iter(code) {
        secrets_referenced.insert(cap[1].to_string());
    }
    for cap in re.cred_id_named.captures_iter(code) {
        secrets_referenced.insert(cap[1].to_string());
    }
}

fn make_run_step(
    cmd: String,
    shell: Option<&str>,
    label: Option<String>,
    working_dir: Option<&str>,
    source_line: usize,
) -> Step {
    let trimmed = cmd.trim();
    let commands: Vec<String> = if trimmed.contains('\n') {
        trimmed
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(|l| l.to_string())
            .collect()
    } else if !trimmed.is_empty() {
        vec![trimmed.to_string()]
    } else {
        vec!["echo \"noop\"".to_string()]
    };
    let mut step = Step::new(StepKind::Run {
        commands,
        shell: shell.map(|s| s.to_string()),
    });
    step.name = label;
    step.working_directory = working_dir.map(|d| d.to_string());
    step.source_line = Some(source_line);
    step
}

struct StepParseCtx<'a> {
    cleaned: &'a str,
    job_id: &'a str,
    job_env: &'a mut IndexMap<String, EnvValue>,
    job_artifacts: &'a mut Vec<ArtifactConfig>,
    job_manual_approval: &'a mut bool,
    secrets_referenced: &'a mut BTreeSet<String>,
    diagnostics: &'a mut Vec<Diagnostic>,
}

fn read_until_stmt_end(s: &str, start: usize) -> usize {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = start;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    while i < len {
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            i = skip_groovy_string(s, i);
            continue;
        }
        match b {
            b'(' => paren_depth += 1,
            b')' => paren_depth = paren_depth.saturating_sub(1),
            b'[' => bracket_depth += 1,
            b']' => bracket_depth = bracket_depth.saturating_sub(1),
            b'\n' | b';' if paren_depth == 0 && bracket_depth == 0 => return i,
            b'{' if paren_depth == 0 && bracket_depth == 0 => return i,
            _ => {}
        }
        i += 1;
    }
    len
}

fn parse_steps_body(
    body: &str,
    base_offset: usize,
    working_dir: Option<&str>,
    from_script_block: bool,
    ctx: &mut StepParseCtx<'_>,
    steps_out: &mut Vec<Step>,
) {
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        // Skip whitespace and semicolons
        while i < len && (bytes[i].is_ascii_whitespace() || bytes[i] == b';') {
            i += 1;
        }
        if i >= len {
            break;
        }

        // Skip stray string literals
        if bytes[i] == b'\'' || bytes[i] == b'"' {
            i = skip_groovy_string(body, i);
            continue;
        }

        // Skip standalone braces
        if bytes[i] == b'{' {
            if let Some(close) = find_matching_delim(body, i, b'{', b'}') {
                i = close + 1;
            } else {
                i += 1;
            }
            continue;
        }
        if !bytes[i].is_ascii_alphabetic() && bytes[i] != b'_' {
            i += 1;
            continue;
        }

        let stmt_start = i;
        while i < len && is_ident_byte(bytes[i]) {
            i += 1;
        }
        let ident = &body[stmt_start..i];
        let stmt_line = line_at_offset(ctx.cleaned, base_offset + stmt_start);

        // Skip horizontal whitespace after ident
        let mut j = i;
        while j < len && (bytes[j] == b' ' || bytes[j] == b'\t') {
            j += 1;
        }

        match ident {
            "checkout" => {
                let end = if j < len && bytes[j] == b'(' {
                    find_matching_delim(body, j, b'(', b')')
                        .map(|c| c + 1)
                        .unwrap_or_else(|| read_until_stmt_end(body, j))
                } else {
                    read_until_stmt_end(body, j)
                };
                let mut step = Step::new(StepKind::Checkout {
                    fetch_depth: None,
                    raw_ref: None,
                    pin_state: None,
                });
                step.name = Some("Checkout SCM".to_string());
                step.working_directory = working_dir.map(|d| d.to_string());
                step.source_line = Some(stmt_line);
                steps_out.push(step);
                i = end.max(i);
            }
            "sh" | "bat" | "powershell" => {
                let (script_opt, label_opt, end) = if j < len && bytes[j] == b'(' {
                    if let Some(close) = find_matching_delim(body, j, b'(', b')') {
                        let args = &body[j + 1..close];
                        let sc = extract_named_arg_string(args, "script")
                            .or_else(|| extract_first_string(args));
                        let lb = extract_named_arg_string(args, "label");
                        (sc, lb, close + 1)
                    } else {
                        let end = read_until_stmt_end(body, j);
                        (extract_first_string(&body[j..end]), None, end)
                    }
                } else if j < len && (bytes[j] == b'\'' || bytes[j] == b'"') {
                    if let Some((val, end)) = parse_groovy_string_at(body, j) {
                        (Some(val), None, end)
                    } else {
                        let end = read_until_stmt_end(body, j);
                        (None, None, end)
                    }
                } else {
                    let end = read_until_stmt_end(body, j);
                    let rest = &body[j..end];
                    let sc = extract_named_arg_string(rest, "script")
                        .or_else(|| extract_first_string(rest));
                    let lb = extract_named_arg_string(rest, "label");
                    (sc, lb, end)
                };

                if let Some(cmd) = script_opt {
                    let final_label = label_opt.or_else(|| {
                        if from_script_block {
                            Some("Extracted from Jenkins script {} block (review required)".to_string())
                        } else {
                            None
                        }
                    });
                    steps_out.push(make_run_step(
                        cmd,
                        Some(ident),
                        final_label,
                        working_dir,
                        stmt_line,
                    ));
                }
                i = end.max(i);
            }
            "echo" => {
                let (msg_opt, end) = if j < len && bytes[j] == b'(' {
                    if let Some(close) = find_matching_delim(body, j, b'(', b')') {
                        (extract_first_string(&body[j + 1..close]), close + 1)
                    } else {
                        let end = read_until_stmt_end(body, j);
                        (extract_first_string(&body[j..end]), end)
                    }
                } else if j < len && (bytes[j] == b'\'' || bytes[j] == b'"') {
                    if let Some((val, end)) = parse_groovy_string_at(body, j) {
                        (Some(val), end)
                    } else {
                        let end = read_until_stmt_end(body, j);
                        (None, end)
                    }
                } else {
                    let end = read_until_stmt_end(body, j);
                    (extract_first_string(&body[j..end]), end)
                };

                if let Some(msg) = msg_opt {
                    let escaped = msg.replace('"', "\\\"");
                    steps_out.push(make_run_step(
                        format!("echo \"{}\"", escaped),
                        Some("sh"),
                        None,
                        working_dir,
                        stmt_line,
                    ));
                }
                i = end.max(i);
            }
            "withCredentials" => {
                let mut k = j;
                while k < len && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < len && bytes[k] == b'(' {
                    if let Some(close_p) = find_matching_delim(body, k, b'(', b')') {
                        let cred_args = &body[k + 1..close_p];
                        parse_with_credentials_args(
                            cred_args,
                            ctx.job_env,
                            ctx.secrets_referenced,
                        );
                        k = close_p + 1;
                        while k < len && bytes[k].is_ascii_whitespace() {
                            k += 1;
                        }
                        if k < len && bytes[k] == b'{' {
                            if let Some(close_b) = find_matching_delim(body, k, b'{', b'}') {
                                let inner = &body[k + 1..close_b];
                                parse_steps_body(
                                    inner,
                                    base_offset + k + 1,
                                    working_dir,
                                    from_script_block,
                                    ctx,
                                    steps_out,
                                );
                                i = close_b + 1;
                                continue;
                            }
                        }
                        i = k;
                        continue;
                    }
                }
                i = read_until_stmt_end(body, j).max(i);
            }
            "archiveArtifacts" => {
                let (raw_args, end) = if j < len && bytes[j] == b'(' {
                    if let Some(close) = find_matching_delim(body, j, b'(', b')') {
                        (&body[j + 1..close], close + 1)
                    } else {
                        let end = read_until_stmt_end(body, j);
                        (&body[j..end], end)
                    }
                } else {
                    let end = read_until_stmt_end(body, j);
                    (&body[j..end], end)
                };
                if let Some(arts) = extract_named_arg_string(raw_args, "artifacts")
                    .or_else(|| extract_first_string(raw_args))
                {
                    let paths: Vec<String> = arts
                        .split(',')
                        .map(|p| p.trim().to_string())
                        .filter(|p| !p.is_empty())
                        .collect();
                    if !paths.is_empty() {
                        let cfg = ArtifactConfig {
                            name: format!("{}-artifacts", ctx.job_id),
                            paths,
                            retention_days: None,
                            expire_in: None,
                            reports: IndexMap::new(),
                            source_line: Some(stmt_line),
                        };
                        ctx.job_artifacts.push(cfg.clone());
                        let mut step = Step::new(StepKind::ArtifactUpload(cfg));
                        step.name = Some("Archive artifacts".to_string());
                        step.source_line = Some(stmt_line);
                        steps_out.push(step);
                    }
                }
                i = end.max(i);
            }
            "junit" => {
                let (raw_args, end) = if j < len && bytes[j] == b'(' {
                    if let Some(close) = find_matching_delim(body, j, b'(', b')') {
                        (&body[j + 1..close], close + 1)
                    } else {
                        let end = read_until_stmt_end(body, j);
                        (&body[j..end], end)
                    }
                } else {
                    let end = read_until_stmt_end(body, j);
                    (&body[j..end], end)
                };
                if let Some(pattern) = extract_named_arg_string(raw_args, "testResults")
                    .or_else(|| extract_first_string(raw_args))
                {
                    let paths: Vec<String> = pattern
                        .split(',')
                        .map(|p| p.trim().to_string())
                        .filter(|p| !p.is_empty())
                        .collect();
                    if !paths.is_empty() {
                        let mut reports = IndexMap::new();
                        reports.insert("junit".to_string(), paths.clone());
                        let cfg = ArtifactConfig {
                            name: format!("{}-junit", ctx.job_id),
                            paths,
                            retention_days: None,
                            expire_in: None,
                            reports,
                            source_line: Some(stmt_line),
                        };
                        ctx.job_artifacts.push(cfg.clone());
                        let mut step = Step::new(StepKind::ArtifactUpload(cfg));
                        step.name = Some("Publish JUnit test results".to_string());
                        step.source_line = Some(stmt_line);
                        steps_out.push(step);
                    }
                }
                i = end.max(i);
            }
            "script" => {
                let mut k = j;
                while k < len && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < len && bytes[k] == b'{' {
                    if let Some(close_b) = find_matching_delim(body, k, b'{', b'}') {
                        let inner = &body[k + 1..close_b];
                        ctx.diagnostics.push(Diagnostic {
                            code: "PL-JENKINS-SCRIPT-BLOCK".to_string(),
                            severity: Severity::Warning,
                            status: FeatureStatus::Partial,
                            feature: "jenkins_script_block".to_string(),
                            source_line: Some(stmt_line),
                            source_path: format!("jobs.{}.steps.script", ctx.job_id),
                            message_en: "Jenkins 'script { ... }' block contains imperative Groovy code that is statically analyzed only (never executed); extracted shell commands require manual verification.".to_string(),
                            message_de: "Der Jenkins-'script { ... }'-Block enthält imperativen Groovy-Code, der ausschliesslich statisch analysiert wird (niemals ausgeführt); extrahierte Shell-Befehle müssen manuell geprüft werden.".to_string(),
                            manual_step_en: "Review the extracted commands and port any Groovy control flow or helper logic into native shell scripts or target CI steps.".to_string(),
                            manual_step_de: "Prüfen Sie die extrahierten Befehle und übertragen Sie Groovy-Kontrollfluss oder Hilfslogik in native Shell-Skripte oder Ziel-CI-Schritte.".to_string(),
                        });
                        extract_inline_env_and_secret_defs(
                            inner,
                            ctx.job_env,
                            ctx.secrets_referenced,
                        );
                        parse_steps_body(
                            inner,
                            base_offset + k + 1,
                            working_dir,
                            true,
                            ctx,
                            steps_out,
                        );
                        i = close_b + 1;
                        continue;
                    }
                }
                i = read_until_stmt_end(body, j).max(i);
            }
            "dir" | "withEnv" | "timeout" | "retry" | "ansiColor" | "timestamps"
            | "catchError" | "warnError" | "lock" => {
                let mut k = j;
                let mut next_wd = working_dir.map(|s| s.to_string());
                while k < len && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < len && bytes[k] == b'(' {
                    if let Some(close_p) = find_matching_delim(body, k, b'(', b')') {
                        let call_args = &body[k + 1..close_p];
                        if ident == "dir" {
                            if let Some(d) = extract_first_string(call_args) {
                                next_wd = Some(d);
                            }
                        } else if ident == "withEnv" {
                            for entry in extract_all_strings(call_args) {
                                if let Some((ek, ev)) = entry.split_once('=') {
                                    let ek = ek.trim();
                                    if !ek.is_empty() {
                                        ctx.job_env.insert(
                                            ek.to_string(),
                                            EnvValue::Literal(ev.to_string()),
                                        );
                                    }
                                }
                            }
                        }
                        k = close_p + 1;
                        while k < len && bytes[k].is_ascii_whitespace() {
                            k += 1;
                        }
                    }
                }
                if k < len && bytes[k] == b'{' {
                    if let Some(close_b) = find_matching_delim(body, k, b'{', b'}') {
                        let inner = &body[k + 1..close_b];
                        parse_steps_body(
                            inner,
                            base_offset + k + 1,
                            next_wd.as_deref(),
                            from_script_block,
                            ctx,
                            steps_out,
                        );
                        i = close_b + 1;
                        continue;
                    }
                }
                i = k.max(i);
            }
            "input" => {
                *ctx.job_manual_approval = true;
                let end = if j < len && bytes[j] == b'(' {
                    find_matching_delim(body, j, b'(', b')')
                        .map(|c| c + 1)
                        .unwrap_or_else(|| read_until_stmt_end(body, j))
                } else {
                    read_until_stmt_end(body, j)
                };
                i = end.max(i);
            }
            "env" => {
                let end = read_until_stmt_end(body, stmt_start);
                extract_inline_env_and_secret_defs(
                    &body[stmt_start..end],
                    ctx.job_env,
                    ctx.secrets_referenced,
                );
                i = end.max(i);
            }
            "def" => {
                let end = read_until_stmt_end(body, stmt_start);
                extract_inline_env_and_secret_defs(
                    &body[stmt_start..end],
                    ctx.job_env,
                    ctx.secrets_referenced,
                );
                i = end.max(i);
            }
            _ => {
                // Skip unknown Groovy statement safely without infinite loop
                let mut k = j;
                if k < len && bytes[k] == b'(' {
                    if let Some(close_p) = find_matching_delim(body, k, b'(', b')') {
                        k = close_p + 1;
                        while k < len && (bytes[k] == b' ' || bytes[k] == b'\t') {
                            k += 1;
                        }
                    }
                }
                if k < len && bytes[k] == b'{' {
                    if let Some(close_b) = find_matching_delim(body, k, b'{', b'}') {
                        k = close_b + 1;
                    } else {
                        k += 1;
                    }
                } else {
                    k = read_until_stmt_end(body, k);
                }
                i = k.max(i);
            }
        }
    }
}

fn parse_post_block(
    post_body: &str,
    post_inner_offset: usize,
    ctx: &mut StepParseCtx<'_>,
    steps_out: &mut Vec<Step>,
) {
    let conditions = [
        ("always", "always()"),
        ("failure", "failure()"),
        ("success", "success()"),
    ];
    for (block_name, cond_expr) in conditions {
        if let Some((_, cond_body, cond_off)) =
            find_named_block(post_body, post_inner_offset, block_name)
        {
            let mut post_steps = Vec::new();
            parse_steps_body(cond_body, cond_off, None, false, ctx, &mut post_steps);
            for mut s in post_steps {
                s.condition = Some(cond_expr.to_string());
                steps_out.push(s);
            }
        }
    }
}

fn parse_when_block(
    when_body: &str,
    when_inner_off: usize,
    ir_triggers: &mut Vec<Trigger>,
) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();

    if let Some(branch) = extract_directive_string(when_body, "branch") {
        parts.push(format!("github.ref_name == '{}'", branch));
    }
    if let Some(tag) = extract_directive_string(when_body, "tag") {
        parts.push("github.ref_type == 'tag'".to_string());
        if !ir_triggers.iter().any(|t| matches!(t, Trigger::Tag { .. })) {
            ir_triggers.push(Trigger::Tag { tags: vec![tag] });
        }
    }
    if when_body.contains("buildingTag") {
        parts.push("github.ref_type == 'tag'".to_string());
        if !ir_triggers.iter().any(|t| matches!(t, Trigger::Tag { .. })) {
            ir_triggers.push(Trigger::Tag {
                tags: vec!["*".to_string()],
            });
        }
    }
    // environment name: 'FOO', value: 'BAR'
    for raw_line in when_body.lines() {
        let t = raw_line.trim();
        if t.starts_with("environment") {
            let env_name = extract_named_arg_string(t, "name");
            let env_val = extract_named_arg_string(t, "value");
            if let (Some(k), Some(v)) = (env_name, env_val) {
                parts.push(format!("${} == '{}'", k, v));
            }
        }
    }
    if let Some((_, expr_body, _)) = find_named_block(when_body, when_inner_off, "expression") {
        let expr_clean = expr_body
            .trim()
            .strip_prefix("return ")
            .unwrap_or(expr_body.trim())
            .trim();
        if !expr_clean.is_empty() {
            parts.push(expr_clean.to_string());
        }
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" && "))
    }
}

fn parse_matrix_block(
    matrix_body: &str,
    matrix_inner_off: usize,
    ctx: &mut StepParseCtx<'_>,
    steps_out: &mut Vec<Step>,
) -> Option<MatrixStrategy> {
    let mut strategy = MatrixStrategy::default();

    if let Some((_, axes_body, axes_off)) = find_named_block(matrix_body, matrix_inner_off, "axes")
    {
        for (_, axis_body, _) in find_all_named_blocks(axes_body, axes_off, "axis") {
            let axis_name = extract_directive_string(axis_body, "name");
            // Find everything after `values` keyword in axis_body
            let axis_values = if let Some(vpos) = axis_body.find("values") {
                extract_all_strings(&axis_body[vpos + "values".len()..])
            } else {
                Vec::new()
            };
            if let Some(name) = axis_name {
                if !axis_values.is_empty() {
                    strategy.dimensions.insert(name, axis_values);
                }
            }
        }
    }

    if let Some((_, excludes_body, exc_off)) =
        find_named_block(matrix_body, matrix_inner_off, "excludes")
    {
        for (_, exclude_body, ex_inner_off) in
            find_all_named_blocks(excludes_body, exc_off, "exclude")
        {
            let mut combo = IndexMap::new();
            for (_, axis_body, _) in find_all_named_blocks(exclude_body, ex_inner_off, "axis") {
                if let Some(name) = extract_directive_string(axis_body, "name") {
                    if let Some(vpos) = axis_body.find("values") {
                        if let Some(val) =
                            extract_all_strings(&axis_body[vpos + "values".len()..])
                                .into_iter()
                                .next()
                        {
                            combo.insert(name, val);
                        }
                    }
                }
            }
            if !combo.is_empty() {
                strategy.exclude.push(combo);
            }
        }
    }

    // Parse inner `stages { stage('...') { steps { ... } } }`
    if let Some((_, stages_body, stages_off)) =
        find_named_block(matrix_body, matrix_inner_off, "stages")
    {
        for (_, _, inner_stage_body, inner_stage_off) in
            find_all_call_blocks(stages_body, stages_off, "stage")
        {
            if let Some((_, env_body, _)) =
                find_named_block(inner_stage_body, inner_stage_off, "environment")
            {
                parse_environment_block(env_body, ctx.job_env, ctx.secrets_referenced);
            }
            if let Some((_, steps_body, steps_off)) =
                find_named_block(inner_stage_body, inner_stage_off, "steps")
            {
                parse_steps_body(steps_body, steps_off, None, false, ctx, steps_out);
            }
            if let Some((_, post_body, post_off)) =
                find_named_block(inner_stage_body, inner_stage_off, "post")
            {
                parse_post_block(post_body, post_off, ctx, steps_out);
            }
        }
    }

    if strategy.dimensions.is_empty() {
        None
    } else {
        Some(strategy)
    }
}

fn looks_like_deployment_stage(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("deploy")
        || lower.contains("prod")
        || lower.contains("release")
        || lower.contains("staging")
        || lower.contains("live")
}

fn unique_job_id(raw_name: &str, used: &mut HashSet<String>) -> String {
    let base = sanitize_id(&raw_name.to_ascii_lowercase());
    if used.insert(base.clone()) {
        return base;
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{}_{}", base, n);
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_single_stage(
    cleaned: &str,
    stage_name: &str,
    stage_offset: usize,
    stage_body: &str,
    stage_inner_off: usize,
    stage_group: Option<String>,
    needs: Vec<String>,
    default_runner_label: Option<&str>,
    default_timeout: Option<u32>,
    inherited_env: Option<&IndexMap<String, EnvValue>>,
    used_ids: &mut HashSet<String>,
    ir: &mut PipelineIr,
    diagnostics: &mut Vec<Diagnostic>,
) -> Job {
    let job_id = unique_job_id(stage_name, used_ids);
    let mut job = Job::new(job_id.clone(), stage_name.to_string());
    job.name = Some(stage_name.to_string());
    job.stage = stage_group.or_else(|| Some(sanitize_id(&stage_name.to_ascii_lowercase())));
    job.needs = needs;
    job.source_line = Some(line_at_offset(cleaned, stage_offset));

    // Inherit outer environment if parallel branch
    if let Some(env_parent) = inherited_env {
        for (k, v) in env_parent {
            job.env.insert(k.clone(), v.clone());
        }
    }

    // Stage agent
    let (img, lbl) = parse_agent_block(stage_body, stage_inner_off);
    if let Some(image) = img {
        job.container_image = Some(image);
    }
    if let Some(label) = lbl {
        job.runs_on.push(label);
    } else if job.container_image.is_none() {
        if let Some(def_lbl) = default_runner_label {
            job.runs_on.push(def_lbl.to_string());
        }
    }

    // Stage options (timeout)
    if let Some((_, opts_body, opts_off)) = find_named_block(stage_body, stage_inner_off, "options")
    {
        job.timeout_minutes = parse_timeout_minutes(opts_body, opts_off).or(default_timeout);
    } else {
        job.timeout_minutes = default_timeout;
    }

    // Stage environment
    if let Some((_, env_body, _)) = find_named_block(stage_body, stage_inner_off, "environment") {
        parse_environment_block(env_body, &mut job.env, &mut ir.secrets_referenced);
    }

    // Stage when
    if let Some((_, when_body, when_off)) = find_named_block(stage_body, stage_inner_off, "when") {
        job.condition = parse_when_block(when_body, when_off, &mut ir.triggers);
    }

    // Stage input (manual approval gate!)
    if let Some((input_off, _input_body, _)) =
        find_named_block(stage_body, stage_inner_off, "input")
    {
        job.manual_approval = true;
        if looks_like_deployment_stage(stage_name) {
            job.environment = Some(EnvironmentConfig {
                name: sanitize_id(&stage_name.to_ascii_lowercase()),
                url: None,
                source_line: Some(line_at_offset(cleaned, input_off)),
            });
        }
    }

    // Stage matrix or steps + post
    let mut steps_out = Vec::new();
    {
        let mut ctx = StepParseCtx {
            cleaned,
            job_id: &job_id,
            job_env: &mut job.env,
            job_artifacts: &mut job.artifacts_upload,
            job_manual_approval: &mut job.manual_approval,
            secrets_referenced: &mut ir.secrets_referenced,
            diagnostics,
        };

        if let Some((_, matrix_body, matrix_off)) =
            find_named_block(stage_body, stage_inner_off, "matrix")
        {
            job.matrix = parse_matrix_block(matrix_body, matrix_off, &mut ctx, &mut steps_out);
        }

        if let Some((_, steps_body, steps_off)) =
            find_named_block(stage_body, stage_inner_off, "steps")
        {
            parse_steps_body(steps_body, steps_off, None, false, &mut ctx, &mut steps_out);
        }

        if let Some((_, post_body, post_off)) =
            find_named_block(stage_body, stage_inner_off, "post")
        {
            parse_post_block(post_body, post_off, &mut ctx, &mut steps_out);
        }
    }

    if steps_out.is_empty() {
        let mut noop = Step::new(StepKind::Run {
            commands: vec![format!("echo \"Stage '{}'\"", stage_name)],
            shell: Some("sh".to_string()),
        });
        noop.source_line = job.source_line;
        steps_out.push(noop);
    }
    job.steps = steps_out;

    job
}

fn parse_declarative_pipeline(
    cleaned: &str,
    pipeline_body: &str,
    pipeline_inner_off: usize,
    mut ir: PipelineIr,
    mut diagnostics: Vec<Diagnostic>,
) -> Result<ParseOutput, String> {
    ir.name = Some("Jenkins Pipeline".to_string());

    // 1. Top-level agent
    let (top_image, top_runner_label) = parse_agent_block(pipeline_body, pipeline_inner_off);
    if let Some(img) = top_image {
        ir.default_image = Some(img);
    }

    // 2. Top-level triggers
    if let Some((_, trig_body, trig_off)) =
        find_named_block(pipeline_body, pipeline_inner_off, "triggers")
    {
        let mut crons = Vec::new();
        for (_, cron_args) in find_all_calls(trig_body, trig_off, "cron") {
            if let Some(c) = extract_first_string(cron_args) {
                crons.push(c);
            }
        }
        if !crons.is_empty() {
            ir.triggers.push(Trigger::Schedule { crons });
        }
        let poll_calls = find_all_calls(trig_body, trig_off, "pollSCM");
        if !poll_calls.is_empty() {
            ir.triggers.push(Trigger::Push {
                branches: Vec::new(),
                branches_ignore: Vec::new(),
                tags: Vec::new(),
                paths: Vec::new(),
                paths_ignore: Vec::new(),
            });
        }
    }

    // 3. Top-level options
    let mut default_timeout: Option<u32> = None;
    if let Some((_, opts_body, opts_off)) =
        find_named_block(pipeline_body, pipeline_inner_off, "options")
    {
        default_timeout = parse_timeout_minutes(opts_body, opts_off);
        if opts_body.contains("disableConcurrentBuilds") {
            let cancel_in_progress = opts_body.contains("abortPrevious: true")
                || opts_body.contains("abortPrevious:true");
            ir.concurrency = Some(Concurrency {
                group: "jenkins-pipeline".to_string(),
                cancel_in_progress,
            });
        }
    }

    // 4. Top-level parameters -> Trigger::Manual { inputs }
    if let Some((_, params_body, params_off)) =
        find_named_block(pipeline_body, pipeline_inner_off, "parameters")
    {
        let mut inputs: IndexMap<String, ManualInput> = IndexMap::new();
        let param_types = [
            ("string", "string"),
            ("text", "string"),
            ("booleanParam", "boolean"),
            ("choice", "choice"),
            ("password", "string"),
        ];
        for (fn_name, input_type) in param_types {
            for (_, call_args) in find_all_calls(params_body, params_off, fn_name) {
                if let Some(name) = extract_named_arg_string(call_args, "name") {
                    let description = extract_named_arg_string(call_args, "description");
                    let default_value = extract_named_arg_bare(call_args, "defaultValue");
                    inputs.insert(
                        name,
                        ManualInput {
                            description,
                            required: false,
                            default_value,
                            input_type: Some(input_type.to_string()),
                        },
                    );
                }
            }
        }
        if !inputs.is_empty() {
            ir.triggers.push(Trigger::Manual { inputs });
        }
    }

    // Default trigger so Actions/Woodpecker exports always have a valid trigger
    if ir.triggers.is_empty() {
        ir.triggers.push(Trigger::Push {
            branches: Vec::new(),
            branches_ignore: Vec::new(),
            tags: Vec::new(),
            paths: Vec::new(),
            paths_ignore: Vec::new(),
        });
    }

    // 5. Top-level environment
    if let Some((_, env_body, _)) =
        find_named_block(pipeline_body, pipeline_inner_off, "environment")
    {
        parse_environment_block(env_body, &mut ir.env, &mut ir.secrets_referenced);
    }

    // 6. Top-level stages
    let mut used_ids: HashSet<String> = HashSet::new();
    let mut prev_wave_ids: Vec<String> = Vec::new();

    if let Some((_, stages_body, stages_off)) =
        find_named_block(pipeline_body, pipeline_inner_off, "stages")
    {
        for (stage_off, stage_args, stage_body, stage_inner_off) in
            find_all_call_blocks(stages_body, stages_off, "stage")
        {
            let stage_name =
                extract_first_string(stage_args).unwrap_or_else(|| "Stage".to_string());
            let stage_slug = sanitize_id(&stage_name.to_ascii_lowercase());
            if !ir.stages.contains(&stage_slug) {
                ir.stages.push(stage_slug.clone());
            }

            // Check for `parallel { stage('A') { ... } stage('B') { ... } }`
            if let Some((_, parallel_body, parallel_off)) =
                find_named_block(stage_body, stage_inner_off, "parallel")
            {
                let mut parent_env = IndexMap::new();
                if let Some((_, env_body, _)) =
                    find_named_block(stage_body, stage_inner_off, "environment")
                {
                    parse_environment_block(env_body, &mut parent_env, &mut ir.secrets_referenced);
                }
                let mut current_wave_ids = Vec::new();
                for (b_off, b_args, b_body, b_inner_off) in
                    find_all_call_blocks(parallel_body, parallel_off, "stage")
                {
                    let branch_name =
                        extract_first_string(b_args).unwrap_or_else(|| "Branch".to_string());
                    let job = parse_single_stage(
                        cleaned,
                        &branch_name,
                        b_off,
                        b_body,
                        b_inner_off,
                        Some(stage_slug.clone()),
                        prev_wave_ids.clone(),
                        top_runner_label.as_deref(),
                        default_timeout,
                        Some(&parent_env),
                        &mut used_ids,
                        &mut ir,
                        &mut diagnostics,
                    );
                    current_wave_ids.push(job.id.clone());
                    ir.jobs.push(job);
                }
                if !current_wave_ids.is_empty() {
                    prev_wave_ids = current_wave_ids;
                }
            } else {
                let job = parse_single_stage(
                    cleaned,
                    &stage_name,
                    stage_off,
                    stage_body,
                    stage_inner_off,
                    Some(stage_slug),
                    prev_wave_ids.clone(),
                    top_runner_label.as_deref(),
                    default_timeout,
                    None,
                    &mut used_ids,
                    &mut ir,
                    &mut diagnostics,
                );
                prev_wave_ids = vec![job.id.clone()];
                ir.jobs.push(job);
            }
        }
    }

    if ir.jobs.is_empty() {
        return Err("Declarative Jenkinsfile 'pipeline { ... }' contains no 'stages { stage(...) { ... } }' definitions.".to_string());
    }

    // 7. Top-level post { always/failure/success } -> append to last job
    if let Some((_, post_body, post_off)) =
        find_named_block(pipeline_body, pipeline_inner_off, "post")
    {
        if let Some(last_job) = ir.jobs.last_mut() {
            let last_job_id = last_job.id.clone();
            let mut post_steps = Vec::new();
            let mut ctx = StepParseCtx {
                cleaned,
                job_id: &last_job_id,
                job_env: &mut last_job.env,
                job_artifacts: &mut last_job.artifacts_upload,
                job_manual_approval: &mut last_job.manual_approval,
                secrets_referenced: &mut ir.secrets_referenced,
                diagnostics: &mut diagnostics,
            };
            parse_post_block(post_body, post_off, &mut ctx, &mut post_steps);
            last_job.steps.extend(post_steps);
        }
    }

    Ok(ParseOutput { ir, diagnostics })
}

/// Find all `stage('Name') { body }` blocks anywhere inside a Scripted Jenkinsfile
/// (recursively traversing `node { ... }`, `timestamps { ... }`, etc., without nesting into inner stages).
fn collect_scripted_stages<'a>(
    body: &'a str,
    base_offset: usize,
    out: &mut Vec<(usize, &'a str, &'a str, usize)>,
) {
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            i = skip_groovy_string(body, i);
            continue;
        }
        if i + 5 <= len && &bytes[i..i + 5] == b"stage" {
            let prev_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let next_ok = i + 5 >= len || !is_ident_byte(bytes[i + 5]);
            if prev_ok && next_ok {
                let mut j = i + 5;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b'(' {
                    if let Some(close_p) = find_matching_delim(body, j, b'(', b')') {
                        let mut k = close_p + 1;
                        while k < len && bytes[k].is_ascii_whitespace() {
                            k += 1;
                        }
                        if k < len && bytes[k] == b'{' {
                            if let Some(close_b) = find_matching_delim(body, k, b'{', b'}') {
                                out.push((
                                    base_offset + i,
                                    &body[j + 1..close_p],
                                    &body[k + 1..close_b],
                                    base_offset + k + 1,
                                ));
                                i = close_b + 1;
                                continue;
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
}

fn parse_scripted_pipeline(
    cleaned: &str,
    mut ir: PipelineIr,
    mut diagnostics: Vec<Diagnostic>,
) -> Result<ParseOutput, String> {
    ir.name = Some("Scripted Jenkinsfile (Static Analysis Only)".to_string());
    ir.triggers.push(Trigger::Push {
        branches: Vec::new(),
        branches_ignore: Vec::new(),
        tags: Vec::new(),
        paths: Vec::new(),
        paths_ignore: Vec::new(),
    });

    // Mandatory Blocker diagnostic: static-only analysis, NEVER execute Groovy!
    diagnostics.push(Diagnostic {
        code: "PL-JENKINS-SCRIPTED-STATIC".to_string(),
        severity: Severity::Blocker,
        status: FeatureStatus::Blocked,
        feature: "jenkins_scripted".to_string(),
        source_line: Some(1),
        source_path: "Jenkinsfile".to_string(),
        message_en: "Scripted Jenkinsfile (imperative Groovy 'node { ... }') detected. Groovy code is NEVER executed; static-only security analysis and a migration skeleton were produced, and automatic conversion is blocked.".to_string(),
        message_de: "Scripted Jenkinsfile (imperatives Groovy 'node { ... }') erkannt. Groovy-Code wird NIEMALS ausgeführt; es wurden ausschliesslich eine statische Sicherheitsanalyse und ein Migrationsgerüst erstellt, und die automatische Konvertierung ist blockiert.".to_string(),
        manual_step_en: "Refactor the Scripted Jenkinsfile into a Declarative 'pipeline { ... }' definition or recreate its imperative Groovy logic natively in the target CI platform YAML.".to_string(),
        manual_step_de: "Überführen Sie das Scripted Jenkinsfile in eine deklarative 'pipeline { ... }'-Definition oder bilden Sie die imperative Groovy-Logik nativ im Ziel-CI-YAML ab.".to_string(),
    });

    // Extract top-level/global env assignments, sensitive defs, and credential references across the whole file
    extract_inline_env_and_secret_defs(cleaned, &mut ir.env, &mut ir.secrets_referenced);

    // Check optional node('label') label
    let mut node_label: Option<String> = None;
    for (_, args, _, _) in find_all_call_blocks(cleaned, 0, "node") {
        if let Some(lbl) = extract_first_string(args) {
            node_label = Some(lbl);
            break;
        }
    }

    // Collect all stage('Name') { ... } blocks statically
    let mut raw_stages = Vec::new();
    collect_scripted_stages(cleaned, 0, &mut raw_stages);

    let mut used_ids = HashSet::new();
    let mut prev_ids: Vec<String> = Vec::new();

    for (stage_off, stage_args, stage_body, stage_inner_off) in raw_stages {
        let stage_name = extract_first_string(stage_args).unwrap_or_else(|| "Stage".to_string());
        let job_id = unique_job_id(&stage_name, &mut used_ids);
        let stage_slug = sanitize_id(&stage_name.to_ascii_lowercase());
        if !ir.stages.contains(&stage_slug) {
            ir.stages.push(stage_slug.clone());
        }

        let mut job = Job::new(job_id.clone(), stage_name.clone());
        job.name = Some(stage_name.clone());
        job.stage = Some(stage_slug);
        job.needs = prev_ids.clone();
        job.source_line = Some(line_at_offset(cleaned, stage_off));
        if let Some(ref lbl) = node_label {
            job.runs_on.push(lbl.clone());
        }

        let mut steps_out = Vec::new();
        {
            let mut ctx = StepParseCtx {
                cleaned,
                job_id: &job_id,
                job_env: &mut job.env,
                job_artifacts: &mut job.artifacts_upload,
                job_manual_approval: &mut job.manual_approval,
                secrets_referenced: &mut ir.secrets_referenced,
                diagnostics: &mut diagnostics,
            };
            parse_steps_body(
                stage_body,
                stage_inner_off,
                None,
                false,
                &mut ctx,
                &mut steps_out,
            );
        }

        if steps_out.is_empty() {
            let mut noop = Step::new(StepKind::Run {
                commands: vec![format!(
                    "echo \"TODO: migrate scripted stage '{}' manually\"",
                    stage_name
                )],
                shell: Some("sh".to_string()),
            });
            noop.source_line = job.source_line;
            steps_out.push(noop);
        }
        job.steps = steps_out;
        prev_ids = vec![job.id.clone()];
        ir.jobs.push(job);
    }

    // Ensure at least 1 placeholder job exists if no stages were named
    if ir.jobs.is_empty() {
        let job_id = "scripted_pipeline".to_string();
        ir.stages.push("scripted".to_string());
        let mut job = Job::new(job_id.clone(), "scripted_pipeline".to_string());
        job.name = Some("Scripted Pipeline (Static Skeleton)".to_string());
        job.stage = Some("scripted".to_string());
        job.source_line = Some(1);
        if let Some(ref lbl) = node_label {
            job.runs_on.push(lbl.clone());
        }

        let mut steps_out = Vec::new();
        {
            let mut ctx = StepParseCtx {
                cleaned,
                job_id: &job_id,
                job_env: &mut job.env,
                job_artifacts: &mut job.artifacts_upload,
                job_manual_approval: &mut job.manual_approval,
                secrets_referenced: &mut ir.secrets_referenced,
                diagnostics: &mut diagnostics,
            };
            // Extract any top-level/node-level commands statically
            let node_bodies = find_all_named_blocks(cleaned, 0, "node");
            let node_call_bodies = find_all_call_blocks(cleaned, 0, "node");
            if !node_bodies.is_empty() {
                for (_, nb, nb_off) in node_bodies {
                    parse_steps_body(nb, nb_off, None, false, &mut ctx, &mut steps_out);
                }
            } else if !node_call_bodies.is_empty() {
                for (_, _, nb, nb_off) in node_call_bodies {
                    parse_steps_body(nb, nb_off, None, false, &mut ctx, &mut steps_out);
                }
            } else {
                parse_steps_body(cleaned, 0, None, false, &mut ctx, &mut steps_out);
            }
        }

        if steps_out.is_empty() {
            let mut placeholder = Step::new(StepKind::Run {
                commands: vec![
                    "echo \"TODO: migrate Scripted Jenkinsfile manually (Groovy is never executed)\""
                        .to_string(),
                ],
                shell: Some("sh".to_string()),
            });
            placeholder.name = Some("Manual migration placeholder".to_string());
            placeholder.source_line = Some(1);
            steps_out.push(placeholder);
        }
        job.steps = steps_out;
        ir.jobs.push(job);
    }

    Ok(ParseOutput { ir, diagnostics })
}

/// Pure-Rust deterministic static parser for Declarative & Scripted Jenkinsfiles.
/// NEVER executes Groovy or fetches remote `@Library` repositories.
pub fn parse(input: &str, _line_index: &LineIndex) -> Result<ParseOutput, String> {
    let cleaned = strip_groovy_comments(input);
    let mut ir = PipelineIr::new(Platform::JenkinsDeclarative);
    let diagnostics: Vec<Diagnostic> = Vec::new();

    // Detect top-level @Library('...') / @Library([...]) references (never fetched remotely)
    let re = jregex();
    for cap in re.library_block.captures_iter(&cleaned) {
        let full_match = cap.get(0).unwrap();
        let inner = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        let line = line_at_offset(&cleaned, full_match.start());
        for lib_ref in extract_all_strings(inner) {
            if !lib_ref.trim().is_empty() {
                ir.includes.push(IncludeRef {
                    kind: "jenkins_shared_library".to_string(),
                    reference: lib_ref,
                    source_line: Some(line),
                    source_path: "@Library".to_string(),
                });
            }
        }
    }

    // 1. Declarative Jenkinsfile: top-level `pipeline { ... }`
    if let Some((_, pipeline_body, pipeline_inner_off)) = find_named_block(&cleaned, 0, "pipeline")
    {
        return parse_declarative_pipeline(
            &cleaned,
            pipeline_body,
            pipeline_inner_off,
            ir,
            diagnostics,
        );
    }

    // 2. Scripted Jenkinsfile: `node { ... }` / `node(...) { ... }` / standalone `stage('...') { ... }` / Groovy `def `
    if re.node_or_scripted.is_match(&cleaned)
        || re.stage_call.is_match(&cleaned)
        || re.groovy_def.is_match(&cleaned)
    {
        return parse_scripted_pipeline(&cleaned, ir, diagnostics);
    }

    Err(
        "Input is neither a Declarative Jenkinsfile ('pipeline { ... }') nor a Scripted Jenkinsfile ('node { ... }' / 'stage(...) { ... }')."
            .to_string(),
    )
}
