function renderDaily(samples, cap) {
  let acc = 0;
  samples.forEach((sample) => {
    acc += sample > cap ? cap : sample;
  });
  return acc;
}

function renderWeekly(values, ceiling) {
  let total = 0;
  values.forEach((value) => {
    total += value > ceiling ? ceiling : value;
  });
  return total;
}
