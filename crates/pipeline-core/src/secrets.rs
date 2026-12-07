use indexmap::IndexMap;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::OnceLock;

use crate::ir::{EnvValue, PipelineIr, StepKind};
use crate::model::{Diagnostic, FeatureStatus, Severity};
use crate::yaml_safe::LineIndex;

struct SecretPatterns {
    ghp: Regex,
    github_pat: Regex,
    glpat: Regex,
    aws_akia: Regex,
    pem_private_key: Regex,
    stripe_live: Regex,
    slack_bot: Regex,
    jwt: Regex,
    sensitive_key: Regex,
    shell_assign: Regex,
    gha_secret_ref: Regex,
}

fn patterns() -> &'static SecretPatterns {
    static PATS: OnceLock<SecretPatterns> = OnceLock::new();
    PATS.get_or_init(|| SecretPatterns {
        ghp: Regex::new(r"ghp_[A-Za-z0-9]{20,}").unwrap(),
        github_pat: Regex::new(r"github_pat_[A-Za-z0-9_]{20,}").unwrap(),
        glpat: Regex::new(r"glpat-[A-Za-z0-9_\-]{16,}").unwrap(),
        aws_akia: Regex::new(r"AKIA[0-9A-Z]{16}").unwrap(),
        pem_private_key: Regex::new(
            r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z0-9 ]*PRIVATE KEY-----|$)",
        )
        .unwrap(),
        stripe_live: Regex::new(r"sk_live_[A-Za-z0-9]{16,}").unwrap(),
        slack_bot: Regex::new(r"xoxb-[0-9A-Za-z\-]{16,}").unwrap(),
        jwt: Regex::new(r"eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]*").unwrap(),
        sensitive_key: Regex::new(
            r"(?i)(?:^|[_\-\.])(TOKEN|SECRET|PASSWORD|PASSWD|API_KEY|APIKEY|PRIVATE_KEY|ACCESS_KEY|CLIENT_SECRET)(?:$|[_\-\.])|(?i)(TOKEN|SECRET|PASSWORD|PASSWD|API_KEY|PRIVATE_KEY)$",
        )
        .unwrap(),
        shell_assign: Regex::new(
            r#"(?m)\b(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*(?:TOKEN|SECRET|PASSWORD|PASSWD|API_KEY|APIKEY|PRIVATE_KEY)[A-Za-z0-9_]*)\s*=\s*(?:"([^"\n]+)"|'([^'\n]+)'|([^\s;|&`'"$]+))"#,
        )
        .unwrap(),
        gha_secret_ref: Regex::new(r"\$\{\{\s*secrets\.([A-Za-z_][A-Za-z0-9_]*)\s*\}\}").unwrap(),
    })
}

/// Returns true if a string looks like a safe expression / variable reference rather than a literal secret.
pub fn is_expression_or_var_ref(val: &str) -> bool {
    let t = val.trim();
    if t.is_empty() {
        return true;
    }
    if t.contains("${{") && t.contains("}}") {
        return true;
    }
    if t.starts_with('$') && !t.contains(' ') {
        return true;
    }
    if t.starts_with("${") && t.ends_with('}') && !t.contains(' ') {
        return true;
    }
    // Common non-secret boolean / empty / placeholder values
    let lower = t.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "true" | "false" | "yes" | "no" | "none" | "null" | "0" | "1"
    ) {
        return true;
    }
    // Already redacted placeholder
    if t.starts_with("REDACTED_") || t.contains("REDACTED_SECRET") {
        return true;
    }
    false
}

/// Check if a key name indicates a secret credential.
pub fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    // Exclude clearly non-secret metadata keys
    if matches!(
        lower.as_str(),
        "token_type"
            | "secret_scanning"
            | "password_policy"
            | "token_ttl"
            | "token_lifetime"
            | "secrets"
    ) {
        return false;
    }
    patterns().sensitive_key.is_match(key)
}

/// Extract canonical uppercase secret name from a key (e.g. `api-token` -> `API_TOKEN`).
pub fn canonical_secret_name(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for ch in key.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "REDACTED_SECRET".to_string()
    } else if trimmed.chars().next().unwrap().is_ascii_digit() {
        format!("SECRET_{}", trimmed)
    } else {
        trimmed
    }
}

/// Extract all `${{ secrets.NAME }}` references from any string.
pub fn extract_gha_secret_refs(text: &str, out: &mut BTreeSet<String>) {
    for cap in patterns().gha_secret_ref.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            out.insert(m.as_str().to_string());
        }
    }
}

/// Detect known high-confidence secret token patterns in text.
/// Returns list of `(pattern_label, matched_raw_value)`.
pub fn find_secret_token_patterns(text: &str) -> Vec<(&'static str, String)> {
    let p = patterns();
    let checks: [(&'static str, &Regex); 8] = [
        ("GitHub personal access token", &p.ghp),
        ("GitHub fine-grained token", &p.github_pat),
        ("GitLab personal access token", &p.glpat),
        ("AWS access key ID", &p.aws_akia),
        ("PEM private key", &p.pem_private_key),
        ("Stripe live secret key", &p.stripe_live),
        ("Slack bot token", &p.slack_bot),
        ("JWT credential", &p.jwt),
    ];
    let mut found = Vec::new();
    for (label, re) in checks {
        for m in re.find_iter(text) {
            found.push((label, m.as_str().to_string()));
        }
    }
    found
}

#[derive(Debug, Default)]
pub struct SecretScanReport {
    pub literals_redacted: usize,
    pub redacted_raw_values: Vec<String>,
    pub redacted_secret_names: BTreeSet<String>,
    pub diagnostics: Vec<Diagnostic>,
}

fn push_secret_diagnostic(
    report: &mut SecretScanReport,
    kind_en: &str,
    kind_de: &str,
    placeholder: &str,
    source_path: String,
    source_line: Option<usize>,
) {
    report.literals_redacted += 1;
    report.redacted_secret_names.insert(placeholder.to_string());
    report.diagnostics.push(Diagnostic {
        code: "PL-SEC-SECRET-LITERAL".to_string(),
        severity: Severity::Blocker,
        status: FeatureStatus::Blocked,
        feature: "secrets".to_string(),
        source_line,
        source_path,
        message_en: format!(
            "Hardcoded {} detected and redacted; replaced with secret reference '{}'. Literal secret values are never emitted in converted YAML.",
            kind_en, placeholder
        ),
        message_de: format!(
            "Hartcodiertes {} erkannt und geschwärzt; durch Secret-Referenz '{}' ersetzt. Literale Secret-Werte werden niemals im konvertierten YAML ausgegeben.",
            kind_de, placeholder
        ),
        manual_step_en: format!(
            "Revoke and rotate the leaked credential immediately, then store the new value as secret '{}' in the target CI platform secret store.",
            placeholder
        ),
        manual_step_de: format!(
            "Widerrufen und rotieren Sie das geleakte Zugangsmerkmal sofort und speichern Sie den neuen Wert als Secret '{}' im Secret-Store der Ziel-CI-Plattform.",
            placeholder
        ),
    });
}

fn scan_env_map(
    map: &mut IndexMap<String, EnvValue>,
    path_prefix: &str,
    secrets_referenced: &mut BTreeSet<String>,
    line_index: &LineIndex,
    base_line: usize,
    report: &mut SecretScanReport,
) {
    let keys: Vec<String> = map.keys().cloned().collect();
    for key in keys {
        let Some(val) = map.get(&key).cloned() else {
            continue;
        };
        let path = format!("{}.{}", path_prefix, key);
        match val {
            EnvValue::SecretRef(name) => {
                secrets_referenced.insert(name);
            }
            EnvValue::Expression(expr) => {
                extract_gha_secret_refs(&expr, secrets_referenced);
                // Even inside an expression string, scan for leaked literal tokens
                let matches = find_secret_token_patterns(&expr);
                if !matches.is_empty() {
                    let secret_name = canonical_secret_name(&key);
                    for (label, raw) in matches {
                        let line = line_index
                            .find_substring(&raw, base_line)
                            .or_else(|| line_index.find_key(&key, base_line));
                        report.redacted_raw_values.push(raw);
                        push_secret_diagnostic(report, label, label, &secret_name, path.clone(), line);
                    }
                    secrets_referenced.insert(secret_name.clone());
                    map.insert(key, EnvValue::SecretRef(secret_name));
                }
            }
            EnvValue::Literal(lit) => {
                extract_gha_secret_refs(&lit, secrets_referenced);
                let token_matches = find_secret_token_patterns(&lit);
                if !token_matches.is_empty() {
                    let secret_name = canonical_secret_name(&key);
                    for (label, raw) in token_matches {
                        let line = line_index
                            .find_substring(&raw, base_line)
                            .or_else(|| line_index.find_key(&key, base_line));
                        report.redacted_raw_values.push(raw);
                        push_secret_diagnostic(report, label, label, &secret_name, path.clone(), line);
                    }
                    secrets_referenced.insert(secret_name.clone());
                    map.insert(key, EnvValue::SecretRef(secret_name));
                } else if is_sensitive_key(&key)
                    && !is_expression_or_var_ref(&lit)
                    && lit.trim().len() >= 4
                {
                    let secret_name = canonical_secret_name(&key);
                    let line = line_index
                        .find_substring(lit.trim(), base_line)
                        .or_else(|| line_index.find_key(&key, base_line));
                    report.redacted_raw_values.push(lit.trim().to_string());
                    push_secret_diagnostic(
                        report,
                        &format!("secret value in key '{}'", key),
                        &format!("Secret-Wert im Schlüssel '{}'", key),
                        &secret_name,
                        path,
                        line,
                    );
                    secrets_referenced.insert(secret_name.clone());
                    map.insert(key, EnvValue::SecretRef(secret_name));
                } else if is_sensitive_key(&key) && lit.trim().starts_with('$') {
                    // Track referenced secret variable name like $DEPLOY_TOKEN, ${DEPLOY_TOKEN}, or $(DEPLOY_TOKEN)
                    let var = lit
                        .trim()
                        .trim_start_matches('$')
                        .trim_matches(|c| c == '{' || c == '}' || c == '(' || c == ')');
                    if !var.is_empty() && var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        secrets_referenced.insert(var.to_string());
                    }
                }
            }
        }
    }
}

fn scan_command_line(
    cmd: &mut String,
    path: &str,
    secrets_referenced: &mut BTreeSet<String>,
    line_index: &LineIndex,
    base_line: usize,
    report: &mut SecretScanReport,
) {
    extract_gha_secret_refs(cmd, secrets_referenced);

    // 1. Scan for known high-confidence token patterns
    let token_matches = find_secret_token_patterns(cmd);
    if !token_matches.is_empty() {
        for (label, raw) in token_matches {
            let line = line_index.find_substring(&raw, base_line);
            let placeholder = "REDACTED_SECRET";
            *cmd = cmd.replace(&raw, &format!("${{{}}}", placeholder));
            report.redacted_raw_values.push(raw);
            secrets_referenced.insert(placeholder.to_string());
            push_secret_diagnostic(report, label, label, placeholder, path.to_string(), line);
        }
    }

    // 2. Scan for shell assignments to sensitive variable names: KEY=literal
    let p = patterns();
    let mut replacements: Vec<(String, String, String, String)> = Vec::new();
    for cap in p.shell_assign.captures_iter(cmd) {
        let full = cap.get(0).unwrap().as_str();
        let var_name = cap.get(1).unwrap().as_str();
        let val = cap
            .get(2)
            .or_else(|| cap.get(3))
            .or_else(|| cap.get(4))
            .map(|m| m.as_str())
            .unwrap_or("");
        if val.len() >= 4 && !is_expression_or_var_ref(val) {
            let secret_name = canonical_secret_name(var_name);
            let prefix = if full.trim_start().starts_with("export") {
                format!("export {}=", var_name)
            } else {
                format!("{}=", var_name)
            };
            let safe_assign = format!("{}\"${{{}}}\"", prefix, secret_name);
            replacements.push((
                full.to_string(),
                safe_assign,
                val.to_string(),
                secret_name,
            ));
        }
    }
    for (old_assign, new_assign, raw_val, secret_name) in replacements {
        let line = line_index.find_substring(&raw_val, base_line);
        *cmd = cmd.replace(&old_assign, &new_assign);
        report.redacted_raw_values.push(raw_val);
        secrets_referenced.insert(secret_name.clone());
        push_secret_diagnostic(
            report,
            &format!("shell secret assignment '{}'", secret_name),
            &format!("Shell-Secret-Zuweisung '{}'", secret_name),
            &secret_name,
            path.to_string(),
            line,
        );
    }
}

/// Actively scan and redact all literal secrets across the entire Pipeline IR.
/// Guarantees that literal secrets are replaced with safe secret references and tracked.
pub fn scan_and_redact_ir(ir: &mut PipelineIr, line_index: &LineIndex) -> SecretScanReport {
    let mut report = SecretScanReport::default();

    // Top-level env
    scan_env_map(
        &mut ir.env,
        "env",
        &mut ir.secrets_referenced,
        line_index,
        1,
        &mut report,
    );

    // Default services
    for svc in &mut ir.default_services {
        let p = format!("services.{}.env", svc.name);
        scan_env_map(
            &mut svc.env,
            &p,
            &mut ir.secrets_referenced,
            line_index,
            1,
            &mut report,
        );
    }

    // Default scripts
    for (idx, cmd) in ir.default_before_script.iter_mut().enumerate() {
        scan_command_line(
            cmd,
            &format!("default.before_script[{}]", idx),
            &mut ir.secrets_referenced,
            line_index,
            1,
            &mut report,
        );
    }
    for (idx, cmd) in ir.default_after_script.iter_mut().enumerate() {
        scan_command_line(
            cmd,
            &format!("default.after_script[{}]", idx),
            &mut ir.secrets_referenced,
            line_index,
            1,
            &mut report,
        );
    }

    // Jobs & steps
    for job in &mut ir.jobs {
        let job_line = job.source_line.unwrap_or(1);
        let job_path = format!("jobs.{}", job.id);

        scan_env_map(
            &mut job.env,
            &format!("{}.env", job_path),
            &mut ir.secrets_referenced,
            line_index,
            job_line,
            &mut report,
        );

        for svc in &mut job.services {
            let p = format!("{}.services.{}.env", job_path, svc.name);
            scan_env_map(
                &mut svc.env,
                &p,
                &mut ir.secrets_referenced,
                line_index,
                job_line,
                &mut report,
            );
        }

        for (s_idx, step) in job.steps.iter_mut().enumerate() {
            let step_line = step.source_line.unwrap_or(job_line);
            let step_path = format!("{}.steps[{}]", job_path, s_idx);

            scan_env_map(
                &mut step.env,
                &format!("{}.env", step_path),
                &mut ir.secrets_referenced,
                line_index,
                step_line,
                &mut report,
            );

            match &mut step.kind {
                StepKind::Run { commands, .. } => {
                    for cmd in commands.iter_mut() {
                        scan_command_line(
                            cmd,
                            &format!("{}.run", step_path),
                            &mut ir.secrets_referenced,
                            line_index,
                            step_line,
                            &mut report,
                        );
                    }
                }
                StepKind::Action { with, .. } => {
                    scan_env_map(
                        with,
                        &format!("{}.with", step_path),
                        &mut ir.secrets_referenced,
                        line_index,
                        step_line,
                        &mut report,
                    );
                }
                StepKind::Plugin { settings, .. } => {
                    scan_env_map(
                        settings,
                        &format!("{}.settings", step_path),
                        &mut ir.secrets_referenced,
                        line_index,
                        step_line,
                        &mut report,
                    );
                }
                StepKind::Checkout { .. }
                | StepKind::Cache(_)
                | StepKind::ArtifactUpload(_)
                | StepKind::ArtifactDownload(_) => {}
            }
        }
    }

    report
}

/// Deterministically redact all detected literal secret values and high-confidence credential patterns
/// from raw source text (YAML or Jenkinsfile) so side-by-side comparison views never echo secret values.
pub fn redact_raw_source(input: &str, detected_literals: &[String]) -> String {
    const PLACEHOLDER: &str = "<REDACTED_SECRET_LITERAL>";
    let mut sanitized = input.to_string();

    // 1. Replace any exact secret literal values already discovered during IR scanning (longest first)
    let mut sorted_lits: Vec<&String> = detected_literals
        .iter()
        .filter(|s| s.trim().len() >= 4)
        .collect();
    sorted_lits.sort_by(|a, b| b.len().cmp(&a.len()));
    for raw in sorted_lits {
        if sanitized.contains(raw.as_str()) {
            sanitized = sanitized.replace(raw.as_str(), PLACEHOLDER);
        }
    }

    // 2. Replace all high-confidence secret token regex patterns (including comments or unparsed fields)
    let p = patterns();
    let token_regexes: [&Regex; 8] = [
        &p.ghp,
        &p.github_pat,
        &p.glpat,
        &p.aws_akia,
        &p.pem_private_key,
        &p.stripe_live,
        &p.slack_bot,
        &p.jwt,
    ];
    for re in token_regexes {
        sanitized = re.replace_all(&sanitized, PLACEHOLDER).into_owned();
    }

    // 3. Redact shell/Groovy inline sensitive assignments (e.g. API_TOKEN="hardcoded...")
    let shell_matches: Vec<String> = p
        .shell_assign
        .captures_iter(&sanitized)
        .filter_map(|cap| {
            let val = cap
                .get(2)
                .or_else(|| cap.get(3))
                .or_else(|| cap.get(4))
                .map(|m| m.as_str())?;
            if val.len() >= 4 && !is_expression_or_var_ref(val) {
                Some(val.to_string())
            } else {
                None
            }
        })
        .collect();
    for raw in shell_matches {
        sanitized = sanitized.replace(&raw, PLACEHOLDER);
    }

    // 4. Redact YAML key: value assignments on sensitive keys (e.g. `DEPLOY_PASSWORD: "supersecret"`)
    static YAML_SENSITIVE_KV: OnceLock<Regex> = OnceLock::new();
    let kv_re = YAML_SENSITIVE_KV.get_or_init(|| {
        Regex::new(
            r#"(?m)^([ \t-]*['"]?([A-Za-z_][A-Za-z0-9_\-\.]*)['"]?\s*:\s*)(['"]?)([^\r\n#]+?)(['"]?)([ \t]*(?:#.*)?)$"#,
        )
        .unwrap()
    });
    let mut lines_out = Vec::new();
    for line in sanitized.lines() {
        if let Some(cap) = kv_re.captures(line) {
            let prefix = cap.get(1).map(|m| m.as_str()).unwrap_or("");
            let key = cap.get(2).map(|m| m.as_str()).unwrap_or("");
            let q1 = cap.get(3).map(|m| m.as_str()).unwrap_or("");
            let val = cap.get(4).map(|m| m.as_str()).unwrap_or("").trim();
            let q2 = cap.get(5).map(|m| m.as_str()).unwrap_or("");
            let suffix = cap.get(6).map(|m| m.as_str()).unwrap_or("");
            if is_sensitive_key(key)
                && val.len() >= 4
                && !is_expression_or_var_ref(val)
                && !val.starts_with('{')
                && !val.starts_with('[')
                && !val.starts_with('|')
                && !val.starts_with('>')
            {
                lines_out.push(format!("{}{}{}{}{}", prefix, q1, PLACEHOLDER, q2, suffix));
                continue;
            }
        }
        lines_out.push(line.to_string());
    }

    let mut out = lines_out.join("\n");
    if input.ends_with('\n') && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

