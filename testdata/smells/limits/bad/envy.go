package invoice

type Invoice struct { Discount int }
type Line struct { Unit, Count, Freight int }

func (i Invoice) Price(l Line) int {
    return l.Unit*l.Count + l.Freight - i.Discount
}
