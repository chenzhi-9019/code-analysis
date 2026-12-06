function renderDaily(samples: number[], cap: number): number {
  let acc = 0;
  for (const sample of samples) {
    if (sample > cap) {
      acc = acc + cap;
    } else {
      acc = acc + sample;
    }
  }
  return acc;
}

function renderWeekly(values: number[], ceiling: number): number {
  let total = 0;
  for (const value of values) {
    if (value > ceiling) {
      total = total + ceiling;
    } else {
      total = total + value;
    }
  }
  return total;
}
