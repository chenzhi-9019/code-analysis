use crate::fabric::Fabric;

pub struct Session {
    pub live: Fabric,
    pub snapshot: Option<Fabric>,
}

impl Session {
    pub fn handle(&mut self, word: &str) -> Option<char> {
        match word.as_bytes() {
            b"[" if self.snapshot.is_none() => self.snapshot = Some(self.live.clone()),
            b"]" => {
                self.snapshot.take()?;
            }
            b"~" => self.live = self.snapshot.take()?,
            b"N" => self.live.clear(),
            [b'=', port, value] => return self.live.change(*port, *value),
            bytes => {
                let (key, request) = match bytes {
                    [letter, rest @ ..] if letter.is_ascii_uppercase() => (Some(*letter), rest),
                    _ => (None, bytes),
                };
                if let [p, q] = request {
                    if p.is_ascii_digit() && q.is_ascii_digit() {
                        return Some(self.live.send(
                            key,
                            (p - b'0') as usize,
                            (q - b'0' + 1) as i8,
                        ));
                    }
                }
                return None;
            }
        }
        Some('K')
    }
}
