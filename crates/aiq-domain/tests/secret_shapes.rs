//! The 31 realistic secret shapes from the 2026-12 review (finding X). Before the fix 17 of them were kept in
//! full; every one must now be removed, in the setting people paste it in. All values are fake. Each is built
//! with `concat!` so no source line holds a whole token (keeps push protection and secret scanners quiet).
use aiq_domain::secrets::{MARKER, redact};

/// (setting with `{}` where the secret goes, the secret).
const CASES: &[(&str, &str)] = &[
    // Shapes removed before the review.
    ("use this key {} please", concat!("sk-ant-api03-", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789_-AbCdEf")),
    ("export OPENAI_API_KEY={}", concat!("sk-proj-", "AbCdEfGhIjKlMnOpQrStUvWx1234")),
    ("git remote set-url origin https://{}@github.com/x/y", concat!("ghp_", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789")),
    ("\"{}\"", concat!("github_pat_", "11ABCDEFG0123456789_abcdefghijklmnopqrstuvwxyz")),
    ("{}\n", concat!("glpat-", "AbCdEfGhIjKlMnOpQrSt")),
    ("SLACK_TOKEN={}", concat!("xoxb-", "123456789012-123456789012-AbCdEfGhIjKl")),
    ("key=({})", concat!("AIza", "SyAbCdEfGhIjKlMnOpQrStUvWxYz0123456")),
    ("//registry.npmjs.org/:_authToken={}", concat!("npm_", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789")),
    ("aws_access_key_id = {}", concat!("AKIA", "IOSFODNN7EXAMPLE")),
    (
        "Authorization: Bearer {}",
        concat!("eyJhbGciOiJIUzI1NiJ9", ".eyJzdWIiOiIxMjM0NTY3ODkwIn0", ".dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U"),
    ),
    ("aws_secret_access_key = {}", concat!("wJalrXUtnFEMI/K7MDENG/", "bPxRfiCYEXAMPLEKEY")),
    ("Server=db;User Id=sa;Password={};Encrypt=true", concat!("Hunter2", "Secret!")),
    ("postgres://admin:{}@db.local:5432/app", concat!("p@ss", ":w0rd")),
    (
        "DefaultEndpointsProtocol=https;AccountName=x;AccountKey={};EndpointSuffix=core",
        concat!("AbCdEfGhIjKlMnOpQrSt", "UvWxYz0123456789=="),
    ),
    // Shapes the review found kept in full.
    (
        "https://acct.blob.core.windows.net/c/f.txt?sv=2022-11-02&ss=b&sp=r&se=2026-12-31&sig={}",
        concat!("AbCdEfGhIjKlMnOp", "QrStUvWxYz01%2B23%3D"),
    ),
    ("curl -H \"Authorization: Basic {}\" https://api.example.com", concat!("YWxpY2U6", "SHVudGVyMlNlY3JldA==")),
    (
        "here is my devops PAT {} can you set up the pipeline",
        concat!("abcdefghijklmnopqrstuvwxyz234567", "abcdefghijklmnop2345"),
    ),
    ("Ocp-Apim-Subscription-Key: {}", concat!("0123456789abcdef", "0123456789abcdef")),
    ("az login --service-principal -u app --password {} --tenant t", concat!("Tr0ub4dor", "&3x")),
    (
        "{}",
        concat!(
            "-----BEGIN PGP PRIVATE KEY BLOCK-----\n\nlQOYBF",
            "xyzAbCdEf\n=AbCd\n-----END PGP PRIVATE KEY BLOCK-----"
        ),
    ),
    ("Cookie: {}", concat!("session=AbCdEf0123456789", "AbCdEf; csrftoken=Zz9Yy8Xx7Ww6")),
    ("stripe.api_key = os.environ.get('X', '{}')", concat!("sk_live_", "51AbCdEfGhIjKlMnOpQrStUv")),
    ("login with {} for the model download", concat!("hf_", "AbCdEfGhIjKlMnOpQrStUvWxYz01234567")),
    ("SENDGRID={}", concat!("SG.", "AbCdEfGhIjKlMnOpQrStUv", ".AbCdEfGhIjKlMnOpQrStUvWxYz0123456789AbCdEfG")),
    (
        "post to https://hooks.slack.com/services/{} when done",
        concat!("T0123ABCD/B0123ABCD/", "AbCdEfGhIjKlMnOpQrStUvWx"),
    ),
    (
        "webhook https://discord.com/api/webhooks/{}",
        concat!("123456789012345678/", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789"),
    ),
    ("call https://fn.azurewebsites.net/api/run?code={}", concat!("AbCdEfGhIjKlMnOpQrSt", "UvWxYz0123456789==")),
    ("the access token is {}", concat!("ya29.", "a0AfH6SMBxAbCdEfGhIjKlMnOpQrStUvWxYz")),
    ("machine github.com login me password {}", concat!("s3cr3t", "P4ssw0rd")),
    ("client secret {} for the app registration", concat!("AbC8Q~", "dEfGhIjKlMnOpQrStUvWxYz012345678.~")),
    (
        "new devops PAT {} please",
        concat!("AbCdEfGhIjKlMnOpQrStUvWxYz0123456789AbCdEfGhIjKlMnOpQrSt", "UvWxYz0123456789AbCdAZDOAbCd"),
    ),
];

#[test]
fn thirty_one_shapes() {
    assert_eq!(CASES.len(), 31);
}

#[test]
fn every_review_shape_is_removed_in_its_setting() {
    let mut kept = Vec::new();
    for (setting, secret) in CASES {
        let s = setting.replace("{}", secret);
        let (out, n) = redact(&s);
        if out.contains(secret) || n == 0 || !out.contains(MARKER) {
            kept.push(out);
        }
    }
    assert!(kept.is_empty(), "{} of {} kept:\n{}", kept.len(), CASES.len(), kept.join("\n"));
}

#[test]
fn the_text_around_the_secret_stays() {
    for (setting, secret) in CASES {
        let s = setting.replace("{}", secret);
        let out = redact(&s).0;
        for part in setting.split("{}").filter(|p| p.len() > 3) {
            // The key name before a value and the words after it still read.
            let head: String = part.chars().take(12).collect();
            assert!(out.contains(head.trim()), "lost {head:?} from {out}");
        }
    }
}

#[test]
fn a_second_pass_changes_nothing() {
    for (setting, secret) in CASES {
        let once = redact(&setting.replace("{}", secret)).0;
        assert_eq!(redact(&once), (once.clone(), 0), "{once}");
    }
}
