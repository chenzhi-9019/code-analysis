void StartTimer(int);
void StopTimer(int);
void RegisterCallback(int);
void UnregisterCallback(int);

void work(int id, int failed) {
    StartTimer(id);
    if (failed) return;
    StopTimer(id);
}

void attach(int token, int cancelled) {
    RegisterCallback(token);
    if (cancelled) return;
    UnregisterCallback(token);
}
