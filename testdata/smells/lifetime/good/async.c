void StartTimer(int);
void StopTimer(int);
void RegisterCallback(int);
void UnregisterCallback(int);

void work(int id, int failed) {
    if (failed) return;
    StartTimer(id);
    StopTimer(id);
}

void attach(int token, int cancelled) {
    if (cancelled) return;
    RegisterCallback(token);
    UnregisterCallback(token);
}
