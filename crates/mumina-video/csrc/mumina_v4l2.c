// Keep kernel unions, ioctl encodings and architecture-specific layouts in
// linux/videodev2.h. Rust owns the fd, mappings and dequeued buffer guards.
#include <linux/videodev2.h>
#include <sys/ioctl.h>
#include <errno.h>
#include <string.h>

static int request(int fd, unsigned long cmd, void *arg) {
    int rc;
    do {
        rc = ioctl(fd, cmd, arg);
    } while (rc < 0 && errno == EINTR);
    return rc;
}
int mvc_query(int fd, char name[32]) {
    struct v4l2_capability cap = {0};
    if (request(fd, VIDIOC_QUERYCAP, &cap) < 0)
        return -1;
    unsigned flags = (cap.capabilities & V4L2_CAP_DEVICE_CAPS) ? cap.device_caps : cap.capabilities;
    memcpy(name, cap.card, 32);
    name[31] = 0;
    return (flags & V4L2_CAP_VIDEO_CAPTURE) && (flags & V4L2_CAP_STREAMING);
}
int mvc_format(int fd, unsigned idx, unsigned *code) {
    struct v4l2_fmtdesc f = {.type = V4L2_BUF_TYPE_VIDEO_CAPTURE, .index = idx};
    if (request(fd, VIDIOC_ENUM_FMT, &f) < 0)
        return -1;
    *code = f.pixelformat;
    return 0;
}
static unsigned fit(unsigned want, unsigned min, unsigned max, unsigned step) {
    if (want < min)
        return min;
    if (want > max)
        want = max;
    return step ? want - (want - min) % step : want;
}
int mvc_size(int fd, unsigned idx, unsigned code, unsigned *w, unsigned *h) {
    struct v4l2_frmsizeenum f = {.index = idx, .pixel_format = code};
    if (request(fd, VIDIOC_ENUM_FRAMESIZES, &f) < 0)
        return -1;
    if (f.type == V4L2_FRMSIZE_TYPE_DISCRETE) {
        *w = f.discrete.width;
        *h = f.discrete.height;
        return 0;
    }
    *w = fit(*w, f.stepwise.min_width, f.stepwise.max_width, f.stepwise.step_width);
    *h = fit(*h, f.stepwise.min_height, f.stepwise.max_height, f.stepwise.step_height);
    return 1;
}
struct mode {
    unsigned code, w, h, num, den, stride, full;
};
int mvc_interval(int fd, unsigned idx, struct mode *m) {
    struct v4l2_frmivalenum f = {
        .index = idx, .pixel_format = m->code, .width = m->w, .height = m->h};
    if (request(fd, VIDIOC_ENUM_FRAMEINTERVALS, &f) < 0)
        return -1;
    struct v4l2_fract t = f.type == V4L2_FRMIVAL_TYPE_DISCRETE ? f.discrete : f.stepwise.min;
    m->num = t.numerator;
    m->den = t.denominator;
    return f.type != V4L2_FRMIVAL_TYPE_DISCRETE;
}
int mvc_set(int fd, struct mode *m) {
    struct v4l2_format f = {.type = V4L2_BUF_TYPE_VIDEO_CAPTURE};
    f.fmt.pix.width = m->w;
    f.fmt.pix.height = m->h;
    f.fmt.pix.pixelformat = m->code;
    f.fmt.pix.field = V4L2_FIELD_ANY;
    if (request(fd, VIDIOC_S_FMT, &f) < 0)
        return -1;
    m->code = f.fmt.pix.pixelformat;
    m->w = f.fmt.pix.width;
    m->h = f.fmt.pix.height;
    m->stride = f.fmt.pix.bytesperline;
    m->full = f.fmt.pix.quantization == V4L2_QUANTIZATION_FULL_RANGE ||
              (f.fmt.pix.quantization == V4L2_QUANTIZATION_DEFAULT &&
               f.fmt.pix.colorspace == V4L2_COLORSPACE_JPEG);
    struct v4l2_streamparm p = {.type = f.type};
    p.parm.capture.timeperframe = (struct v4l2_fract){m->num, m->den};
    if (request(fd, VIDIOC_S_PARM, &p) < 0 && request(fd, VIDIOC_G_PARM, &p) < 0) {
        m->num = m->den = 0;
    } else {
        m->num = p.parm.capture.timeperframe.numerator;
        m->den = p.parm.capture.timeperframe.denominator;
    }
    return 0;
}
int mvc_buffers(int fd) {
    struct v4l2_requestbuffers r = {
        .count = 4, .type = V4L2_BUF_TYPE_VIDEO_CAPTURE, .memory = V4L2_MEMORY_MMAP};
    return request(fd, VIDIOC_REQBUFS, &r) < 0 ? -1 : (int)r.count;
}
static struct v4l2_buffer buffer(unsigned index) {
    return (struct v4l2_buffer){
        .index = index, .type = V4L2_BUF_TYPE_VIDEO_CAPTURE, .memory = V4L2_MEMORY_MMAP};
}
int mvc_query_buf(int fd, unsigned idx, unsigned *offset, unsigned *len) {
    struct v4l2_buffer b = buffer(idx);
    if (request(fd, VIDIOC_QUERYBUF, &b) < 0)
        return -1;
    *offset = b.m.offset;
    *len = b.length;
    return 0;
}
int mvc_queue(int fd, unsigned idx) {
    struct v4l2_buffer b = buffer(idx);
    return request(fd, VIDIOC_QBUF, &b);
}
int mvc_dequeue(int fd, unsigned *idx, unsigned *used) {
    struct v4l2_buffer b = buffer(0);
    if (request(fd, VIDIOC_DQBUF, &b) < 0)
        return -1;
    *idx = b.index;
    *used = b.bytesused;
    return !!(b.flags & V4L2_BUF_FLAG_ERROR);
}
int mvc_stream(int fd, int start) {
    enum v4l2_buf_type type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
    return request(fd, start ? VIDIOC_STREAMON : VIDIOC_STREAMOFF, &type);
}
