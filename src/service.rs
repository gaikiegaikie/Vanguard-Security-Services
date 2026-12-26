use crate::menu::TIERS;
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicI32, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};
#[derive(Clone, Copy)]
pub struct Recovery {
    pub rate: i32,
    pub delay_ms: u32,
    pub cap_percent: i32,
}
pub struct Settings {
    pub wheel_button: u16,
    pub wheel_key: usize,
    pub wheel_hold: u64,
    pub foot_distance: u32,
    pub vehicle_distance: u32,
    pub recovery_seconds: u32,
    pub bleed: u32,
    pub manual: u32,
    pub ally: u32,
    pub revive_percent: u32,
    pub limit: u32,

    pub regen: Recovery,
    pub days: i64,
    pub approach: f32,
    pub legacy_tier: usize,
    pub phone: [f32; 5],
    pub prices: [i32; TIERS.len()],
    pub bars: bool,
    pub godmode: bool,
    pub friendly_fire: bool,
    pub left: f32,
    pub bottom: f32,
}
impl Settings {
    pub fn quote(&self, tier: usize, count: usize) -> Option<i32> {
        if !(1..=8).contains(&count) {
            return None;
        }
        let total = self.prices.get(tier)?.checked_mul(count as i32)?;
        (0..=999999999).contains(&total).then_some(total)
    }
    fn parse(text: &str) -> Self {
        let mut s = Settings {
            wheel_button: 4,
            wheel_key: 90,
            wheel_hold: 400,
            foot_distance: 50,
            vehicle_distance: 150,
            recovery_seconds: 10,
            bleed: 60,
            manual: 5,
            ally: 8,
            revive_percent: 30,
            limit: 2,

            days: 7,
            regen: Recovery {
                rate: 1,
                delay_ms: 15000,
                cap_percent: 75,
            },
            approach: 38.,
            legacy_tier: 0,
            phone: [58., 50., 20., 70., -14.],
            prices: [3500, 6000, 10000],
            bars: true,
            godmode: false,
            friendly_fire: false,
            left: 0.036,
            bottom: 0.245,
        };
        let mut pricing = false;
        for line in text.lines() {
            let header = line.split(';').next().unwrap_or("").trim();
            if header.starts_with('[') {
                pricing = header.eq_ignore_ascii_case("[Prices]");
                continue;
            }
            let Some((k, v)) = line.split(';').next().unwrap_or("").split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let Ok(n) = v.trim().parse::<i32>() else {
                continue;
            };
            match key.as_str() {
                "wheelbutton" => {
                    s.wheel_button = match n {
                        0 => 0,
                        1 => 4,
                        2 => 8,
                        3 => 0x300,
                        4 => 0x202,
                        _ => 4,
                    }
                }
                "wheelkey" if (0..=255).contains(&n) => s.wheel_key = n as usize,
                "wheelholdms" => s.wheel_hold = n.clamp(200, 1200) as u64,
                "footdistance" => s.foot_distance = n.clamp(15, 200) as u32,
                "vehicledistance" => s.vehicle_distance = n.clamp(60, 500) as u32,
                "recoveryseconds" => s.recovery_seconds = n.clamp(2, 60) as u32,
                "bleedoutseconds" => s.bleed = n.clamp(10, 300) as u32,
                "playerreviveseconds" => s.manual = n.clamp(1, 30) as u32,
                "allyreviveseconds" => s.ally = n.clamp(1, 30) as u32,
                "revivepercent" => s.revive_percent = n.clamp(10, 100) as u32,
                "revivelimit" => s.limit = n.clamp(0, 10) as u32,

                "days" if (1..=365).contains(&n) => s.days = n.into(),
                "legacytier" if (1..=3).contains(&n) => s.legacy_tier = (n - 1) as usize,
                "hppersecond" => s.regen.rate = n.clamp(0, 10),
                "delayseconds" => s.regen.delay_ms = n.clamp(0, 600) as u32 * 1000,
                "cappercent" => s.regen.cap_percent = n.clamp(0, 100),
                "approachmeters" => {
                    s.approach = if n >= 100 {
                        38.
                    } else {
                        n.clamp(25, 50) as f32
                    }
                }
                "phonecenterx" => s.phone[0] = n.clamp(15, 85) as f32,
                "phonecentery" => s.phone[1] = n.clamp(35, 65) as f32,
                "phonewidth" => s.phone[2] = n.clamp(12, 32) as f32,
                "phoneheight" => s.phone[3] = n.clamp(40, 88) as f32,
                "phoneslant" => s.phone[4] = n.clamp(-25, 25) as f32,
                "godmode" => s.godmode = n == 1,
                "friendlyfire" => s.friendly_fire = n == 1,
                "healthbars" => s.bars = n != 0,
                "leftpercent" => s.left = n.clamp(0, 84) as f32 / 100.,
                "bottompercent" => s.bottom = n.clamp(1, 80) as f32 / 100.,
                _ => {
                    if pricing
                        && let Some(i) = TIERS
                            .iter()
                            .position(|tier| tier.name.eq_ignore_ascii_case(&key))
                    {
                        if (0..=999999999).contains(&n) {
                            s.prices[i] = n;
                        }
                    }
                }
            }
        }
        s
    }
}
pub fn settings() -> &'static Settings {
    static S: OnceLock<Settings> = OnceLock::new();
    S.get_or_init(|| {
        Settings::parse(
            &std::fs::read_to_string(crate::data_dir().join("Security.ini")).unwrap_or_default(),
        )
    })
}

// CLOCK::GET_CLOCK_MONTH follows the zero-based RAGE month convention.
pub fn minutes(y: i32, m: i32, d: i32, h: i32, min: i32) -> Option<i64> {
    if !(1970..=2499).contains(&y)
        || !(0..12).contains(&m)
        || !(0..24).contains(&h)
        || !(0..60).contains(&min)
    {
        return None;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let lengths = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=lengths[m as usize]).contains(&d) {
        return None;
    }
    let a = i64::from(y - 1);
    let days = a * 365 + a / 4 - a / 100
        + a / 400
        + i64::from(lengths[..m as usize].iter().sum::<i32>() + d - 1);
    Some(days * 1440 + i64::from(h * 60 + min))
}

// Identical to bridge/security.cpp. No game pointers or callbacks cross runtimes.
#[repr(C)]
pub struct Channel {
    pub phone: AtomicI32,
    request: AtomicI32,
    beat: AtomicI32,
    pub balance: AtomicI32,
    pub contact: AtomicI32,
    pub shield: AtomicI32,
    pub screen: AtomicI32,
    gear: AtomicI32,
    parts: [AtomicI32; 4],
    pub phone_open: AtomicI32,
}
#[derive(Default)]
pub struct Link {
    address: usize,
    next: Option<Instant>,
    last: i32,
    seen: Option<Instant>,
}
// Staging can yield for several seconds without running Link::poll.
// Require a new bridge tick after boarding before sending a single debit.
pub enum Checkout {
    AwaitBridge {
        price: i32,
        beat: i32,
        since: Instant,
    },
    Submitted(Instant),
}
impl Checkout {
    pub fn staged(link: &Link, price: i32, since: Instant) -> Self {
        Self::AwaitBridge {
            price,
            beat: link.channel().map_or(0, |c| c.beat.load(SeqCst)),
            since,
        }
    }
    // Run after Link::poll. Only the normal poll consumes phone launches.
    pub fn advance(&mut self, link: &Link, now: Instant) -> Option<Result<(), String>> {
        match *self {
            Self::AwaitBridge { price, beat, since } => {
                if link.last == beat || !link.online() {
                    if now.saturating_duration_since(since) >= Duration::from_secs(5) {
                        return Some(Err("No VISE response. No charge.".into()));
                    }
                    return None;
                }
                if let Err(e) = link.check_price(price).and_then(|_| link.submit(price)) {
                    return Some(Err(e));
                }
                tracing::info!(price, "VSS bridge responded, BuckMe request queued");
                *self = Self::Submitted(now);
                None
            }
            Self::Submitted(sent) => {
                link.result(now.saturating_duration_since(sent) >= Duration::from_secs(5))
            }
        }
    }
}
impl Link {
    pub fn queue_item(&self, lo: u64, hi: u64, key: u32) -> bool {
        let Some(c) = self.channel() else {
            return false;
        };
        if c.gear.load(SeqCst) != 0 {
            return false;
        }
        for (cell, value) in c.parts.iter().zip([lo, lo >> 32, hi, hi >> 32]) {
            cell.store(value as i32, SeqCst)
        }
        c.gear.store(key as i32, SeqCst);
        true
    }
    pub fn poll(&mut self, now: Instant) -> bool {
        if self.address == 0 && self.next.is_none_or(|t| now >= t) {
            self.next = Some(now + Duration::from_secs(1));
            use windows_sys::Win32::{Foundation::CloseHandle, System::Memory::*};
            let name: Vec<u16> = format!("Local\\EliteSecurity_v8_{}\0", std::process::id())
                .encode_utf16()
                .collect();
            // SAFETY: fixed-size writable view of the bridge's aligned, integer-only channel.
            unsafe {
                let handle = OpenFileMappingW(FILE_MAP_WRITE, 0, name.as_ptr());
                if !handle.is_null() {
                    self.address = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, size_of::<Channel>())
                        .Value as usize;
                    CloseHandle(handle);
                }
            }
        }
        let Some(c) = self.channel() else {
            return false;
        };
        let beat = c.beat.load(SeqCst);
        let launch = c.phone.swap(0, SeqCst) != 0;
        if beat != self.last {
            self.last = beat;
            self.seen = Some(now);
        }
        launch
    }
    pub fn online(&self) -> bool {
        self.seen
            .is_some_and(|t| t.elapsed() < Duration::from_secs(4))
    }
    pub fn channel(&self) -> Option<&Channel> {
        // SAFETY: view remains mapped until Link drops, atomic access only.
        unsafe { (self.address as *const Channel).as_ref() }
    }
    pub fn check_price(&self, price: i32) -> Result<(), String> {
        if price == 0 {
            return Ok(());
        }
        if !self.online() {
            return Err("VISE phone bridge offline".into());
        }
        let balance = self.channel().ok_or("BuckMe offline")?.balance.load(SeqCst);
        if balance < 0 {
            return Err("BuckMe unavailable".into());
        }
        if balance < price {
            return Err("Insufficient BuckMe funds".into());
        }
        Ok(())
    }
    pub fn submit(&self, price: i32) -> Result<(), String> {
        if !(1..=999999999).contains(&price) {
            return Err("Invalid price".into());
        }
        self.queue(price)
    }
    fn queue(&self, price: i32) -> Result<(), String> {
        if !self.online() {
            return Err("VISE phone bridge offline".into());
        }
        let c = self.channel().ok_or("BuckMe offline")?;
        c.request
            .compare_exchange(0, price, SeqCst, SeqCst)
            .map_err(|_| "BuckMe busy")?;
        Ok(())
    }
    pub fn result(&self, cancel: bool) -> Option<Result<(), String>> {
        let c = self.channel()?;
        let v = c.request.load(SeqCst);
        if (v > 0 && !cancel) || v == -1 {
            return None;
        }
        if c.request.compare_exchange(v, 0, SeqCst, SeqCst).is_err() {
            return None;
        }
        Some(match v {
            -2 => Ok(()),
            -3 => Err("Insufficient BuckMe funds".into()),
            _ => Err("Payment unavailable. Check BuckMe.".into()),
        })
    }
    pub fn status(&self) -> String {
        if let Some(c) = self.channel().filter(|_| self.online()) {
            let bank = c.balance.load(SeqCst);
            let phone = if c.contact.load(SeqCst) == 2 {
                "VSS"
            } else if c.contact.load(SeqCst) != 0 {
                "Contacts"
            } else {
                "Phone pending"
            };
            return format!(
                "{}  /  {}",
                phone,
                if bank < 0 {
                    "BuckMe unavailable".into()
                } else {
                    format!("BuckMe ${bank}")
                }
            );
        }
        "VISE bridge offline".into()
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Memory::*;
        if let Some(c) = self.channel() {
            let request = c.request.load(SeqCst);
            if request > 0 {
                let _ = c.request.compare_exchange(request, 0, SeqCst, SeqCst);
            }
            // SAFETY: this is the view created in poll, released once.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: self.address as *mut _,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stalled_bridge_expires_before_debit() {
        let link = Link::default();
        let t = Instant::now();
        let mut checkout = Checkout::staged(&link, 8, t);
        assert_eq!(checkout.advance(&link, t + Duration::from_secs(4)), None);
        assert_eq!(
            checkout.advance(&link, t + Duration::from_secs(5)),
            Some(Err("No VISE response. No charge.".into()))
        );
    }
    #[test]
    fn week_crosses_year_and_leap_day() {
        assert_eq!(
            minutes(2027, 0, 4, 17, 55).unwrap() - minutes(2026, 11, 28, 17, 55).unwrap(),
            10080
        );
        assert_eq!(
            minutes(2028, 2, 2, 0, 0).unwrap() - minutes(2028, 1, 24, 0, 0).unwrap(),
            10080
        );
        assert!(minutes(2027, 1, 29, 0, 0).is_none());
    }
    #[test]
    #[ignore = "test-bridge.cmd builds the test host"]
    fn simulated_checkout() {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        fn load(path: &str) -> *mut std::ffi::c_void {
            let file = std::fs::canonicalize(path).unwrap();
            let path: Vec<u16> = file.to_str().unwrap().encode_utf16().chain([0]).collect();
            let module = unsafe { LoadLibraryW(path.as_ptr()) };
            assert!(!module.is_null());
            module
        }
        let host = load("target/mock/vise_core.dll");
        let bridge = load("target/release/ElitePhone.asi");
        let simulate: unsafe extern "C" fn(*mut std::ffi::c_void, i32) -> i32 = unsafe {
            std::mem::transmute(GetProcAddress(host, c"simulate".as_ptr().cast()).unwrap())
        };
        let tick = |id| unsafe { simulate(bridge, id) };
        assert_eq!(tick(-1), 1);
        assert_eq!(tick(-3), 1300);
        let mut link = Link::default();
        tick(1);
        assert!(link.poll(Instant::now()));
        assert_eq!(link.channel().unwrap().phone_open.load(SeqCst), 1);
        assert_eq!(tick(-7), 77);
        let count = tick(-6);
        assert!(count > 0);
        tick(8);
        assert!(
            !link.poll(Instant::now()),
            "duplicate launch reset the menu"
        );
        assert!(tick(-6) > count);
        assert_eq!(link.channel().unwrap().shield.load(SeqCst), 501);
        link.channel().unwrap().screen.store(0, SeqCst);
        for _ in 0..4 {
            tick(0);
        }
        assert_eq!(tick(-7), 0);
        let count = tick(-6);
        tick(0);
        assert_eq!(tick(-6), count);
        tick(8);
        assert!(link.poll(Instant::now()));
        link.channel().unwrap().screen.store(0, SeqCst);
        for _ in 0..4 {
            tick(0);
        }
        tick(2);
        assert!(link.poll(Instant::now()));
        assert!(!link.poll(Instant::now()));
        assert!(link.check_price(1).is_ok());
        link.submit(1).unwrap();
        assert!(link.result(true).unwrap().is_err());
        assert_eq!(tick(0), 1);
        link.submit(1).unwrap();
        assert!(link.submit(1).is_err());
        assert_eq!(tick(0), 0);
        assert_eq!(tick(0), 0);
        assert_eq!(link.result(false), Some(Ok(())));
        assert!(link.check_price(1).is_err());
        // Even if the cached balance check is bypassed, pocket cash is off limits.
        link.submit(1).unwrap();
        assert_eq!(tick(0), 0);
        assert!(link.result(false).unwrap().is_err());
        assert_eq!(tick(-3), 1300);
        assert_eq!(tick(-5), 8);
        link.submit(8).unwrap();
        assert!(link.submit(8).is_err());
        assert_eq!(tick(0), 0);
        assert_eq!(link.result(false), Some(Ok(())));
        assert_eq!(tick(-3), 1300);
        assert_eq!(tick(-4), 0);
        assert!(link.submit(-5).is_err());
        assert_eq!(tick(-5), 8);
        // External deposits appear at the next balance refresh (1500 ms).
        std::thread::sleep(Duration::from_millis(1600));
        // The eight-guard recording spent over six seconds staging.
        link.seen = Some(Instant::now() - Duration::from_secs(7));
        assert!(!link.online());
        let mut checkout = Checkout::staged(&link, 8, Instant::now());
        assert_eq!(checkout.advance(&link, Instant::now()), None);
        assert_eq!(link.channel().unwrap().request.load(SeqCst), 0);
        assert_eq!(tick(0), 8);
        link.poll(Instant::now());
        assert_eq!(checkout.advance(&link, Instant::now()), None);
        assert_eq!(link.channel().unwrap().request.load(SeqCst), 8);
        assert_eq!(checkout.advance(&link, Instant::now()), None);
        assert_eq!(tick(0), 0);
        assert_eq!(checkout.advance(&link, Instant::now()), Some(Ok(())));
        assert_eq!(tick(0), 0);
        assert_eq!(tick(-3), 1300);
        assert_eq!(tick(-4), 0);
        let cfg = Settings::parse(include_str!("../data/PersistentBodyguards/Security.ini"));
        assert_eq!(tick(-8), 156000);
        std::thread::sleep(Duration::from_millis(1600));
        tick(0);
        link.poll(Instant::now());
        for (tier, remaining) in [128000, 80000, 0].into_iter().enumerate() {
            let price = cfg.quote(tier, 8).unwrap();
            link.check_price(price).unwrap();
            link.submit(price).unwrap();
            assert_eq!(tick(0), remaining);
            assert_eq!(link.result(false), Some(Ok(())));
            assert_eq!(tick(-3), 1300);
        }
        assert_eq!(tick(-2), 0);
    }
    #[test]
    fn local_dispatch_handles_previous_configs() {
        for n in [100, 140, 180, 300] {
            assert_eq!(
                Settings::parse(&format!("ApproachMeters={n}")).approach,
                38.
            );
        }
        assert_eq!(Settings::parse("").approach, 38.);
        assert_eq!(Settings::parse("ApproachMeters=30").approach, 30.);
        assert_eq!(Settings::parse("ApproachMeters=99").approach, 50.);
        assert_eq!(Settings::parse("ApproachMeters=0").approach, 25.);
    }
    #[test]
    fn wheel_defaults_and_remap() {
        let s = Settings::parse(include_str!("../data/PersistentBodyguards/Security.ini"));
        assert_eq!((s.wheel_button, s.wheel_key, s.wheel_hold), (4, 90, 400));
        assert_eq!(Settings::parse("").wheel_button, 4);
        let s = Settings::parse("WheelButton=0\nWheelKey=0\nWheelHoldMs=1");
        assert_eq!((s.wheel_button, s.wheel_key, s.wheel_hold), (0, 0, 200));
    }
    #[test]
    fn shipped_tier_prices() {
        let text = include_str!("../data/PersistentBodyguards/Security.ini");
        let cfg = Settings::parse(text);
        assert!(!text.contains("[Testing]"));
        for (tier, rate) in [3500, 6000, 10000].into_iter().enumerate() {
            assert!(
                text.lines()
                    .any(|l| l == format!("{}={}", TIERS[tier].name, rate))
            );
            for count in 1..=8 {
                assert_eq!(cfg.quote(tier, count), Some(rate * count as i32));
            }
        }
        assert_eq!(cfg.legacy_tier, 0);
        assert_eq!(Settings::parse("LegacyTier=3").legacy_tier, 2);
        assert_eq!(Settings::parse("LegacyTier=-1").legacy_tier, 0);
        assert_eq!(
            (cfg.regen.rate, cfg.regen.delay_ms, cfg.regen.cap_percent),
            (1, 15000, 75)
        );
        let r = Settings::parse("HPPerSecond=0\nDelaySeconds=-9\nCapPercent=300").regen;
        assert_eq!((r.rate, r.delay_ms, r.cap_percent), (0, 0, 100));
        assert_eq!(cfg.days, 7);
        assert_eq!(cfg.prices, [3500, 6000, 10000]);
    }
    #[test]
    fn custom_tier_prices_and_legacy_config() {
        let c = Settings::parse("Days=7\n[Prices]\nStandard=0\ntACTICAL=450 ; custom\nElite=-1");
        assert_eq!(c.prices, [0, 450, 10000]);
        assert_eq!(c.quote(1, 3), Some(1350));
        assert_eq!(c.quote(0, 0), None);
        assert_eq!(c.quote(3, 1), None);
        assert_eq!(c.quote(2, 9), None);
        assert_eq!(
            Settings::parse("[Prices]\nElite=999999999").quote(2, 8),
            None
        );
        assert_eq!(
            Settings::parse("[Prices]\nPrivate security=1\nCorporate A=1").prices,
            [3500, 6000, 10000]
        );
    }
}

#[test]
fn combat_ini_defaults_and_independent_overrides() {
    for (ini, god, ff) in [
        ("", false, false),
        ("Godmode=1", true, false),
        ("FriendlyFire=1", false, true),
        ("Godmode=0\nFriendlyFire=0", false, false),
        ("Godmode=2\nFriendlyFire=2", false, false),
    ] {
        let s = Settings::parse(ini);
        assert_eq!((s.godmode, s.friendly_fire), (god, ff));
    }
}
