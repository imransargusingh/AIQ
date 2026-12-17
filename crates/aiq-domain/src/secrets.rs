//! Secret redaction at ingest (security review S2). People paste API keys, tokens, private keys and
//! connection strings into prompts. Every prompt passes through [`redact`] before it is stored, spooled
//! or put into a judge call, and each secret is replaced with [`MARKER`].
//!
//! A deterministic, tested list of well-known shapes, not a guess at entropy: a missed shape is a
//! residual risk (the store and spool are owner-only), a false hit only blanks a few characters of a
//! prompt. The canary set in the tests must never survive.
//! simplify: hand-written byte scanner instead of a regex crate (the domain crate is std-only, D3, and the
//! hook has a 100 ms p95 budget). The first trigger (about 20 shapes) fired in 2026-12 when the review's
//! 31 shapes went in; it stayed hand-written because D3 rules out a regex crate and `tests/secret_shapes.rs`
//! pins every shape. Upgrade trigger now: a shape that needs alternation inside a token, or the hook's p95
//! passing its budget.

/// What a removed secret is replaced with.
pub const MARKER: &str = "[secret removed]";

/// Token prefixes with the shortest believable tail. The tail is `[A-Za-z0-9_-]` (plus `.` for none).
const PREFIXES: &[(&str, usize)] = &[
    ("sk-", 20),         // Anthropic (sk-ant-…), OpenAI (sk-…, sk-proj-…)
    ("ghp_", 30),        // GitHub personal access token
    ("gho_", 30),        // GitHub OAuth
    ("ghu_", 30),        // GitHub user-to-server
    ("ghs_", 30),        // GitHub server-to-server
    ("ghr_", 30),        // GitHub refresh
    ("github_pat_", 30), // GitHub fine-grained PAT
    ("glpat-", 20),      // GitLab
    ("xoxb-", 10),       // Slack bot
    ("xoxa-", 10),       // Slack app
    ("xoxp-", 10),       // Slack user
    ("xoxr-", 10),       // Slack refresh
    ("xoxs-", 10),       // Slack session
    ("AIza", 35),        // Google API key
    ("npm_", 36),        // npm
    ("AKIA", 16),        // AWS access key id
    ("ASIA", 16),        // AWS temporary access key id
    ("sk_live_", 20),    // Stripe secret key
    ("sk_test_", 20),    // Stripe test secret key
    ("rk_live_", 20),    // Stripe restricted key
    ("hf_", 30),         // Hugging Face
    ("ya29.", 20),       // Google OAuth access token
];

/// Webhook addresses whose last path parts are the secret: the host stays, the path after it goes.
const WEBHOOKS: &[&str] = &["hooks.slack.com/services/", "discord.com/api/webhooks/", "discordapp.com/api/webhooks/"];

/// `key=value` / `key: value` names whose value is a secret (matched without case), with the shortest value
/// that counts. A name longer than 4 is a common word (`code=200`), so its value must also be token-like
/// (no `.` or `/`).
const KEYS: &[(&str, usize)] = &[
    ("password", 4),
    ("passwd", 4),
    ("pwd", 4),
    ("secret", 4),
    ("client_secret", 4),
    ("api_key", 4),
    ("apikey", 4),
    ("api-key", 4),
    ("access_token", 4),
    ("auth_token", 4),
    ("token", 4),
    ("accountkey", 4),
    ("sharedaccesskey", 4),
    ("aws_secret_access_key", 4),
    ("subscription-key", 4), // Azure API Management header
    ("subscription_key", 4),
    ("sig", 20),  // Azure SAS signature in a URL
    ("code", 20), // Azure Functions key in a URL
];

/// Names whose value may follow a space (`password s3cret` in .netrc). A `--name value` flag also may.
const SPACE_KEYS: &[&str] = &["password", "passwd"];

/// Longest value, URL password or key-block header looked at. Bounds the scan so a hostile 256 KB prompt
/// stays linear (hook budget); a longer value is still cut at this length.
const MAX_SCAN: usize = 512;

fn tok(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// Replace every secret in `s` with [`MARKER`]. Returns the clean text and how many were removed.
pub fn redact(s: &str) -> (String, usize) {
    let b = s.as_bytes();
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if let Some(end) = secret_at(b, i) {
            cuts.push((i, end));
            i = end;
        } else if let Some(end) = url_password_at(b, i) {
            cuts.push((i + 1, end)); // keep the `:`
            i = end;
        } else if let Some((vs, ve)) = keyed_value_at(b, i).or_else(|| cookie_at(b, i)).or_else(|| webhook_at(b, i)) {
            cuts.push((vs, ve));
            i = ve;
        } else {
            i += 1;
        }
    }
    if cuts.is_empty() {
        return (s.to_owned(), 0);
    }
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for &(a, z) in &cuts {
        // Every cut starts and ends next to an ASCII byte, so both ends are char boundaries.
        out.push_str(&s[last..a]);
        out.push_str(MARKER);
        last = z;
    }
    out.push_str(&s[last..]);
    (out, cuts.len())
}

/// A whole secret starting at `i` (prefix tokens, private-key blocks, JWTs, bearer tokens):
/// returns its end.
fn secret_at(b: &[u8], i: usize) -> Option<usize> {
    let at_word_start = i == 0 || !tok(b[i - 1]);
    let rest = &b[i..];
    if rest.starts_with(b"-----BEGIN ") {
        let head_end = find(&b[..b.len().min(i + 11 + 64)], i + 11, b"-----")?;
        let head = &b[i + 11..head_end];
        if head.ends_with(b"PRIVATE KEY") || head.ends_with(b"PRIVATE KEY BLOCK") {
            // Unterminated block (cut-off paste): remove to the end.
            return Some(
                find(b, head_end + 5, b"-----END ").and_then(|e| find(b, e + 9, b"-----")).map_or(b.len(), |e| e + 5),
            );
        }
        return None;
    }
    if !at_word_start {
        return None;
    }
    for (p, min) in PREFIXES {
        if rest.starts_with(p.as_bytes()) {
            let n = rest[p.len()..].iter().take_while(|c| tok(**c)).count();
            if n >= *min {
                return Some(i + p.len() + n);
            }
        }
    }
    if rest.starts_with(b"eyJ") {
        // JWT: three base64url segments, the first two starting `eyJ` ({" encoded).
        let seg = |from: usize| from + b[from..].iter().take_while(|c| tok(**c)).count();
        let a = seg(i);
        if a - i >= 10 && b.get(a) == Some(&b'.') && b[a + 1..].starts_with(b"eyJ") {
            let c = seg(a + 1);
            if c - a > 10 && b.get(c) == Some(&b'.') {
                let d = seg(c + 1);
                if d - c > 10 {
                    return Some(d);
                }
            }
        }
    }
    if rest.len() > 7 && rest[..7].eq_ignore_ascii_case(b"bearer ") {
        let n = rest[7..]
            .iter()
            .take_while(|c| tok(**c) || **c == b'.' || **c == b'~' || **c == b'+' || **c == b'/')
            .count();
        if n >= 20 {
            return Some(i + 7 + n);
        }
    }
    if rest.len() > 6 && rest[..6].eq_ignore_ascii_case(b"basic ") {
        // HTTP Basic: base64 of `user:password`. Only text that decodes to something with a `:` counts, so
        // "Basic usage" stays.
        let n = rest[6..]
            .iter()
            .take(MAX_SCAN)
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'='))
            .count();
        if n >= 8 && base64_has_colon(&rest[6..6 + n]) {
            return Some(i + 6 + n);
        }
    }
    if rest.starts_with(b"SG.") {
        // SendGrid: SG.<22>.<43>.
        let a = 3 + rest[3..].iter().take_while(|c| tok(**c)).count();
        if a - 3 >= 20 && rest.get(a) == Some(&b'.') {
            let c = a + 1 + rest[a + 1..].iter().take_while(|c| tok(**c)).count();
            if c - a > 40 {
                return Some(i + c);
            }
        }
    }
    bare_token_at(rest).map(|n| i + n)
}

/// Tokens with no prefix that are still unmistakable, standing alone as a word: an Azure DevOps PAT (52
/// characters of lowercase base32, or 84 alphanumerics with `AZDO` at 76) and an Entra client secret (40
/// characters, `8Q~` at 3). Returns the length.
fn bare_token_at(rest: &[u8]) -> Option<usize> {
    let ends = |n: usize| rest.get(n).is_none_or(|c| !tok(*c) && *c != b'.' && *c != b'~');
    let run = rest.iter().take(85).take_while(|c| tok(**c)).count();
    if run == 52
        && ends(52)
        && rest[..52].iter().all(|c| c.is_ascii_lowercase() || (b'2'..=b'7').contains(c))
        && rest[..52].iter().any(u8::is_ascii_digit)
    {
        return Some(52);
    }
    if run == 84 && ends(84) && rest[..84].iter().all(u8::is_ascii_alphanumeric) && &rest[76..80] == b"AZDO" {
        return Some(84);
    }
    // The `8Q~` test first: it is cheap, and it keeps a run of `a.~` fast (hook budget).
    if rest.get(3..6) != Some(b"8Q~".as_slice()) {
        return None;
    }
    let run = rest.iter().take(41).take_while(|c| tok(**c) || **c == b'.' || **c == b'~').count();
    (run == 40 && ends(40)).then_some(40)
}

/// Whether standard base64 `s` decodes to bytes that hold a `:` (a `user:password` pair).
fn base64_has_colon(s: &[u8]) -> bool {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let (mut acc, mut bits) = (0u32, 0);
    for v in s.iter().take_while(|c| **c != b'=').map(|c| val(*c)) {
        let Some(v) = v else { return false };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            if (acc >> bits) & 0xff == u32::from(b':') {
                return true;
            }
        }
    }
    false
}

/// `Cookie: a=1; b=2` / `Set-Cookie: …`: the header's value to the end of the line (or a closing quote).
/// The value must hold a `=`, so "cookie: it expires" stays.
fn cookie_at(b: &[u8], i: usize) -> Option<(usize, usize)> {
    if i > 0 && b[i - 1].is_ascii_alphanumeric() {
        return None;
    }
    if b.len() < i + 7 || !b[i..i + 6].eq_ignore_ascii_case(b"cookie") {
        return None;
    }
    let mut j = i + 6;
    while b.get(j) == Some(&b' ') {
        j += 1;
    }
    if b.get(j) != Some(&b':') {
        return None;
    }
    j += 1;
    while b.get(j) == Some(&b' ') {
        j += 1;
    }
    // A cookie's first name sits right after the colon: no `=` in the first 64 bytes is not a cookie. Checking
    // that first keeps a run of "cookie:" with no match linear (hook budget; CI measured 598 ms without it).
    if !b[j..].iter().take(64).take_while(|c| !matches!(c, b'\n' | b'\r')).any(|c| *c == b'=') {
        return None;
    }
    let end = j + b[j..].iter().take(MAX_SCAN).take_while(|c| !matches!(c, b'\n' | b'\r' | b'"' | b'\'')).count();
    let end = j + b[j..end].iter().rposition(|c| !c.is_ascii_whitespace()).map_or(0, |p| p + 1);
    b[j..end].contains(&b'=').then_some((j, end))
}

/// `https://hooks.slack.com/services/T…/B…/…`: when a webhook host starts at `i`, the span of its secret path.
fn webhook_at(b: &[u8], i: usize) -> Option<(usize, usize)> {
    let h = WEBHOOKS.iter().find(|h| b[i..].starts_with(h.as_bytes()))?;
    let start = i + h.len();
    let n = b[start..].iter().take(MAX_SCAN).take_while(|c| tok(**c) || **c == b'/').count();
    (n >= 20).then_some((start, start + n))
}

/// `scheme://user:PASSWORD@host`: when `i` is the `:` before the password, the password's end.
fn url_password_at(b: &[u8], i: usize) -> Option<usize> {
    let _ = b.get(i).filter(|c| **c == b':')?;
    // Walk back over the user name to `//`.
    let mut u = i;
    while u > 0 && (tok(b[u - 1]) || b[u - 1] == b'.' || b[u - 1] == b'%') {
        u -= 1;
    }
    if u == i || u < 3 || &b[u - 3..u] != b"://" {
        return None;
    }
    // The password ends at the last `@` before the host (a stray `@` in it is common even though URLs
    // should encode it).
    let span = b[i + 1..].iter().take(MAX_SCAN).take_while(|c| !c.is_ascii_whitespace() && **c != b'/').count();
    let at = b[i + 1..i + 1 + span].iter().rposition(|c| *c == b'@')?;
    (at > 0 && !b[i + 1..].starts_with(MARKER.as_bytes())).then_some(i + 1 + at)
}

/// `password=VALUE`, `"api_key": "VALUE"`, `Password=VALUE;`: when a key name starts at `i`, the value's
/// span (the key stays, so the prompt still reads).
fn keyed_value_at(b: &[u8], i: usize) -> Option<(usize, usize)> {
    if i > 0 && (b[i - 1].is_ascii_alphanumeric()) {
        return None;
    }
    let &(key, min) =
        KEYS.iter().find(|(k, _)| b.len() >= i + k.len() && b[i..i + k.len()].eq_ignore_ascii_case(k.as_bytes()))?;
    let mut j = i + key.len();
    if b.get(j).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
        return None; // part of a longer word: "tokens", "secretary"
    }
    if b.get(j).is_some_and(|c| *c == b'"' || *c == b'\'') {
        j += 1; // closing quote of a JSON / YAML key
    }
    let key_end = j;
    while b.get(j) == Some(&b' ') {
        j += 1;
    }
    let mut sep = *b.get(j)?;
    let flag = i >= 2 && &b[i - 2..i] == b"--";
    if sep != b'=' && sep != b':' {
        // `--password VALUE` and .netrc's `password VALUE`.
        if j == key_end || !(flag || SPACE_KEYS.contains(&key)) {
            return None;
        }
        sep = b' ';
    } else {
        j += 1;
    }
    while b.get(j) == Some(&b' ') {
        j += 1;
    }
    let quote = b.get(j).copied().filter(|c| sep != b' ' && (*c == b'"' || *c == b'\''));
    if quote.is_some() {
        j += 1;
    }
    let start = j;
    if b[start..].starts_with(MARKER.as_bytes()) {
        return None; // already removed (a second pass)
    }
    let end = match quote {
        Some(q) => start + b[start..].iter().take(MAX_SCAN).take_while(|c| **c != q && **c != b'\n').count(),
        None => {
            start
                + b[start..]
                    .iter()
                    .take(MAX_SCAN)
                    .take_while(|c| {
                        // After a space (a shell flag) the value runs to the next space: `&` and `;` are
                        // common in passwords there.
                        !c.is_ascii_whitespace()
                            && (sep == b' ' || !matches!(c, b';' | b',' | b'&' | b'"' | b'\'' | b'}' | b')'))
                    })
                    .count()
        }
    };
    let v = &b[start..end];
    // Prose guard: "password: please reset it" is not a secret. An unquoted `:` value must look like a
    // credential (a digit or a symbol in it); `=` and quoted values need only 4 characters. A value after a
    // space must look like a credential and be at least 6 long ("use the --password flag").
    let plain_word = v.iter().all(|c| c.is_ascii_alphabetic());
    let ok = match sep {
        b' ' => v.len() >= 6 && !plain_word,
        b'=' => v.len() >= min,
        _ => v.len() >= min && (quote.is_some() || !plain_word),
    };
    let token_like = min <= 4 || !v.iter().any(|c| matches!(c, b'.' | b'/'));
    (ok && token_like).then_some((start, end))
}

fn find(b: &[u8], from: usize, pat: &[u8]) -> Option<usize> {
    (from..=b.len().checked_sub(pat.len())?).find(|&k| &b[k..k + pat.len()] == pat)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Canary secrets (fake, generated shapes). None may survive redaction.
    pub(crate) const CANARIES: &[&str] = &[
        "sk-ant-api03-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789_-AbCdEf",
        "sk-proj-AbCdEfGhIjKlMnOpQrStUvWx1234",
        "ghp_AbCdEfGhIjKlMnOpQrStUvWxYz0123456789",
        "gho_AbCdEfGhIjKlMnOpQrStUvWxYz0123456789",
        "github_pat_11ABCDEFG0123456789_abcdefghijklmnopqrstuvwxyz",
        "glpat-AbCdEfGhIjKlMnOpQrSt",
        "xoxb-123456789012-123456789012-AbCdEfGhIjKl",
        "AIzaSyAbCdEfGhIjKlMnOpQrStUvWxYz0123456",
        "npm_AbCdEfGhIjKlMnOpQrStUvWxYz0123456789",
        "AKIAIOSFODNN7EXAMPLE",
        "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        "Hunter2Secret!",
        "p@ss:w0rd",
        "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789==",
    ];

    fn clean(s: &str) -> String {
        redact(s).0
    }

    #[test]
    fn canaries_never_survive_in_their_usual_settings() {
        let settings = [
            format!("use this key {} please", CANARIES[0]),
            format!("export OPENAI_API_KEY={}", CANARIES[1]),
            format!("git remote set-url origin https://{}@github.com/x/y", CANARIES[2]),
            format!("token: {}", CANARIES[3]),
            format!("\"{}\"", CANARIES[4]),
            format!("{}\n", CANARIES[5]),
            format!("SLACK_TOKEN={}", CANARIES[6]),
            format!("key=({})", CANARIES[7]),
            format!("//registry.npmjs.org/:_authToken={}", CANARIES[8]),
            format!("aws_access_key_id = {}", CANARIES[9]),
            format!("Authorization: Bearer {}", CANARIES[10]),
            format!("aws_secret_access_key = {}", CANARIES[11]),
            format!("Server=db;User Id=sa;Password={};Encrypt=true", CANARIES[12]),
            format!("postgres://admin:{}@db.local:5432/app", CANARIES[13]),
            format!("DefaultEndpointsProtocol=https;AccountName=x;AccountKey={};EndpointSuffix=core", CANARIES[14]),
        ];
        for (s, canary) in settings.iter().zip(CANARIES) {
            let (out, n) = redact(s);
            assert!(!out.contains(canary), "canary survived: {out}");
            assert!(n >= 1 && out.contains(MARKER), "{out}");
        }
    }

    #[test]
    fn private_key_block_removed_whole_even_when_cut_off() {
        let pem = "-----BEGIN RSA PRIVATE KEY-----\nMIIEow\nIBAAK\n-----END RSA PRIVATE KEY-----";
        assert_eq!(clean(&format!("here: {pem} done")), format!("here: {MARKER} done"));
        assert_eq!(clean("a -----BEGIN OPENSSH PRIVATE KEY-----\nb3Blbn"), format!("a {MARKER}"));
        let cert = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----";
        assert_eq!(clean(cert), cert, "public material stays");
    }

    #[test]
    fn keeps_the_key_name_and_the_rest_of_the_prompt() {
        assert_eq!(clean("set password=Tr0ub4dor and retry"), format!("set password={MARKER} and retry"));
        assert_eq!(clean(r#"{"api_key": "abcd1234efgh"}"#), format!(r#"{{"api_key": "{MARKER}"}}"#));
        assert_eq!(clean("https://user:hunter22@example.com/x"), format!("https://user:{MARKER}@example.com/x"));
    }

    #[test]
    fn ordinary_prompts_are_untouched() {
        for s in [
            "fix the failing test in task-runner and ask the user for the password: they know it",
            "count tokens: the model has 200k tokens",
            "the secretary role has a password field",
            "rename sk-learn to scikit-learn",
            "see https://example.com:8080/path and http://localhost:3000",
            "the token=5 limit in config.toml",
            "use the eyJ prefix check",
            "Bearer tokens expire",
            "café ☕ résumé",
            "",
            "the response code=200 and exit code: 1",
            "code=src/main.rs:120 is where it fails",
            "the cookie: it expires after a day",
            "use the --password flag, then --token to refresh",
            "the password reset link is broken",
            "Basic usage of the API is fine",
            "Authorization: Basic is not allowed here",
            "see https://hooks.slack.com/services/ for the docs",
            "commit 0123456789abcdef0123456789abcdef01234567 and sha256 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "averyveryveryverylongidentifierwithnodigitsatallxxxx",
            "SG.config is the settings group",
        ] {
            assert_eq!(redact(s), (s.to_owned(), 0), "{s}");
        }
    }

    #[test]
    fn prefix_needs_a_word_start_and_a_long_tail() {
        assert_eq!(clean("task-AbCdEfGhIjKlMnOpQrStUvWx"), "task-AbCdEfGhIjKlMnOpQrStUvWx");
        assert_eq!(clean("ghp_short"), "ghp_short");
    }

    #[test]
    fn counts_each_secret_and_is_idempotent() {
        let s = format!("{} and {}", CANARIES[0], CANARIES[2]);
        let (once, n) = redact(&s);
        assert_eq!(n, 2);
        assert_eq!(redact(&once), (once.clone(), 0), "a second pass changes nothing");
    }

    /// The check behind `hostile_input_stays_fast`: four times the input may take at most about four times as long.
    /// A linear scan gives 4, a quadratic one 16, and the limit is 8. Runner speed cancels out of the ratio, so a slow
    /// runner can't fail it, while a quadratic scan fails on every runner. `time_at(len, i)` is called for both sizes
    /// in turn, five times, and the fastest of each is kept, so a burst of load slows both sizes alike or neither.
    /// Times under `TOO_SMALL` pass as they are: too short to matter, and too short for a steady ratio.
    fn grows_linearly(time_at: impl Fn(usize) -> std::time::Duration, n: usize) -> Result<(), String> {
        const TOO_SMALL: std::time::Duration = std::time::Duration::from_millis(50);
        let (mut small, mut full) = (std::time::Duration::MAX, std::time::Duration::MAX);
        for _ in 0..5 {
            small = small.min(time_at(n / 4));
            full = full.min(time_at(n));
        }
        if full <= TOO_SMALL || full.as_secs_f64() < 8.0 * small.as_secs_f64() {
            Ok(())
        } else {
            Err(format!("{small:?} at {} bytes, {full:?} at {n}", n / 4))
        }
    }

    #[test]
    fn the_linear_check_fails_a_quadratic_scan_and_passes_a_slow_runner() {
        use std::time::Duration;
        let linear = |ms_per_kb: f64| move |n: usize| Duration::from_secs_f64(ms_per_kb * n as f64 / 1024.0 / 1000.0);
        let quadratic = |n: usize| Duration::from_secs_f64((n as f64 / 1024.0).powi(2) / 1000.0 / 100.0);
        let n = 256 * 1024;
        // Main bdbc237, linux CI (2026-12-17): `://u:` measured 523 ms at 256 KB, linear (65, 122, 240, 479 ms for
        // 64 to 512 KB on a dev container). The old check (under 500 ms) failed that runner; this one passes it, and
        // a runner twice slower again.
        assert!(linear(523.0 / 256.0)(n) > Duration::from_millis(500), "the old check failed this");
        assert_eq!(grows_linearly(linear(523.0 / 256.0), n), Ok(()));
        assert_eq!(grows_linearly(linear(2.0 * 523.0 / 256.0), n), Ok(()));
        assert!(grows_linearly(quadratic, n).is_err(), "a quadratic scan fails");
        assert_eq!(grows_linearly(|_| Duration::from_millis(3), n), Ok(()), "too short to matter");
    }

    /// Hook budget (100 ms p95): the hook redacts up to 256 KB (`4 * MAX_PROMPT_BYTES`), so hostile 256 KB inputs
    /// must stay linear (release build: 44 ms at most, measured 2026-12-17). It checks how time grows, not a time: a fixed 500 ms bound in a debug build measured the
    /// runner, and failed linux CI twice (`cookie:` 598 ms, `://u:` 523 ms) with every input linear (DC-219).
    #[test]
    fn hostile_input_stays_fast() {
        let n = 256 * 1024;
        for unit in [
            "-----BEGIN X ",
            "_pwd:aaaaaaaaaaaaaaaa",
            "://u:",
            "a://u:p",
            "eyJ",
            "sk-",
            "password=\"",
            "x",
            "basic AAAA",
            "cookie:",
            "--password ",
            "hooks.slack.com/services/",
            "a.~",
            "SG.aaaa",
        ] {
            let (full, small) = (unit.repeat(n / unit.len()), unit.repeat(n / 4 / unit.len()));
            let time_at = |len: usize| {
                let s = if len == n { &full } else { &small };
                let t = std::time::Instant::now();
                let _ = redact(s);
                t.elapsed()
            };
            if let Err(e) = grows_linearly(time_at, n) {
                panic!("{unit}: not linear: {e}");
            }
        }
    }

    #[test]
    fn multibyte_neighbours_stay_valid_utf8() {
        let s = format!("clé→{}←fin", CANARIES[2]);
        assert_eq!(clean(&s), format!("clé→{MARKER}←fin"));
    }
}
