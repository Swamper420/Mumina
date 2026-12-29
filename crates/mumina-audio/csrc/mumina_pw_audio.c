// Native PipeWire playback capture. Only process_audio runs on the real-time thread.
// The registry, stream state and all proxy lifetimes belong to the thread loop.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <poll.h>
#include <limits.h>
#include <pthread.h>
#include <stdatomic.h>
#include <sys/eventfd.h>
#include <unistd.h>
#include <pipewire/pipewire.h>
#include <spa/param/audio/format-utils.h>

#define FUNCTIONS(X)                                                                                         \
    X(pw_init)                                                                                               \
    X(pw_thread_loop_new)                                                                                    \
    X(pw_thread_loop_destroy)                                                                                \
    X(pw_thread_loop_start)                                                                                  \
    X(pw_thread_loop_stop)                                                                                   \
    X(pw_thread_loop_lock)                                                                                   \
    X(pw_thread_loop_unlock)                                                                                 \
    X(pw_thread_loop_signal)                                                                                 \
    X(pw_thread_loop_get_time)                                                                               \
    X(pw_thread_loop_timed_wait_full)                                                                        \
    X(pw_thread_loop_get_loop)                                                                               \
    X(pw_context_new)                                                                                        \
    X(pw_context_connect)                                                                                    \
    X(pw_context_destroy)                                                                                    \
    X(pw_core_disconnect)                                                                                    \
    X(pw_properties_new)                                                                                     \
    X(pw_stream_new)                                                                                         \
    X(pw_stream_add_listener)                                                                                \
    X(pw_stream_connect)                                                                                     \
    X(pw_stream_destroy)                                                                                     \
    X(pw_stream_get_node_id)                                                                                 \
    X(pw_stream_dequeue_buffer)                                                                              \
    X(pw_stream_queue_buffer)                                                                                \
    X(pw_proxy_destroy)
#define DECLARE(name) static __typeof__(&name) p_##name;
FUNCTIONS(DECLARE)
static pthread_once_t once = PTHREAD_ONCE_INIT;
static int loaded;
static void load(void) {
    void *lib = dlopen("libpipewire-0.3.so.0", RTLD_NOW | RTLD_LOCAL);
    if (!lib)
        return;
#define LOAD(name)                                                                                           \
    if (!(p_##name = dlsym(lib, #name)))                                                                     \
        return;
    FUNCTIONS(LOAD)
    p_pw_init(NULL, NULL);
    loaded = 1;
}
int mpwa_available(void) {
    pthread_once(&once, load);
    return loaded;
}

#define CAP 32768u
_Static_assert(ATOMIC_INT_LOCK_FREE == 2, "audio indices must be lock-free");
struct ring {
    atomic_uint head, tail;
    float samples[CAP];
};
static unsigned transfer(struct ring *r, float *data, unsigned len, bool write_side) {
    atomic_uint *own = write_side ? &r->head : &r->tail;
    atomic_uint *other = write_side ? &r->tail : &r->head;
    unsigned pos = atomic_load_explicit(own, memory_order_relaxed);
    unsigned opposite = atomic_load_explicit(other, memory_order_acquire);
    unsigned room = write_side ? CAP - (pos - opposite) : opposite - pos;
    unsigned n = SPA_MIN(room, len) & ~1u;
    unsigned off = pos % CAP, first = SPA_MIN(n, CAP - off);
    if (write_side) {
        memcpy(r->samples + off, data, first * sizeof(float));
        memcpy(r->samples, data + first, (n - first) * sizeof(float));
    } else {
        memcpy(data, r->samples + off, first * sizeof(float));
        memcpy(data + first, r->samples, (n - first) * sizeof(float));
    }
    atomic_store_explicit(own, pos + n, memory_order_release);
    return n;
}
struct node {
    struct pw_client *client;
    struct spa_hook client_hook;
    char *client_binary;
    unsigned client_pid;
    struct session *s;
    struct node *next;
    struct pw_node *proxy;
    struct spa_hook hook;
    uint32_t id;
    char *key, *name;
};
struct port {
    struct port *next;
    uint32_t id, node;
    bool output;
    int mask;
    struct pw_proxy *link[2];
    uint32_t input[2];
};
struct session {
    int captures;
    struct pw_thread_loop *loop;
    bool started;
    struct pw_context *ctx;
    struct pw_core *core;
    struct pw_registry *registry;
    struct pw_stream *stream;
    struct spa_hook core_hook, registry_hook, stream_hook;
    int seq, done;
    atomic_int error;
    char *filter;
    struct node *nodes;
    struct port *ports;
    int event;
    struct ring ring;
};
static void wake(struct session *s) {
    uint64_t one = 1;
    (void)write(s->event, &one, sizeof(one));
}
static void fail(struct session *s) {
    atomic_store(&s->error, 1);
    wake(s);
    p_pw_thread_loop_signal(s->loop, false);
}
static void process_audio(void *data) {
    struct session *s = data;
    struct pw_buffer *b = p_pw_stream_dequeue_buffer(s->stream);
    if (!b)
        return;
    if (b->buffer->n_datas) {
        struct spa_data *d = &b->buffer->datas[0];
        if (d->data && d->chunk && d->chunk->offset <= d->maxsize &&
            d->chunk->size <= d->maxsize - d->chunk->offset &&
            !(d->chunk->flags & SPA_CHUNK_FLAG_CORRUPTED)) {
            float *samples = SPA_PTROFF(d->data, d->chunk->offset, float);
            if (transfer(&s->ring, samples, d->chunk->size / sizeof(float), true))
                wake(s);
        }
    }
    p_pw_stream_queue_buffer(s->stream, b);
}

int mpwa_channels(const char *channel) {
    if (!strcmp(channel, "FL") || !strcmp(channel, "AUX0") || !strcmp(channel, "SL") ||
        !strcmp(channel, "RL"))
        return 1;
    if (!strcmp(channel, "FR") || !strcmp(channel, "AUX1") || !strcmp(channel, "SR") ||
        !strcmp(channel, "RR"))
        return 2;
    return (!*channel || !strcmp(channel, "MONO") || !strcmp(channel, "FC")) ? 3 : 0;
}
// Exclude streams owned by this process and its children, including helpers
// that publish under a different name. Never capture an unidentified process.
int mpwa_foreign(unsigned pid, const char *name) {
    if (!pid || !strncasecmp(name, "mumina", 6))
        return 0;
    for (unsigned i = 0; i < 32 && pid > 1; i++) {
        if (pid == (unsigned)getpid())
            return 0;
        char path[64], line[512];
        snprintf(path, sizeof path, "/proc/%u/stat", pid);
        FILE *fp = fopen(path, "r");
        if (!fp)
            break;
        char *end = fgets(line, sizeof line, fp) ? strrchr(line, ')') : NULL;
        fclose(fp);
        if (!end || sscanf(end + 1, " %*c %u", &pid) != 1)
            break;
    }
    return 1;
}

static struct pw_proxy *link_ports(struct session *s, uint32_t out, uint32_t in) {
    char src[16], dst[16];
    snprintf(src, sizeof src, "%u", out);
    snprintf(dst, sizeof dst, "%u", in);
    struct spa_dict_item props[] = {SPA_DICT_ITEM_INIT(PW_KEY_LINK_OUTPUT_PORT, src),
                                    SPA_DICT_ITEM_INIT(PW_KEY_LINK_INPUT_PORT, dst),
                                    SPA_DICT_ITEM_INIT(PW_KEY_OBJECT_LINGER, "false")};
    struct spa_dict dict = SPA_DICT_INIT_ARRAY(props);
    return pw_core_create_object(s->core, "link-factory", PW_TYPE_INTERFACE_Link, PW_VERSION_LINK, &dict, 0);
}
static void reconcile(struct session *s) {
    if (!s->stream)
        return;
    uint32_t own = p_pw_stream_get_node_id(s->stream);
    uint32_t input[2] = {PW_ID_ANY, PW_ID_ANY};
    for (struct port *p = s->ports; p; p = p->next)
        if (!p->output && p->node == own && (p->mask == 1 || p->mask == 2))
            input[p->mask - 1] = p->id;
    for (struct port *p = s->ports; p; p = p->next) {
        if (!p->output)
            continue;
        bool match = false;
        for (struct node *n = s->nodes; n; n = n->next)
            if (n->id == p->node && n->key && (!s->filter || !strcmp(n->key, s->filter))) {
                match = true;
                break;
            }
        for (int i = 0; i < 2; i++) {
            bool want = match && (p->mask & (1 << i)) && input[i] != PW_ID_ANY;
            if (p->link[i] && (!want || input[i] != p->input[i])) {
                p_pw_proxy_destroy(p->link[i]);
                p->link[i] = NULL;
            }
            if (want && !p->link[i]) {
                p->input[i] = input[i];
                p->link[i] = link_ports(s, p->id, input[i]);
                if (!p->link[i])
                    fail(s);
            }
        }
    }
}
static const char *prop(const struct spa_dict *props, const char *key) {
    const char *v = props ? spa_dict_lookup(props, key) : NULL;
    return v ? v : "";
}
// Registry globals omit the process id and binary. Bind output nodes before
// deciding whether to link them, so even the first quantum excludes Mumina.
static void node_info(void *data, const struct pw_node_info *info) {
    if (!(info->change_mask & PW_NODE_CHANGE_MASK_PROPS) || !info->props)
        return;
    struct node *n = data;
    free(n->key);
    free(n->name);
    n->key = n->name = NULL;
    const char *name = prop(info->props, PW_KEY_NODE_NAME);
    const char *app = prop(info->props, PW_KEY_APP_NAME);
    const char *binary = prop(info->props, PW_KEY_APP_PROCESS_BINARY);
    unsigned pid = strtoul(prop(info->props, PW_KEY_APP_PROCESS_ID), NULL, 10);
    if (!*binary && n->client_binary)
        binary = n->client_binary;
    if (!pid)
        pid = n->client_pid;
    const char *key = *binary ? binary : *app ? app : name;
    if (*key && strncasecmp(key, "mumina", 6) && mpwa_foreign(pid, name)) {
        n->key = strdup(key);
        n->name = strdup(*app ? app : key);
    }
    reconcile(n->s);
}
static void client_info(void *data, const struct pw_client_info *info) {
    struct node *n = data;
    if (!info->props)
        return;
    n->client_pid = strtoul(prop(info->props, PW_KEY_APP_PROCESS_ID), NULL, 10);
    const char *binary = prop(info->props, PW_KEY_APP_PROCESS_BINARY);
    free(n->client_binary);
    n->client_binary = *binary ? strdup(binary) : NULL;
}
static const struct pw_client_events client_events = {PW_VERSION_CLIENT_EVENTS, .info = client_info};
static const struct pw_node_events node_events = {PW_VERSION_NODE_EVENTS, .info = node_info};
static void global(void *data, uint32_t id, uint32_t permissions, const char *type, uint32_t version,
                   const struct spa_dict *props) {
    struct session *s = data;
    if (!strcmp(type, PW_TYPE_INTERFACE_Node) && !strcmp(prop(props, PW_KEY_NODE_NAME), "mumina-share-audio"))
        s->captures++;
    if (!strcmp(type, PW_TYPE_INTERFACE_Node) &&
        !strcmp(prop(props, PW_KEY_MEDIA_CLASS), "Stream/Output/Audio")) {
        struct node *n = calloc(1, sizeof *n);
        if (!n) {
            fail(s);
            return;
        }
        n->id = id;
        n->s = s;
        n->next = s->nodes;
        s->nodes = n;
        // Native clients often publish the PID only on the owning client.
        // Bind it first: its initial info precedes the node's on this connection.
        const char *client = prop(props, PW_KEY_CLIENT_ID);
        if (*client) {
            n->client = pw_registry_bind(s->registry, strtoul(client, NULL, 10), PW_TYPE_INTERFACE_Client,
                                         PW_VERSION_CLIENT, 0);
            if (n->client)
                pw_client_add_listener(n->client, &n->client_hook, &client_events, n);
        }
        n->proxy = pw_registry_bind(s->registry, id, type, SPA_MIN(version, PW_VERSION_NODE), 0);
        if (n->proxy)
            pw_node_add_listener(n->proxy, &n->hook, &node_events, n);
    } else if (s->stream && !strcmp(type, PW_TYPE_INTERFACE_Port)) {
        struct port *p = calloc(1, sizeof *p);
        if (!p) {
            fail(s);
            return;
        }
        p->id = id;
        p->node = strtoul(prop(props, PW_KEY_NODE_ID), NULL, 10);
        p->output = !strcmp(prop(props, PW_KEY_PORT_DIRECTION), "out");
        p->mask = mpwa_channels(prop(props, PW_KEY_AUDIO_CHANNEL));
        p->next = s->ports;
        s->ports = p;
        reconcile(s);
    }
}
static void remove_global(void *data, uint32_t id) {
    struct session *s = data;
    for (struct node **it = &s->nodes; *it; it = &(*it)->next) {
        struct node *n = *it;
        if (n->id != id)
            continue;
        *it = n->next;
        free(n->client_binary);
        if (n->client)
            p_pw_proxy_destroy((struct pw_proxy *)n->client);
        if (n->proxy)
            p_pw_proxy_destroy((struct pw_proxy *)n->proxy);
        free(n->key);
        free(n->name);
        free(n);
        break;
    }
    for (struct port **it = &s->ports; *it; it = &(*it)->next) {
        struct port *p = *it;
        if (p->id != id)
            continue;
        *it = p->next;
        for (int i = 0; i < 2; i++)
            if (p->link[i])
                p_pw_proxy_destroy(p->link[i]);
        free(p);
        break;
    }
    reconcile(s);
}
static const struct pw_registry_events registry_events = {PW_VERSION_REGISTRY_EVENTS, .global = global,
                                                          .global_remove = remove_global};
static void done(void *data, uint32_t id, int seq) {
    struct session *s = data;
    if (id == PW_ID_CORE) {
        s->done = seq;
        p_pw_thread_loop_signal(s->loop, false);
    }
}
static void error(void *data, uint32_t id, int seq, int res, const char *message) {
    if (id == PW_ID_CORE || res == -EPIPE || res == -EACCES)
        fail(data);
}
static const struct pw_core_events core_events = {PW_VERSION_CORE_EVENTS, .done = done, .error = error};
static void state_changed(void *data, enum pw_stream_state old, enum pw_stream_state state,
                          const char *message) {
    struct session *s = data;
    if (state == PW_STREAM_STATE_ERROR ||
        (state == PW_STREAM_STATE_UNCONNECTED && old >= PW_STREAM_STATE_CONNECTING))
        fail(s);
    else if (state >= PW_STREAM_STATE_PAUSED)
        reconcile(s);
}
static const struct pw_stream_events stream_events = {
    PW_VERSION_STREAM_EVENTS, .state_changed = state_changed, .process = process_audio};

void mpwa_close(struct session *s) {
    if (!s)
        return;
    if (s->started)
        p_pw_thread_loop_stop(s->loop);
    if (s->stream) {
        spa_hook_remove(&s->stream_hook);
        p_pw_stream_destroy(s->stream);
        s->stream = NULL;
    }
    while (s->nodes)
        remove_global(s, s->nodes->id);
    while (s->ports)
        remove_global(s, s->ports->id);
    if (s->registry)
        p_pw_proxy_destroy((struct pw_proxy *)s->registry);
    if (s->core)
        p_pw_core_disconnect(s->core);
    if (s->ctx)
        p_pw_context_destroy(s->ctx);
    if (s->loop)
        p_pw_thread_loop_destroy(s->loop);
    if (s->event >= 0)
        close(s->event);
    free(s->filter);
    free(s);
}
static bool make_stream(struct session *s) {
    struct pw_properties *props = p_pw_properties_new(
        PW_KEY_MEDIA_TYPE, "Audio", PW_KEY_MEDIA_CATEGORY, "Capture", PW_KEY_MEDIA_ROLE, "Screen",
        PW_KEY_NODE_NAME, "mumina-share-audio", PW_KEY_NODE_PASSIVE, "true", PW_KEY_NODE_DONT_RECONNECT,
        "true", "adapter.auto-port-config", "{ mode = dsp position = preserve }", NULL);
    s->stream = p_pw_stream_new(s->core, "Mumina share audio", props);
    if (!s->stream)
        return false;
    p_pw_stream_add_listener(s->stream, &s->stream_hook, &stream_events, s);
    uint8_t buf[1024];
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buf, sizeof buf);
    struct spa_audio_info_raw raw = {.format = SPA_AUDIO_FORMAT_F32,
                                     .rate = 48000,
                                     .channels = 2,
                                     .position = {SPA_AUDIO_CHANNEL_FL, SPA_AUDIO_CHANNEL_FR}};
    const struct spa_pod *param = spa_format_audio_raw_build(&b, SPA_PARAM_EnumFormat, &raw);
    return p_pw_stream_connect(s->stream, PW_DIRECTION_INPUT, PW_ID_ANY,
                               PW_STREAM_FLAG_MAP_BUFFERS | PW_STREAM_FLAG_RT_PROCESS |
                                   PW_STREAM_FLAG_DONT_RECONNECT,
                               &param, 1) >= 0;
}
static struct session *connect_session(const char *app, bool capture) {
    if (!mpwa_available())
        return NULL;
    struct session *s = calloc(1, sizeof *s);
    if (!s)
        return NULL;
    s->event = eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC);
    if (s->event < 0 || (app && !(s->filter = strdup(app))))
        goto bad;
    if (!(s->loop = p_pw_thread_loop_new("mumina-pw-audio", NULL)))
        goto bad;
    if (!(s->ctx = p_pw_context_new(p_pw_thread_loop_get_loop(s->loop), NULL, 0)))
        goto bad;
    if (!(s->core = p_pw_context_connect(s->ctx, NULL, 0)))
        goto bad;
    pw_core_add_listener(s->core, &s->core_hook, &core_events, s);
    if (!(s->registry = pw_core_get_registry(s->core, PW_VERSION_REGISTRY, 0)))
        goto bad;
    pw_registry_add_listener(s->registry, &s->registry_hook, &registry_events, s);
    if (capture && !make_stream(s))
        goto bad;
    if (p_pw_thread_loop_start(s->loop) < 0)
        goto bad;
    s->started = true;
    p_pw_thread_loop_lock(s->loop);
    struct timespec deadline;
    p_pw_thread_loop_get_time(s->loop, &deadline, 500000000);
    // Initial globals, then properties of nodes we bound during the first round trip.
    bool ok = true;
    for (int i = 0; i < 2 && ok; i++) {
        s->seq = pw_core_sync(s->core, PW_ID_CORE, s->seq);
        if (s->seq < 0)
            ok = false;
        while (ok && !atomic_load(&s->error) && s->done != s->seq)
            if (p_pw_thread_loop_timed_wait_full(s->loop, &deadline) < 0)
                ok = false;
    }
    p_pw_thread_loop_unlock(s->loop);
    if (ok && !atomic_load(&s->error))
        return s;
bad:
    mpwa_close(s);
    return NULL;
}
struct session *mpwa_open(const char *app) { return connect_session(app, true); }
int mpwa_list_apps(void *data, void (*add)(void *, const char *, const char *)) {
    struct session *s = connect_session(NULL, false);
    if (!s)
        return -1;
    p_pw_thread_loop_lock(s->loop);
    for (struct node *n = s->nodes; n; n = n->next) {
        if (!n->key || !n->name)
            continue;
        struct node *other = s->nodes;
        while (other != n && (!other->key || strcmp(other->key, n->key)))
            other = other->next;
        if (other == n)
            add(data, n->key, n->name);
    }
    p_pw_thread_loop_unlock(s->loop);
    mpwa_close(s);
    return 0;
}
int mpwa_read(struct session *s, float *dst, unsigned len, int timeout) {
    struct pollfd fd = {.fd = s->event, .events = POLLIN};
    if (atomic_load(&s->error))
        return -1;
    if (atomic_load(&s->ring.head) == atomic_load(&s->ring.tail)) {
        int rc = poll(&fd, 1, timeout);
        if (rc <= 0)
            return rc < 0 && errno != EINTR ? -1 : 0;
    }
    uint64_t count;
    (void)read(s->event, &count, sizeof count);
    return atomic_load(&s->error) ? -1 : (int)transfer(&s->ring, dst, len, false);
}

#include "mumina_pw_audio_tests.h"
