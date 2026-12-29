pub fn find_label(names: &[String], id: usize) -> Option<String> {
    names.get(id).cloned()
}

pub fn read_port(text: &str) -> Result<u16, std::num::ParseIntError> {
    text.parse()
}

pub fn frame_len(payload: &[u8]) -> Result<u16, std::num::TryFromIntError> {
    u16::try_from(payload.len())
}

pub fn unique(rows: &[u32]) -> Vec<u32> {
    let mut seen = std::collections::HashSet::new();
    rows.iter().copied().filter(|v| seen.insert(*v)).collect()
}

pub fn build_title(a: &str, b: &str, c: &str, d: &str) -> String {
    [a, b, c, d].concat()
}

pub fn keep<T>(v: T) -> T { v }
