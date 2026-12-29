use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Fabric {
    ports: [i8; 11],
    history: BTreeMap<u8, (usize, i8)>,
}

fn units(byte: u8) -> Option<i8> {
    match byte {
        b'0'..=b'9' => Some((byte - b'0') as i8),
        b'F' => Some(10),
        b'X' => Some(-1),
        _ => None,
    }
}

impl Fabric {
    pub fn load(primary: &str, spare: &str) -> Option<Self> {
        let ports = primary
            .bytes()
            .chain(spare.bytes())
            .map(units)
            .collect::<Option<Vec<_>>>()?
            .try_into()
            .ok()?;
        Some(Self {
            ports,
            history: BTreeMap::new(),
        })
    }

    pub fn clear(&mut self) {
        self.history.clear();
    }

    pub fn change(&mut self, lane: u8, value: u8) -> Option<char> {
        let index = match lane {
            b'B' => 10,
            b'0'..=b'9' => (lane - b'0') as usize,
            _ => return None,
        };
        self.ports[index] = units(value)?;
        Some('K')
    }

    pub fn send(&mut self, key: Option<u8>, lane: usize, count: i8) -> char {
        if let Some(previous) = key.and_then(|k| self.history.get(&k)) {
            return if *previous == (lane, count) { 'D' } else { 'C' };
        }
        let selected = if self.ports[lane] >= count {
            lane
        } else if self.ports[10] >= count {
            10
        } else if self.ports[lane] < 0 && self.ports[10] < 0 {
            return 'U';
        } else {
            return 'Q';
        };
        if let Some(k) = key {
            self.history.insert(k, (lane, count));
            self.ports[selected] -= count;
        }
        if selected == lane {
            'P'
        } else {
            'B'
        }
    }
}
