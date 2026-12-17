//! A late status line says where its time went (2026-12-17, laptop on 0.1.102: 532 `AIQ-TIP-LINE-LATE` lines since
//! 12-15, up to 28% of an hour's refreshes, and 455 of them with no other core line within 3 s to explain them).
//! Its own test binary: tracing caches each callsite's interest process-wide, so a test that captures logs races
//! every other test that hits the same callsite with no subscriber.
use aiq_contracts::frames::TipLineReply;
use aiq_core::counters::Counters;
use aiq_core::pack::BundledPack;
use aiq_core::server::{RENDER_WAIT, TipLineTiming, Writer, answer_tip_line};
use aiq_core::service::Service;
use aiq_domain::PackSource;
use aiq_domain::clock::FakeClock;
use aiq_store::Store;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

const T0: i64 = 1_793_448_000_000; // 2026-10-31T12:00:00Z

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);
impl std::io::Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn answer(d: &tempfile::TempDir, received: Instant, at: Writer) -> (TipLineTiming, TipLineReply) {
    let store = Store::open(&d.path().join("aiq.db")).unwrap();
    let mut svc =
        Service::new(store, BundledPack.load().unwrap(), FakeClock::new(T0, 0), Arc::new(Counters::default())).unwrap();
    let paths = aiq_core::paths::Paths::at(d.path());
    let (tx, rx) = mpsc::channel();
    let t = answer_tip_line(&mut svc, &paths, "copilot-cli", Some("s1"), received, at, tx);
    (t, rx.try_recv().expect("the writer always replies"))
}

#[test]
fn a_late_status_line_logs_where_its_time_went_and_an_on_time_one_logs_nothing() {
    let buf = Buf::default();
    let w = buf.clone();
    let sub = tracing_subscriber::fmt().with_ansi(false).with_writer(move || w.clone()).finish();
    tracing::subscriber::set_global_default(sub).unwrap();
    let d = tempfile::TempDir::new().unwrap();

    // The writer took the refresh 80 ms after it arrived, behind a 75 ms `status` command.
    let picked = Instant::now();
    let received = picked - (RENDER_WAIT + Duration::from_millis(30));
    let (t, reply) = answer(&d, received, Writer { picked, spool_ms: 3, before: ("status", 75) });
    assert!(reply.line_plain.is_some_and(|l| !l.is_empty()), "the writer still answers in full");
    assert!(t.late(), "{t:?}");
    assert!(t.queue_ms >= 80, "queue wait measured from arrival to pickup: {t:?}");
    assert!(t.total_ms >= t.queue_ms, "{t:?}");
    assert_eq!((t.before, t.before_ms, t.spool_ms), ("status", 75, 3));
    t.log("copilot-cli");
    let log = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    let line = log.lines().find(|l| l.contains("core.tip_line_timing")).unwrap_or_else(|| panic!("no line in:\n{log}"));
    for want in
        ["queue_ms=", "spool_ms=3", "line_ms=", "presence_ms=", "total_ms=", "before=\"status\"", "before_ms=75"]
    {
        assert!(line.contains(want), "{want} missing: {line}");
    }

    // On time: no timing line.
    buf.0.lock().unwrap().clear();
    let now = Instant::now();
    let (t, _) = answer(&d, now, Writer { picked: now, spool_ms: 0, before: ("none", 0) });
    assert!(!t.late(), "{t:?}");
    t.log("copilot-cli");
    let log = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    assert!(!log.contains("core.tip_line_timing"), "{log}");
}
