pub struct Link {
    pub peer: String,
    pub port: u16,
    pub retries: usize,
    pub last_seen: u64,
}

pub struct Billing {
    pub tenant: String,
    pub tax_rate: u16,
    pub paid: bool,
    pub invoice_id: String,
}

pub struct PrintJob {
    pub copies: usize,
    pub paper_width: u16,
    pub color: bool,
    pub font: String,
    pub margin: usize,
    pub duplex: bool,
}

pub struct Terminal {
    pub label: String,
    pub link: Link,
    pub billing: Billing,
    pub job: PrintJob,
}
