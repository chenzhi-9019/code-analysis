package evolve

type Account struct {
    Plan string
    Open bool
    Cents int
}

func (a Account) Label() string { return "Plan:" + a.Plan }
func (a Account) Fee() int {
    if a.Plan == "pro" { return 500 }
    return 0
}
func (a Account) Row() []any { return []any{a.Plan, a.Open, a.Cents} }

func Serialize(kind string) string {
    if kind == "sync" { return "SYNC/1" }
    return "DEFAULT"
}
func Deadline(kind string) int {
    if kind == "sync" { return 8 }
    return 1
}
func Queue(kind string) string {
    if kind == "sync" { return "bulk" }
    return "fast"
}

type Module struct {
    Start func()
    Ready func() bool
    Send func([]byte)
}

func Publish(job Module, data []byte) {
    job.Send(data)
}

type Adapter struct { Mode string }
func (a Adapter) Write(value string) string {
    if a.Mode == "future-binary" {
        return "TODO"
    }
    return value
}

type Store struct { records map[string]string }
func (s Store) Save(k, v string) { s.records[k] = v }
type MirrorStore struct { Storage Store }
func (m MirrorStore) Save(k, v string) { m.Storage.Save(k, v) }

type Report struct { CSV string }
func (r Report) String() string { return r.CSV }
type ReportFactory struct{}
func (ReportFactory) FromCSV(text string) Report { return Report{CSV:text} }
