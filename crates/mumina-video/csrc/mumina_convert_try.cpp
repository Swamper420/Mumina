// Whether a video encoder really works on this device: it compresses a few test pictures, and
// they have to look the same afterwards.
#include "mumina_convert_internal.h"

#ifndef MFM_AVAILABLE
extern "C" int mfc_try(const char *, int, int, int, int, char *, int) { return -1; }
#else

static const int PICTURES = 12;

// Y, U and V of the four quarters. Neighbours differ in all of them, so rows that begin in the
// wrong place and mixed up planes show.
static const uint8_t QUARTERS[4][3] = {{60, 90, 180}, {170, 170, 90}, {190, 80, 110}, {80, 160, 170}};

static void paint(AVFrame *f, int step) {
    const int w = f->width, h = f->height;
    const bool nv12 = f->format == AV_PIX_FMT_NV12;
    for (int y = 0; y < h; ++y) {
        uint8_t *row = f->data[0] + static_cast<ptrdiff_t>(y) * f->linesize[0];
        const int below = y < h / 2 ? 0 : 2;
        std::memset(row, QUARTERS[below][0], static_cast<size_t>(w / 2));
        std::memset(row + w / 2, QUARTERS[below + 1][0], static_cast<size_t>(w - w / 2));
        // Something that moves, outside of what `same` looks at.
        if (y >= h / 2 - h / 16 && y < h / 2 + h / 16) {
            const int bar = w / 16 + 1;
            std::memset(row + (w - bar) * step / PICTURES, 235, static_cast<size_t>(bar));
        }
    }
    for (int y = 0; y < h / 2; ++y) {
        for (int x = 0; x < w / 2; ++x) {
            const uint8_t *want = QUARTERS[(y < h / 4 ? 0 : 2) + (x < w / 4 ? 0 : 1)];
            for (int c = 1; c < 3; ++c) {
                uint8_t *plane = nv12 ? f->data[1] + c - 1 : f->data[c];
                const int stride = nv12 ? f->linesize[1] : f->linesize[c];
                plane[static_cast<ptrdiff_t>(y) * stride + x * (nv12 ? 2 : 1)] = want[c];
            }
        }
    }
}

// Compares the middle of every quarter, sample by sample: an average could hide a shifted row.
static bool same(const AVFrame *f, int w, int h) {
    if (f->width != w || f->height != h) {
        return false;
    }
    if (f->format != AV_PIX_FMT_YUV420P && f->format != AV_PIX_FMT_YUVJ420P) {
        return true; // no 8-bit picture to compare
    }
    for (int plane = 0; plane < 3; ++plane) {
        const int pw = plane ? w / 2 : w, ph = plane ? h / 2 : h;
        for (int q = 0; q < 4; ++q) {
            const int left = q % 2 * pw / 2 + pw / 8, top = q / 2 * ph / 2 + ph / 8;
            int64_t off = 0, seen = 0;
            for (int y = top; y < top + ph / 4; ++y) {
                const uint8_t *row = f->data[plane] + static_cast<ptrdiff_t>(y) * f->linesize[plane];
                for (int x = left; x < left + pw / 4; ++x, ++seen) {
                    off += std::abs(row[x] - QUARTERS[q][plane]);
                }
            }
            if (off > seen * 16) {
                return false;
            }
        }
    }
    return true;
}

// Reads the test pictures back on the processor, whose decoder can be trusted.
struct Reader {
    AVCodecContext *ctx = nullptr;
    AVFrame *frame = nullptr;
    int pictures = 0;
    bool good = true;

    // Without a decoder in this FFmpeg there is nothing to compare, and `ctx` stays null.
    bool open(const AVCodecContext *enc) {
        const AVCodec *codec = p_avcodec_find_decoder(enc->codec_id);
        if (!codec) {
            return true;
        }
        ctx = p_avcodec_alloc_context3(codec);
        frame = p_av_frame_alloc();
        if (!ctx || !frame) {
            return false;
        }
        if (enc->extradata_size > 0) {
            const size_t size = static_cast<size_t>(enc->extradata_size);
            ctx->extradata = static_cast<uint8_t *>(p_av_malloc(size + AV_INPUT_BUFFER_PADDING_SIZE));
            if (!ctx->extradata) {
                return false;
            }
            std::memcpy(ctx->extradata, enc->extradata, size);
            std::memset(ctx->extradata + size, 0, AV_INPUT_BUFFER_PADDING_SIZE);
            ctx->extradata_size = enc->extradata_size;
        }
        return p_avcodec_open2(ctx, codec, nullptr) >= 0;
    }
    // `pkt` is null at the end.
    void read(const AVPacket *pkt, int w, int h) {
        if (!ctx) {
            return;
        }
        good = p_avcodec_send_packet(ctx, pkt) >= 0 && good;
        while (p_avcodec_receive_frame(ctx, frame) == 0) {
            ++pictures;
            good = same(frame, w, h) && good;
            p_av_frame_unref(frame);
        }
    }
    void close() {
        p_av_frame_free(&frame);
        p_avcodec_free_context(&ctx);
    }
};

static bool try_pictures(MfcEncoder *e, Reader *reader, AVFrame *f, AVPacket *pkt, char *err, int errlen) {
    f->format = e->sw_fmt;
    f->width = e->ctx->width;
    f->height = e->ctx->height;
    if (!reader->open(e->ctx) || p_av_frame_get_buffer(f, 0) < 0) {
        copy_err(err, errlen, "the test pictures could not be prepared");
        return false;
    }
    int packets = 0;
    for (int i = 0; i <= PICTURES; ++i) {
        if (i < PICTURES) {
            if (p_av_frame_make_writable(f) < 0) {
                copy_err(err, errlen, "out of memory");
                return false;
            }
            paint(f, i);
            f->pts = static_cast<int64_t>(i) * 3000;
        }
        const int ret = convert_encoder_send(e, i < PICTURES ? f : nullptr, err, errlen);
        if (ret < 0 && ret != AVERROR(EAGAIN)) {
            return false;
        }
        while (p_avcodec_receive_packet(e->ctx, pkt) == 0) {
            ++packets;
            reader->read(pkt, f->width, f->height);
            p_av_packet_unref(pkt);
        }
    }
    if (packets == 0) {
        copy_err(err, errlen, "the encoder returned nothing");
        return false;
    }
    reader->read(nullptr, f->width, f->height);
    if (reader->ctx && (!reader->good || reader->pictures == 0)) {
        copy_err(err, errlen, "the encoder garbles its pictures");
        return false;
    }
    return true;
}

extern "C" int mfc_try(const char *name, int plain, int w, int h, int kbps, char *err, int errlen) {
    if (!media_loaded()) {
        copy_err(err, errlen, "FFmpeg not loaded");
        return -1;
    }
    MfcEncoder e;
    Reader reader;
    AVFrame *f = p_av_frame_alloc();
    AVPacket *pkt = p_av_packet_alloc();
    const bool works =
        f && pkt &&
        convert_encoder_open(&e, name, plain != 0, w, h, 30000, kbps, AVCOL_SPC_BT709, err, errlen) &&
        try_pictures(&e, &reader, f, pkt, err, errlen);
    reader.close();
    convert_encoder_free(&e);
    p_av_frame_free(&f);
    p_av_packet_free(&pkt);
    return works ? 0 : -1;
}
#endif
