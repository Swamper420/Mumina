// Exercise the same ring with indices just before unsigned rollover.
int mpwa_ring_test(void) {
    struct ring r = {0};
    r.head = r.tail = UINT_MAX - 3;
    float data[CAP + 2];
    for (unsigned i = 0; i < CAP + 2; i++)
        data[i] = i;
    if (transfer(&r, data, CAP + 2, true) != CAP || transfer(&r, data, 2, true) != 0)
        return 0;
    memset(data, 0, sizeof data);
    if (transfer(&r, data, CAP + 2, false) != CAP)
        return 0;
    for (unsigned i = 0; i < CAP; i++)
        if (data[i] != i)
            return 0;
    return 1;
}

int mpwa_capture_count(void) {
    struct session *s = connect_session(NULL, false);
    if (!s)
        return -1;
    p_pw_thread_loop_lock(s->loop);
    int count = s->captures;
    p_pw_thread_loop_unlock(s->loop);
    mpwa_close(s);
    return count;
}
