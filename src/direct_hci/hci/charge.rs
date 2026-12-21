//! Optional read-only probes. Never participate in setup retries or input liveness.
use super::{BdAddr, ControllerKind, Duration, Instant};

const VOLTAGE: u8 = 0x50;
const GPIO: u8 = 0x52;
const PERIOD: Duration = Duration::from_secs(30);
const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub(super) struct Poll {
    start: Instant,
    limit: Duration,
    voltage: Instant,
    gpio: Option<Instant>,
    pending: Option<(u8, Instant)>,
    high: u8,
    failures: u8,
    stopped: bool,
}

fn millivolts(raw: u16) -> f64 {
    f64::from(raw) * 2.5
}

impl Poll {
    pub(super) fn configured() -> Option<Self> {
        // A single positive duration both opts in and bounds the experiment.
        let minutes = std::env::var("JOYPAIR_CHARGE_MINUTES")
            .ok()?
            .parse::<u16>()
            .ok()?;
        (minutes > 0).then(|| Self::new(Instant::now(), minutes))
    }

    pub(super) fn new(start: Instant, minutes: u16) -> Self {
        Self {
            start,
            limit: Duration::from_secs(u64::from(minutes) * 60),
            voltage: start + PERIOD,
            gpio: Some(start + Duration::from_secs(45)),
            pending: None,
            high: 0,
            failures: 0,
            stopped: false,
        }
    }

    fn failed(&mut self, addr: BdAddr, cmd: u8, reason: &str) {
        self.pending = None;
        tracing::warn!("charge-probe {addr} cmd=0x{cmd:02X} {reason}");
        if cmd == GPIO {
            self.gpio = None;
        } else {
            self.high = 0;
            self.failures += 1;
            if self.failures >= 3 {
                self.stopped = true;
                tracing::warn!("charge-probe {addr} stopped: three voltage failures");
            }
        }
    }

    pub(super) fn next(&mut self, now: Instant, addr: BdAddr, busy: bool) -> Option<u8> {
        if self.stopped {
            return None;
        }
        if now.duration_since(self.start) >= self.limit {
            self.stopped = true;
            self.pending = None;
            tracing::info!("charge-probe {addr} stopped: time limit");
            return None;
        }
        if let Some((cmd, sent)) = self.pending {
            if now.duration_since(sent) >= TIMEOUT {
                self.failed(addr, cmd, "ACK timeout");
            }
            return None;
        }
        if busy {
            return None;
        }
        let cmd = if now >= self.voltage {
            self.voltage = now + PERIOD;
            VOLTAGE
        } else if self.gpio.is_some_and(|at| now >= at) {
            self.gpio = Some(now + Duration::from_secs(300));
            GPIO
        } else {
            return None;
        };
        self.pending = Some((cmd, now));
        Some(cmd)
    }

    pub(super) fn send_failed(&mut self, addr: BdAddr, cmd: u8, error: &str) {
        self.failed(addr, cmd, error);
    }

    pub(super) fn reply(
        &mut self,
        addr: BdAddr,
        kind: ControllerKind,
        cmd: u8,
        ack: u8,
        data: &[u8],
    ) {
        if self.pending.map(|p| p.0) != Some(cmd) {
            return;
        }
        self.pending = None;
        match (cmd, ack, data) {
            (VOLTAGE, 0xD0, [lo, hi, ..]) => {
                let raw = u16::from_le_bytes([*lo, *hi]);
                tracing::info!(
                    "charge-probe {addr} {kind:?} raw={raw} mV={:.1}",
                    millivolts(raw)
                );
                self.failures = 0;
                self.high = if raw >= 1680 { self.high + 1 } else { 0 };
                if self.high >= 3 {
                    self.stopped = true;
                    tracing::info!("charge-probe {addr} stopped: three readings >= 1680");
                }
            }
            (GPIO, 0xD1, [value, ..]) => {
                tracing::info!("charge-probe {addr} {kind:?} gpio=0x{value:02X}");
            }
            _ => self.failed(
                addr,
                cmd,
                &format!("invalid response ack=0x{ack:02X} len={}", data.len()),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr() -> BdAddr {
        BdAddr::parse("02:AA:BB:CC:DD:19").unwrap()
    }

    #[test]
    fn voltage_scale_and_consecutive_stop() {
        assert_eq!(millivolts(1462), 3655.0);
        assert_eq!(millivolts(1489), 3722.5);
        assert_eq!(millivolts(1680), 4200.0);
        let start = Instant::now();
        let mut poll = Poll::new(start, 10);
        poll.gpio = None;
        for (i, raw) in [1680u16, 1681, 1679, 1680, 1681, 1680]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                poll.next(start + PERIOD * (i as u32 + 1), addr(), false),
                Some(VOLTAGE)
            );
            poll.reply(
                addr(),
                ControllerKind::JoyConLeft,
                VOLTAGE,
                0xD0,
                &raw.to_le_bytes(),
            );
            assert_eq!(poll.stopped, i == 5);
        }
        assert_eq!(poll.next(start + PERIOD * 7, addr(), false), None);
    }

    #[test]
    fn time_limit_and_missing_or_bad_replies() {
        let start = Instant::now();
        let mut poll = Poll::new(start, 1);
        assert_eq!(poll.next(start + PERIOD, addr(), true), None);
        assert_eq!(poll.next(start + PERIOD * 2, addr(), false), None);
        assert!(poll.stopped);
        let mut poll = Poll::new(start, 10);
        let tick = |seconds| start + Duration::from_secs(seconds);
        assert_eq!(poll.next(tick(29), addr(), false), None);
        assert_eq!(poll.next(tick(30), addr(), false), Some(VOLTAGE));
        poll.reply(addr(), ControllerKind::JoyConLeft, GPIO, 0xD1, &[0x17]);
        assert!(poll.pending.is_some());
        assert_eq!(poll.next(tick(32), addr(), false), None);
        assert_eq!(poll.next(tick(45), addr(), false), Some(GPIO));
        poll.reply(addr(), ControllerKind::JoyConLeft, GPIO, 0, &[]);
        assert!(poll.gpio.is_none());
        assert_eq!(poll.next(tick(60), addr(), false), Some(VOLTAGE));
        poll.reply(addr(), ControllerKind::JoyConLeft, VOLTAGE, 0xD0, &[1]);
        assert_eq!(poll.next(tick(90), addr(), false), Some(VOLTAGE));
        assert_eq!(poll.next(tick(92), addr(), false), None);
        assert!(poll.stopped);
    }
}
