fn render_daily(samples: &[i64], cap: i64) -> i64 {
    let mut acc = 0;
    for sample in samples {
        if *sample > cap {
            acc += cap;
        } else {
            acc += *sample;
        }
    }
    acc
}

fn render_weekly(values: &[i64], ceiling: i64) -> i64 {
    let mut total = 0;
    for value in values {
        if *value > ceiling {
            total += ceiling;
        } else {
            total += *value;
        }
    }
    total
}
