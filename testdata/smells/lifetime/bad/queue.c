#include <pthread.h>
extern pthread_mutex_t jobs, ports;
void WaitResponse(void);

void pump(void) {
    pthread_mutex_lock(&jobs);
    pthread_mutex_lock(&ports);
    WaitResponse();
    pthread_mutex_unlock(&ports);
    pthread_mutex_unlock(&jobs);
}

void drain(void) {
    pthread_mutex_lock(&ports);
    pthread_mutex_lock(&jobs);
    pthread_mutex_unlock(&jobs);
    pthread_mutex_unlock(&ports);
}
