mod window;
use window::Window;

fn main() {
    let mut seen = Window::default();
    for n in [2, 1, 2] {
        println!("{n} {}", seen.accept(n));
    }
}

#[test]
fn zero_is_valid_once() {
    let mut w = Window::default();
    assert!(w.accept(0));
    assert!(!w.accept(0));
}

#[test]
fn exact_age_cutoff() {
    let mut w = Window::default();
    assert!(w.accept(100));
    assert!(w.accept(37));
    assert!(!w.accept(36));
    assert!(!w.accept(37));
}

#[test]
fn large_jump_resets_bitmap() {
    let mut w = Window::default();
    assert!(w.accept(1));
    assert!(w.accept(u64::MAX));
    assert!(w.accept(u64::MAX - 1));
    assert!(!w.accept(1));
}
