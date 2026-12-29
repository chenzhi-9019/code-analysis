#[derive(Default)]
pub struct Window {
    latest: u64,
    bits: u64,
}

impl Window {
    pub fn accept(&mut self, seq: u64) -> bool {
        if seq > self.latest {
            let delta = seq - self.latest;
            self.bits = if delta >= 64 { 0 } else { self.bits << delta };
            self.latest = seq;
        }
        let age = self.latest - seq;
        if age >= 64 {
            return false;
        }
        let mask = 1 << age;
        if self.bits & mask != 0 {
            return false;
        }
        self.bits |= mask;
        true
    }
}
