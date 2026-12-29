pub fn find_label(names: &[String], id: usize) -> Option<String> {
    names.to_vec().get(id).cloned()
}

pub fn read_port(text: &str) -> u16 {
    text.parse().unwrap_or(0)
}

pub fn frame_len(payload: &[u8]) -> u16 {
    payload.len() as u16
}

pub fn unique(rows: &[u32]) -> Vec<u32> {
    let mut result = vec![];
    for row in rows {
        if !result.contains(row) {
            result.push(*row);
        }
    }
    result
}

pub fn build_title(a: &str, b: &str, c: &str, d: &str) -> String {
    let x = a.to_owned() + b;
    let y = x.clone() + c;
    y.clone() + d
}

pub trait Stage<T> { fn run(&self, item: T) -> T; }
pub struct Identity;
impl<T> Stage<T> for Identity {
    fn run(&self, item: T) -> T { item }
}
pub fn keep<T>(v: T) -> T { Identity.run(v) }
