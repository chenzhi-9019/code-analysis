package evolve

type Account struct { Plan string; Open bool; Cents int }
type View struct { Plan string }
func (v View) Label() string { return "Plan:" + v.Plan }
type Tariffs map[string]int
func (t Tariffs) Fee(a Account) int { return t[a.Plan] }
func Encode(a Account) []any { return []any{a.Plan, a.Open, a.Cents} }

type JobPolicy struct { Wire string; Seconds int; Queue string }
var Policies = map[string]JobPolicy{
    "sync": {"SYNC/1", 8, "bulk"},
    "default": {"DEFAULT", 1, "fast"},
}

type ReadySender interface { Send([]byte) }
func Publish(job ReadySender, data []byte) { job.Send(data) }

type Adapter struct{}
func (Adapter) Write(value string) string { return value }

type Store struct { records map[string]string }
func (s Store) Save(k, v string) { s.records[k] = v }

type Report struct { CSV string }
func (r Report) String() string { return r.CSV }
