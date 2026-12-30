// Cuts and re-encodes a video file into an MP4, one packet at a time.
//
// Demux -> decode (GPU if possible) -> scale, turn upright -> encode -> MP4. With an empty
// encoder name the video is copied: then the cut starts at the keyframe before the start, and
// nothing before that keyframe is in the file. No metadata is copied in either case.
#include "mumina_convert_internal.h"
#include <utility>

#ifndef MFM_AVAILABLE
extern "C" void *mfc_open(void *in, int64_t, MfmReadFn, MfmSeekFn, MfmCloseFn close, const MfcOutput *out,
                          const MfcConfig *, char *err, int errlen) {
    close(in);
    out->close(out->out);
    out->close(out->reread);
    copy_err(err, errlen, "video conversion not compiled in");
    return nullptr;
}
extern "C" int mfc_step(void *, int64_t *, char *, int) { return -1; }
extern "C" void mfc_close(void *) {}
extern "C" int mfc_try(const char *, int, int, int, int, char *, int) { return -1; }
#else

static const int IO_LEN = 256 * 1024;
static const int64_t NONE = INT64_MIN;

struct Job {
    // Input.
    void *in = nullptr;
    int64_t in_size = 0;
    MfmReadFn in_read = nullptr;
    MfmSeekFn in_seek = nullptr;
    MfmCloseFn in_close = nullptr;
    AVIOContext *in_io = nullptr;
    AVFormatContext *src = nullptr;
    int vidx = -1;
    int aidx = -1;
    AVPacket *pkt = nullptr;
    // Output.
    MfcOutput file = {};
    AVIOContext *out_io = nullptr;
    AVFormatContext *dst = nullptr;
    AVStream *vout = nullptr;
    AVStream *aout = nullptr;
    AVPacket *enc_pkt = nullptr;
    bool header = false;
    std::vector<AVPacket *> early; // finished before the header could be written
    // The cut, in MFC_TB from the start of the source.
    int64_t start = 0;
    int64_t end = INT64_MAX;
    int64_t done = 0;
    bool video_done = true;
    bool audio_done = true;
    // Video.
    MfcConfig cfg = {};
    MffDecoder dec;
    AVFrame *frame = nullptr;
    AVFrame *before = nullptr; // the last picture before the cut, still on screen at its start
    AVFrame *scaled = nullptr;
    AVFrame *upright = nullptr;
    MfcEncoder enc;
    MfmTurn turn;
    SwsContext *tone = nullptr;
    AVFrame *hdr_small = nullptr;
    int64_t next_due = NONE;
    int64_t last_pts = NONE;
    int64_t copy_base = NONE;
    // Audio.
    AVCodecContext *adec = nullptr;
    AVCodecContext *aenc = nullptr;
    SwrContext *swr = nullptr;
    int swr_key[3] = {0, 0, 0};
    std::vector<float> pcm[2];
    AVFrame *aframe = nullptr;
    int64_t samples = 0; // taken from the source since the cut
    int64_t apts = 0;    // sent to the encoder
};

static int job_read(void *opaque, uint8_t *buf, int len) {
    Job *j = static_cast<Job *>(opaque);
    const int n = j->in_read(j->in, buf, len);
    return n > 0 ? n : n == 0 ? AVERROR_EOF : AVERROR(EIO);
}
static int seek_origin(int whence) { return whence == SEEK_SET ? 0 : whence == SEEK_CUR ? 1 : 2; }
static int64_t job_seek(void *opaque, int64_t offset, int whence) {
    Job *j = static_cast<Job *>(opaque);
    if (whence & AVSEEK_SIZE) {
        return j->in_size;
    }
    const int64_t at = j->in_seek(j->in, offset, seek_origin(whence & ~AVSEEK_FORCE));
    return at < 0 ? AVERROR(EINVAL) : at;
}
static int out_write(void *opaque, const uint8_t *buf, int len) {
    Job *j = static_cast<Job *>(opaque);
    return j->file.write(j->file.out, buf, len) == len ? len : AVERROR(ENOSPC);
}
static int64_t out_seek(void *opaque, int64_t offset, int whence) {
    Job *j = static_cast<Job *>(opaque);
    if (whence & AVSEEK_SIZE) {
        return AVERROR(ENOSYS);
    }
    const int64_t at = j->file.seek(j->file.out, offset, seek_origin(whence & ~AVSEEK_FORCE));
    return at < 0 ? AVERROR(EINVAL) : at;
}
static int again_read(void *opaque, uint8_t *buf, int len) {
    Job *j = static_cast<Job *>(opaque);
    const int n = j->file.read(j->file.reread, buf, len);
    return n > 0 ? n : n == 0 ? AVERROR_EOF : AVERROR(EIO);
}
static int64_t again_seek(void *opaque, int64_t offset, int whence) {
    Job *j = static_cast<Job *>(opaque);
    if (whence & AVSEEK_SIZE) {
        return AVERROR(ENOSYS);
    }
    const int64_t at = j->file.seek(j->file.reread, offset, seek_origin(whence & ~AVSEEK_FORCE));
    return at < 0 ? AVERROR(EINVAL) : at;
}

static void free_io(AVIOContext **io) {
    if (*io) {
        p_av_free((*io)->buffer);
        (*io)->buffer = nullptr;
        m_avio_context_free(io);
    }
}

// The MP4 writer opens its own file a second time to move the index to the front, so that a
// video starts playing before all of it has arrived.
static int open_again(AVFormatContext *s, AVIOContext **pb, const char *, int flags, AVDictionary **) {
    if (flags & AVIO_FLAG_WRITE) {
        return AVERROR(EPERM);
    }
    uint8_t *buf = static_cast<uint8_t *>(p_av_malloc(IO_LEN));
    *pb = buf ? m_avio_alloc_context(buf, IO_LEN, 0, s->opaque, again_read, nullptr, again_seek) : nullptr;
    return *pb ? 0 : AVERROR(ENOMEM);
}
static int close_again(AVFormatContext *, AVIOContext *pb) {
    free_io(&pb);
    return 0;
}

static void job_free(Job *j) {
    for (AVPacket *&p : j->early) {
        p_av_packet_free(&p);
    }
    p_av_frame_free(&j->frame);
    p_av_frame_free(&j->before);
    p_av_frame_free(&j->scaled);
    p_av_frame_free(&j->upright);
    p_av_frame_free(&j->hdr_small);
    p_av_frame_free(&j->aframe);
    p_av_frame_free(&j->dec.sw_frame);
    p_av_packet_free(&j->pkt);
    p_av_packet_free(&j->enc_pkt);
    p_avcodec_free_context(&j->dec.ctx);
    p_av_buffer_unref(&j->dec.hw_device);
    scaler_free(&j->dec.scaler);
    if (j->tone) {
        p_sws_freeContext(j->tone);
    }
    convert_encoder_free(&j->enc);
    p_avcodec_free_context(&j->adec);
    p_avcodec_free_context(&j->aenc);
    if (j->swr) {
        m_swr_free(&j->swr);
    }
    if (j->src) {
        m_avformat_close_input(&j->src);
    }
    if (j->dst) {
        m_avformat_free_context(j->dst);
    }
    free_io(&j->in_io);
    free_io(&j->out_io);
    j->in_close(j->in);
    j->file.close(j->file.out);
    j->file.close(j->file.reread);
    delete j;
}

static int64_t to_cut(const Job *j, int64_t ts, int stream) {
    const AVStream *st = j->src->streams[stream];
    const int64_t origin = j->src->start_time != AV_NOPTS_VALUE ? j->src->start_time : 0;
    return p_av_rescale_q(ts, st->time_base, MFC_TB) - p_av_rescale_q(origin, AVRational{1, AV_TIME_BASE}, MFC_TB);
}

static bool open_source(Job *j, char *err, int errlen) {
    uint8_t *buf = static_cast<uint8_t *>(p_av_malloc(IO_LEN));
    j->in_io = buf ? m_avio_alloc_context(buf, IO_LEN, 0, j, job_read, nullptr, job_seek) : nullptr;
    j->src = m_avformat_alloc_context();
    if (!j->in_io || !j->src) {
        copy_err(err, errlen, "out of memory");
        return false;
    }
    j->src->pb = j->in_io;
    j->src->flags |= AVFMT_FLAG_CUSTOM_IO;
    AVDictionary *opts = nullptr;
    p_av_dict_set(&opts, "format_whitelist", MFM_FORMAT_WHITELIST, 0);
    int ret = m_avformat_open_input(&j->src, nullptr, nullptr, &opts);
    p_av_dict_free(&opts);
    if (ret < 0) {
        j->src = nullptr;
    } else {
        ret = m_avformat_find_stream_info(j->src, nullptr);
    }
    if (ret < 0) {
        av_err(err, errlen, "the video could not be read", ret);
        return false;
    }
    j->vidx = m_av_find_best_stream(j->src, AVMEDIA_TYPE_VIDEO, -1, -1, nullptr, 0);
    if (j->vidx < 0 || (j->src->streams[j->vidx]->disposition & AV_DISPOSITION_ATTACHED_PIC)) {
        copy_err(err, errlen, "there is no video in this file");
        return false;
    }
    if (j->cfg.audio_kbps >= 0) {
        j->aidx = m_av_find_best_stream(j->src, AVMEDIA_TYPE_AUDIO, -1, j->vidx, nullptr, 0);
    }
    for (unsigned i = 0; i < j->src->nb_streams; ++i) {
        if (static_cast<int>(i) != j->vidx && static_cast<int>(i) != j->aidx) {
            j->src->streams[i]->discard = AVDISCARD_ALL;
        }
    }
    return true;
}

static bool copy_track(Job *j, int from, AVStream *to, char *err, int errlen) {
    const AVStream *st = j->src->streams[from];
    if (p_avcodec_parameters_copy(to->codecpar, st->codecpar) < 0) {
        copy_err(err, errlen, "out of memory");
        return false;
    }
    // MP4 names some codecs in more than one way; the name says where their setup is.
    const uint32_t tag = st->codecpar->codec_tag;
    const bool keep = tag == MKTAG('h', 'e', 'v', '1') || tag == MKTAG('h', 'v', 'c', '1') ||
                      tag == MKTAG('a', 'v', 'c', '1') || tag == MKTAG('a', 'v', 'c', '3');
    to->codecpar->codec_tag = keep ? tag : 0;
    to->time_base = st->time_base;
    to->avg_frame_rate = st->avg_frame_rate;
    return true;
}

static bool open_video(Job *j, char *err, int errlen) {
    AVStream *st = j->src->streams[j->vidx];
    j->dec.ctx = open_stream_decoder(st, j->cfg.hardware ? &j->dec : nullptr, err, errlen);
    if (!j->dec.ctx) {
        return false;
    }
    j->turn = stream_turn(st);
    const AVCodecParameters *par = st->codecpar;
    const int matrix = is_hdr(par->color_trc) ? AVCOL_SPC_BT709 : par->color_space;
    AVRational fps = st->avg_frame_rate.num > 0 ? st->avg_frame_rate : st->r_frame_rate;
    int fps_milli = fps.num > 0 && fps.den > 0
                        ? static_cast<int>(static_cast<int64_t>(fps.num) * 1000 / fps.den)
                        : 0;
    if (j->cfg.max_fps_milli > 0 && fps_milli > j->cfg.max_fps_milli) {
        fps_milli = j->cfg.max_fps_milli;
    }
    if (!convert_encoder_open(&j->enc, j->cfg.encoder, j->cfg.plain != 0, j->cfg.width, j->cfg.height,
                              fps_milli, j->cfg.video_kbps, matrix, err, errlen)) {
        return false;
    }
    const bool swap = j->turn.swap;
    for (AVFrame *f : {j->scaled, j->upright}) {
        const bool stored = f == j->scaled;
        f->format = j->enc.sw_fmt;
        f->width = stored && swap ? j->cfg.height : j->cfg.width;
        f->height = stored && swap ? j->cfg.width : j->cfg.height;
        if (p_av_frame_get_buffer(f, 0) < 0) {
            copy_err(err, errlen, "out of memory");
            return false;
        }
    }
    j->dec.scaler.fine = true;
    if (p_avcodec_parameters_from_context(j->vout->codecpar, j->enc.ctx) < 0) {
        copy_err(err, errlen, "out of memory");
        return false;
    }
    j->vout->time_base = MFC_TB;
    j->vout->avg_frame_rate = j->enc.ctx->framerate;
    return true;
}

static bool open_audio(Job *j, char *err, int errlen) {
    AVStream *st = j->src->streams[j->aidx];
    j->adec = open_stream_decoder(st, nullptr, err, errlen);
    const AVCodec *codec = j->adec ? p_avcodec_find_encoder_by_name("aac") : nullptr;
    j->aenc = codec ? p_avcodec_alloc_context3(codec) : nullptr;
    if (!j->aenc) {
        if (j->adec) {
            copy_err(err, errlen, "this FFmpeg cannot write AAC sound");
        }
        return false;
    }
    const int rate = st->codecpar->sample_rate;
    const int channels = st->codecpar->ch_layout.nb_channels == 1 ? 1 : 2;
    j->aenc->sample_fmt = AV_SAMPLE_FMT_FLTP;
    j->aenc->sample_rate = rate == 44100 || rate == 32000 ? rate : 48000;
    p_av_channel_layout_default(&j->aenc->ch_layout, channels);
    j->aenc->bit_rate = static_cast<int64_t>(j->cfg.audio_kbps) * (channels == 1 ? 600 : 1000);
    j->aenc->time_base = AVRational{1, j->aenc->sample_rate};
    j->aenc->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    int ret = p_avcodec_open2(j->aenc, codec, nullptr);
    if (ret >= 0) {
        ret = p_avcodec_parameters_from_context(j->aout->codecpar, j->aenc);
    }
    if (ret < 0) {
        av_err(err, errlen, "the sound encoder did not start", ret);
        return false;
    }
    j->aout->time_base = j->aenc->time_base;
    j->aframe->format = AV_SAMPLE_FMT_FLTP;
    j->aframe->nb_samples = j->aenc->frame_size;
    j->aframe->sample_rate = j->aenc->sample_rate;
    p_av_channel_layout_copy(&j->aframe->ch_layout, &j->aenc->ch_layout);
    if (p_av_frame_get_buffer(j->aframe, 0) < 0) {
        copy_err(err, errlen, "out of memory");
        return false;
    }
    return true;
}

static int write_header(Job *j, char *err, int errlen) {
    AVDictionary *opts = nullptr;
    p_av_dict_set(&opts, "movflags", "+faststart", 0);
    const int ret = m_avformat_write_header(j->dst, &opts);
    p_av_dict_free(&opts);
    if (ret < 0) {
        av_err(err, errlen, "this video does not fit into an MP4 file", ret);
        return ret;
    }
    j->header = true;
    return 0;
}

// The MP4 index holds the stream's setup (its parameter sets), and players use that instead of
// the copy in the stream. FFmpeg writes it before the driver has made anything, and drivers do
// not always follow it: AMD's HEVC would come out as noise. So take what the first picture has.
static bool adopt_setup(Job *j, const AVPacket *first) {
    AVCodecParameters *par = j->vout->codecpar;
    const bool hevc = par->codec_id == AV_CODEC_ID_HEVC;
    const uint8_t *d = first->data;
    const int size = first->size;
    std::vector<uint8_t> setup;
    int sets = 0;
    auto start_code = [d, size](int from) {
        for (int i = from; i + 3 < size; ++i) {
            if (d[i] == 0 && d[i + 1] == 0 && d[i + 2] == 1) {
                return i;
            }
        }
        return size;
    };
    for (int at = start_code(0); at < size;) {
        const int nal = at + 3;
        const int next = start_code(nal);
        const int type = hevc ? (d[nal] >> 1) & 0x3f : d[nal] & 0x1f;
        if (hevc ? type >= 32 && type <= 34 : type == 7 || type == 8) {
            int end = next;
            while (end > nal && d[end - 1] == 0) {
                --end; // the zeros belong to the next start code
            }
            const uint8_t code[4] = {0, 0, 0, 1};
            setup.insert(setup.end(), code, code + 4);
            setup.insert(setup.end(), d + nal, d + end);
            ++sets;
        }
        at = next;
    }
    if (sets < (hevc ? 3 : 2)) {
        return par->extradata_size > 0; // nothing in the stream that could disagree
    }
    uint8_t *copy = static_cast<uint8_t *>(p_av_malloc(setup.size() + AV_INPUT_BUFFER_PADDING_SIZE));
    if (!copy) {
        return false;
    }
    std::memcpy(copy, setup.data(), setup.size());
    std::memset(copy + setup.size(), 0, AV_INPUT_BUFFER_PADDING_SIZE);
    p_av_free(par->extradata);
    par->extradata = copy;
    par->extradata_size = static_cast<int>(setup.size());
    return true;
}

static bool open_job(Job *j, char *err, int errlen) {
    j->pkt = p_av_packet_alloc();
    j->enc_pkt = p_av_packet_alloc();
    j->frame = p_av_frame_alloc();
    j->before = p_av_frame_alloc();
    j->scaled = p_av_frame_alloc();
    j->upright = p_av_frame_alloc();
    j->aframe = p_av_frame_alloc();
    j->dec.sw_frame = p_av_frame_alloc();
    if (!j->pkt || !j->enc_pkt || !j->frame || !j->before || !j->scaled || !j->upright || !j->aframe ||
        !j->dec.sw_frame) {
        copy_err(err, errlen, "out of memory");
        return false;
    }
    if (!open_source(j, err, errlen)) {
        return false;
    }
    if (m_avformat_alloc_output_context2(&j->dst, nullptr, "mp4", nullptr) < 0 || !j->dst) {
        copy_err(err, errlen, "this FFmpeg cannot write MP4 files");
        return false;
    }
    uint8_t *buf = static_cast<uint8_t *>(p_av_malloc(IO_LEN));
    j->out_io = buf ? m_avio_alloc_context(buf, IO_LEN, 1, j, nullptr, out_write, out_seek) : nullptr;
    j->vout = m_avformat_new_stream(j->dst, nullptr);
    j->aout = j->aidx >= 0 ? m_avformat_new_stream(j->dst, nullptr) : nullptr;
    if (!j->out_io || !j->vout || (j->aidx >= 0 && !j->aout)) {
        copy_err(err, errlen, "out of memory");
        return false;
    }
    j->dst->pb = j->out_io;
    j->dst->flags |= AVFMT_FLAG_CUSTOM_IO | AVFMT_FLAG_BITEXACT;
    j->dst->opaque = j;
    j->dst->io_open = open_again;
    j->dst->io_close2 = close_again;
    const bool copy_video = !j->cfg.encoder || !j->cfg.encoder[0];
    if (!(copy_video ? copy_track(j, j->vidx, j->vout, err, errlen) : open_video(j, err, errlen))) {
        return false;
    }
    if (j->aidx >= 0 && !(j->cfg.audio_kbps == 0 ? copy_track(j, j->aidx, j->aout, err, errlen)
                                                 : open_audio(j, err, errlen))) {
        return false;
    }
    // An encoder has to say first what its stream looks like (see `adopt_setup`).
    if (copy_video && write_header(j, err, errlen) < 0) {
        return false;
    }
    j->video_done = false;
    j->audio_done = j->aidx < 0;
    if (j->cfg.start_ms > 0) {
        const int64_t origin = j->src->start_time != AV_NOPTS_VALUE ? j->src->start_time : 0;
        // On the video track, so that it lands on one of its keyframes.
        const AVStream *st = j->src->streams[j->vidx];
        const int64_t at = p_av_rescale_q(origin + j->cfg.start_ms * 1000, AVRational{1, AV_TIME_BASE},
                                          st->time_base);
        if (m_av_seek_frame(j->src, j->vidx, at, AVSEEK_FLAG_BACKWARD) < 0) {
            copy_err(err, errlen, "this video cannot be cut at the start");
            return false;
        }
    }
    return true;
}

extern "C" Job *mfc_open(void *in, int64_t in_size, MfmReadFn in_read, MfmSeekFn in_seek, MfmCloseFn in_close,
                         const MfcOutput *out, const MfcConfig *cfg, char *err, int errlen) {
    Job *j = new Job();
    j->in = in;
    j->in_size = in_size;
    j->in_read = in_read;
    j->in_seek = in_seek;
    j->in_close = in_close;
    j->file = *out;
    j->cfg = *cfg;
    j->start = cfg->start_ms * 90;
    j->end = cfg->end_ms >= 0 ? cfg->end_ms * 90 : INT64_MAX;
    if (!media_loaded()) {
        copy_err(err, errlen, "FFmpeg not loaded");
        in_close(in);
        out->close(out->out);
        out->close(out->reread);
        delete j;
        return nullptr;
    }
    if (!open_job(j, err, errlen)) {
        job_free(j);
        return nullptr;
    }
    return j;
}

// `p->time_base` says what its times are counted in.
static int write_packet(Job *j, AVPacket *p, char *err, int errlen) {
    if (!j->header) {
        AVPacket *kept = p_av_packet_alloc();
        if (!kept) {
            copy_err(err, errlen, "out of memory");
            return AVERROR(ENOMEM);
        }
        std::swap(*kept, *p);
        j->early.push_back(kept);
        return 0;
    }
    const AVRational to = (p->stream_index == j->vout->index ? j->vout : j->aout)->time_base;
    p_av_packet_rescale_ts(p, p->time_base, to);
    const int ret = m_av_interleaved_write_frame(j->dst, p);
    if (ret < 0) {
        av_err(err, errlen, "the video could not be saved", ret);
    }
    return ret;
}

// Everything `ctx` has finished goes into the file.
static int write_packets(Job *j, AVCodecContext *ctx, AVStream *to, char *err, int errlen) {
    for (;;) {
        int ret = p_avcodec_receive_packet(ctx, j->enc_pkt);
        if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) {
            return 0;
        }
        if (ret < 0) {
            av_err(err, errlen, "encoding failed", ret);
            return ret;
        }
        if (j->enc_pkt->duration <= 0 && ctx == j->enc.ctx) {
            j->enc_pkt->duration = static_cast<int64_t>(90000) * ctx->framerate.den / ctx->framerate.num;
        }
        j->enc_pkt->stream_index = to->index;
        j->enc_pkt->time_base = ctx->time_base;
        if (!j->header && ctx == j->enc.ctx) {
            if (!adopt_setup(j, j->enc_pkt)) {
                copy_err(err, errlen, "the encoder did not say how to play its video");
                return AVERROR_INVALIDDATA;
            }
            ret = write_header(j, err, errlen);
            for (AVPacket *&p : j->early) {
                if (ret >= 0) {
                    ret = write_packet(j, p, err, errlen);
                }
                p_av_packet_free(&p);
            }
            j->early.clear();
            if (ret < 0) {
                return ret;
            }
        }
        ret = write_packet(j, j->enc_pkt, err, errlen);
        p_av_packet_unref(j->enc_pkt);
        if (ret < 0) {
            return ret;
        }
    }
}

// HDR pictures look grey and dull on a normal screen unless their brightness is remapped.
static int map_tones(Job *j, AVFrame *dst, const AVFrame *src, char *err, int errlen) {
    if (!j->tone) {
        j->tone = p_sws_alloc_context();
        if (!j->tone) {
            copy_err(err, errlen, "out of memory");
            return AVERROR(ENOMEM);
        }
        j->tone->flags = SWS_BICUBIC;
        j->tone->threads = 0;
    }
    if (src->width > dst->width) {
        // Remapping is the slow part, so do it for fewer pixels.
        AVFrame *small = j->hdr_small;
        if (!small) {
            small = j->hdr_small = p_av_frame_alloc();
            if (small) {
                small->format = src->format;
                small->width = dst->width;
                small->height = dst->height;
            }
            if (!small || p_av_frame_get_buffer(small, 0) < 0) {
                copy_err(err, errlen, "out of memory");
                return AVERROR(ENOMEM);
            }
        }
        small->colorspace = src->colorspace;
        small->color_primaries = src->color_primaries;
        small->color_trc = src->color_trc;
        small->color_range = src->color_range;
        const int ret = scaler_run(&j->dec.scaler, small, src, err, errlen);
        if (ret < 0) {
            return ret;
        }
        src = small;
    }
    dst->colorspace = AVCOL_SPC_BT709;
    dst->color_primaries = AVCOL_PRI_BT709;
    dst->color_trc = AVCOL_TRC_BT709;
    dst->color_range = AVCOL_RANGE_MPEG;
    const int ret = p_sws_scale_frame(j->tone, dst, src);
    if (ret < 0) {
        av_err(err, errlen, "converting HDR colours failed", ret);
    }
    return ret;
}

static int encode_picture(Job *j, AVFrame *f, int64_t pts, char *err, int errlen) {
    if (j->last_pts != NONE && pts <= j->last_pts) {
        return 0; // encoders want time to move on
    }
    const AVFrame *src = f;
    int ret = 0;
    if (f->hw_frames_ctx) {
        AVFrame *sw = j->dec.sw_frame;
        p_av_frame_unref(sw);
        ret = p_av_hwframe_transfer_data(sw, f, 0);
        if (ret < 0) {
            av_err(err, errlen, "GPU frame download failed", ret);
            return ret;
        }
        sw->color_range = f->color_range;
        sw->colorspace = f->colorspace;
        sw->color_trc = f->color_trc;
        sw->color_primaries = f->color_primaries;
        // Surfaces are padded; the picture is not.
        sw->width = f->width;
        sw->height = f->height;
        src = sw;
    }
    if (p_av_frame_make_writable(j->scaled) < 0) {
        copy_err(err, errlen, "out of memory");
        return AVERROR(ENOMEM);
    }
    ret = is_hdr(src->color_trc) ? map_tones(j, j->scaled, src, err, errlen)
                                 : scaler_run(&j->dec.scaler, j->scaled, src, err, errlen);
    if (ret < 0) {
        return ret;
    }
    AVFrame *out = j->scaled;
    if (j->turn.any()) {
        AVFrame *up = j->upright;
        if (p_av_frame_make_writable(up) < 0) {
            copy_err(err, errlen, "out of memory");
            return AVERROR(ENOMEM);
        }
        const int w = out->width, h = out->height;
        turn_plane(j->turn, up->data[0], up->linesize[0], out->data[0], out->linesize[0], w, h, 1);
        const bool nv12 = out->format == AV_PIX_FMT_NV12;
        for (int i = 1; i < (nv12 ? 2 : 3); ++i) {
            turn_plane(j->turn, up->data[i], up->linesize[i], out->data[i], out->linesize[i], w / 2, h / 2,
                       nv12 ? 2 : 1);
        }
        out = up;
    }
    out->pts = pts;
    out->duration = 0;
    out->colorspace = j->enc.ctx->colorspace;
    out->color_range = AVCOL_RANGE_MPEG;
    j->last_pts = pts;
    ret = convert_encoder_send(&j->enc, out, err, errlen);
    if (ret == AVERROR(EAGAIN)) {
        // Full: empty it and hand the picture over again.
        ret = write_packets(j, j->enc.ctx, j->vout, err, errlen);
        if (ret >= 0) {
            ret = convert_encoder_send(&j->enc, out, err, errlen);
        }
    }
    return ret < 0 ? ret : write_packets(j, j->enc.ctx, j->vout, err, errlen);
}

// Leaves out pictures above the wanted rate, evenly.
static bool due(Job *j, int64_t pts) {
    if (j->cfg.max_fps_milli <= 0) {
        return true;
    }
    const int64_t gap = static_cast<int64_t>(90000) * 1000 / j->cfg.max_fps_milli;
    if (j->next_due != NONE && pts + gap / 8 < j->next_due) {
        return false;
    }
    j->next_due = j->next_due == NONE || pts > j->next_due + gap ? pts + gap : j->next_due + gap;
    return true;
}

static int take_picture(Job *j, char *err, int errlen) {
    AVFrame *f = j->frame;
    const int64_t ts = f->best_effort_timestamp;
    const int64_t at = ts == AV_NOPTS_VALUE ? (j->last_pts == NONE ? 0 : j->last_pts + j->start + 3000)
                                            : to_cut(j, ts, j->vidx);
    if (at < j->start) {
        p_av_frame_unref(j->before);
        p_av_frame_move_ref(j->before, f);
        return 0;
    }
    int64_t pts = at - j->start;
    if (j->last_pts == NONE && pts > 0 && j->before->buf[0]) {
        const int ret = encode_picture(j, j->before, 0, err, errlen);
        if (ret < 0) {
            return ret;
        }
        due(j, 0);
    }
    p_av_frame_unref(j->before);
    if (at >= j->end) {
        j->video_done = true;
        return 0;
    }
    j->done = pts;
    return due(j, pts) ? encode_picture(j, f, pts, err, errlen) : 0;
}

static int receive_pictures(Job *j, char *err, int errlen) {
    while (!j->video_done) {
        p_av_frame_unref(j->frame);
        int ret = p_avcodec_receive_frame(j->dec.ctx, j->frame);
        if (ret == AVERROR(EAGAIN)) {
            return 0;
        }
        if (ret == AVERROR_EOF) {
            j->video_done = true;
            return 0;
        }
        if (ret < 0) {
            av_err(err, errlen, "the video is damaged", ret);
            return ret;
        }
        ret = take_picture(j, err, errlen);
        if (ret < 0) {
            return ret;
        }
    }
    return 0;
}

// Whole AAC frames out of `pcm`; at the end the rest, filled up with silence.
static int encode_sound(Job *j, bool all, char *err, int errlen) {
    const int channels = j->aenc->ch_layout.nb_channels;
    const size_t want = static_cast<size_t>(j->aenc->frame_size);
    size_t used = 0;
    int ret = 0;
    while (ret >= 0 && (j->pcm[0].size() - used >= want || (all && j->pcm[0].size() > used))) {
        const size_t left = j->pcm[0].size() - used;
        const size_t n = left < want ? left : want;
        if (p_av_frame_make_writable(j->aframe) < 0) {
            copy_err(err, errlen, "out of memory");
            return AVERROR(ENOMEM);
        }
        for (int c = 0; c < channels; ++c) {
            float *to = reinterpret_cast<float *>(j->aframe->data[c]);
            std::memcpy(to, j->pcm[c].data() + used, n * sizeof(float));
            std::memset(to + n, 0, (want - n) * sizeof(float));
        }
        used += n;
        j->aframe->pts = j->apts;
        j->apts += static_cast<int64_t>(want);
        ret = p_avcodec_send_frame(j->aenc, j->aframe);
        if (ret < 0) {
            av_err(err, errlen, "encoding the sound failed", ret);
        } else {
            ret = write_packets(j, j->aenc, j->aout, err, errlen);
        }
    }
    for (int c = 0; c < channels; ++c) {
        j->pcm[c].erase(j->pcm[c].begin(), j->pcm[c].begin() + static_cast<ptrdiff_t>(used));
    }
    return ret;
}

static int take_sound(Job *j, char *err, int errlen) {
    AVFrame *f = j->frame;
    const int rate = j->aenc->sample_rate;
    const int channels = j->aenc->ch_layout.nb_channels;
    int key[3] = {f->sample_rate, f->format, f->ch_layout.nb_channels};
    if (!j->swr || std::memcmp(key, j->swr_key, sizeof(key)) != 0) {
        if (j->swr) {
            m_swr_free(&j->swr);
        }
        int ret = m_swr_alloc_set_opts2(&j->swr, &j->aenc->ch_layout, AV_SAMPLE_FMT_FLTP, rate, &f->ch_layout,
                                        static_cast<AVSampleFormat>(f->format), f->sample_rate, 0, nullptr);
        if (ret >= 0) {
            ret = m_swr_init(j->swr);
        }
        if (ret < 0) {
            av_err(err, errlen, "converting the sound failed", ret);
            return ret;
        }
        std::memcpy(j->swr_key, key, sizeof(key));
    }
    const int cap = static_cast<int>(static_cast<int64_t>(f->nb_samples) * rate / f->sample_rate) + 256;
    std::vector<float> fresh[2];
    uint8_t *out[2] = {nullptr, nullptr};
    for (int c = 0; c < channels; ++c) {
        fresh[c].resize(static_cast<size_t>(cap));
        out[c] = reinterpret_cast<uint8_t *>(fresh[c].data());
    }
    int got = m_swr_convert(j->swr, out, cap, const_cast<const uint8_t **>(f->extended_data), f->nb_samples);
    if (got < 0) {
        av_err(err, errlen, "converting the sound failed", got);
        return got;
    }
    int64_t at = j->samples; // where these samples belong, counted from the cut
    if (f->best_effort_timestamp != AV_NOPTS_VALUE) {
        const int64_t t = to_cut(j, f->best_effort_timestamp, j->aidx) - j->start;
        at = p_av_rescale_q(t, MFC_TB, AVRational{1, rate});
        // Rounding and resampling shift it a little all the time.
        if (j->samples > 0 && std::llabs(at - j->samples) < rate / 20) {
            at = j->samples;
        }
    }
    const int64_t end = j->end == INT64_MAX ? INT64_MAX
                                            : p_av_rescale_q(j->end - j->start, MFC_TB, AVRational{1, rate});
    int64_t skip = at < j->samples ? j->samples - at : 0;
    // Nobody needs hours of silence because of one broken timestamp.
    const int64_t gap = at > j->samples ? at - j->samples : 0;
    if (gap > static_cast<int64_t>(rate) * 600) {
        return 0;
    }
    if (skip > got) {
        skip = got;
    }
    int64_t take = got - skip;
    if (j->samples + gap + take >= end) {
        take = end - j->samples - gap;
        j->audio_done = true;
    }
    if (take <= 0) {
        return 0;
    }
    for (int c = 0; c < channels; ++c) {
        j->pcm[c].insert(j->pcm[c].end(), static_cast<size_t>(gap), 0.0f);
        j->pcm[c].insert(j->pcm[c].end(), fresh[c].begin() + skip, fresh[c].begin() + skip + take);
    }
    j->samples += gap + take;
    return encode_sound(j, false, err, errlen);
}

static int receive_sound(Job *j, char *err, int errlen) {
    while (!j->audio_done) {
        p_av_frame_unref(j->frame);
        int ret = p_avcodec_receive_frame(j->adec, j->frame);
        if (ret == AVERROR(EAGAIN)) {
            return 0;
        }
        if (ret == AVERROR_EOF) {
            j->audio_done = true;
            return 0;
        }
        if (ret < 0) {
            av_err(err, errlen, "the sound is damaged", ret);
            return ret;
        }
        ret = take_sound(j, err, errlen);
        if (ret < 0) {
            return ret;
        }
    }
    return 0;
}

static int copy_packet(Job *j, char *err, int errlen) {
    const bool video = j->pkt->stream_index == j->vidx;
    AVPacket *p = j->pkt;
    const int64_t ts = p->dts != AV_NOPTS_VALUE ? p->dts : p->pts;
    const int64_t shown = p->pts != AV_NOPTS_VALUE ? p->pts : ts;
    if (ts == AV_NOPTS_VALUE) {
        return 0;
    }
    const int stream = p->stream_index;
    if (to_cut(j, ts, stream) >= j->end) {
        (video ? j->video_done : j->audio_done) = true;
        return 0;
    }
    if (j->dec.ctx) {
        j->copy_base = j->start; // the picture is cut exactly
    } else if (video && j->copy_base == NONE) {
        if (!(p->flags & AV_PKT_FLAG_KEY)) {
            return 0;
        }
        j->copy_base = to_cut(j, shown, stream);
        j->start = j->copy_base; // the sound starts with the picture
    }
    if (j->copy_base == NONE || to_cut(j, shown, stream) < j->copy_base) {
        return 0; // sound before the first picture, or pictures that need one before the cut
    }
    AVStream *from = j->src->streams[stream];
    AVStream *to = video ? j->vout : j->aout;
    const int64_t origin = j->src->start_time != AV_NOPTS_VALUE ? j->src->start_time : 0;
    const int64_t base = p_av_rescale_q(j->copy_base, MFC_TB, from->time_base) +
                         p_av_rescale_q(origin, AVRational{1, AV_TIME_BASE}, from->time_base);
    if (p->pts != AV_NOPTS_VALUE) {
        p->pts -= base;
    }
    if (p->dts != AV_NOPTS_VALUE) {
        p->dts -= base;
    }
    p->pos = -1;
    p->stream_index = to->index;
    p->time_base = from->time_base;
    if (video) {
        j->done = to_cut(j, ts, stream) - j->copy_base;
    }
    return write_packet(j, p, err, errlen);
}

static int finish(Job *j, char *err, int errlen) {
    int ret = 0;
    if (j->enc.ctx) {
        if (j->last_pts == NONE && j->before->buf[0]) {
            // Only one picture, and it began before the cut.
            ret = encode_picture(j, j->before, 0, err, errlen);
        }
        if (ret >= 0 && j->last_pts == NONE) {
            copy_err(err, errlen, "there is no picture in this part of the video");
            return -1;
        }
        if (ret >= 0) {
            ret = convert_encoder_send(&j->enc, nullptr, err, errlen);
        }
        if (ret >= 0) {
            ret = write_packets(j, j->enc.ctx, j->vout, err, errlen);
        }
    } else if (j->copy_base == NONE) {
        copy_err(err, errlen, "there is no picture in this part of the video");
        return -1;
    }
    if (ret >= 0 && j->aenc) {
        ret = encode_sound(j, true, err, errlen);
        if (ret >= 0) {
            ret = p_avcodec_send_frame(j->aenc, nullptr);
        }
        if (ret >= 0) {
            ret = write_packets(j, j->aenc, j->aout, err, errlen);
        }
    }
    if (ret >= 0 && !j->header) {
        copy_err(err, errlen, "the encoder returned nothing");
        return -1;
    }
    if (ret >= 0) {
        ret = m_av_write_trailer(j->dst);
        if (ret < 0) {
            av_err(err, errlen, "the video could not be saved", ret);
        }
    }
    return ret < 0 ? ret : 0;
}

// Works on the next packet of the source. Returns 1 while there is more to do, 0 when the file is
// complete, negative on error. `done_ms` is how much of the result there is.
extern "C" int mfc_step(Job *j, int64_t *done_ms, char *err, int errlen) {
    int ret = 0;
    if (!j->video_done || !j->audio_done) {
        ret = m_av_read_frame(j->src, j->pkt);
        const bool over = ret < 0;
        if (over) {
            ret = 0;
            // Out of data: what the decoders still hold comes out now.
            if (j->dec.ctx && !j->video_done) {
                p_avcodec_send_packet(j->dec.ctx, nullptr);
                ret = receive_pictures(j, err, errlen);
            }
            if (ret >= 0 && j->adec && !j->audio_done) {
                p_avcodec_send_packet(j->adec, nullptr);
                ret = receive_sound(j, err, errlen);
            }
            j->video_done = j->audio_done = true;
        } else if (j->pkt->stream_index == j->vidx && !j->video_done) {
            if (!j->dec.ctx) {
                ret = copy_packet(j, err, errlen);
            } else {
                // Damaged packets are left out, like in the player.
                (void)p_avcodec_send_packet(j->dec.ctx, j->pkt);
                ret = receive_pictures(j, err, errlen);
            }
        } else if (j->pkt->stream_index == j->aidx && !j->audio_done) {
            if (!j->adec) {
                ret = copy_packet(j, err, errlen);
            } else {
                (void)p_avcodec_send_packet(j->adec, j->pkt);
                ret = receive_sound(j, err, errlen);
            }
        }
        p_av_packet_unref(j->pkt);
        *done_ms = j->done / 90;
        if (ret < 0) {
            return ret;
        }
        if (!j->video_done || !j->audio_done) {
            return 1;
        }
    }
    return finish(j, err, errlen);
}

extern "C" void mfc_close(Job *j) {
    if (j) {
        job_free(j);
    }
}

// Whether an encoder really works here: a few moving pictures have to come out compressed.
extern "C" int mfc_try(const char *name, int plain, int w, int h, int kbps, char *err, int errlen) {
    if (!media_loaded()) {
        copy_err(err, errlen, "FFmpeg not loaded");
        return -1;
    }
    MfcEncoder e;
    AVFrame *f = p_av_frame_alloc();
    AVPacket *pkt = p_av_packet_alloc();
    int packets = -1;
    if (f && pkt &&
        convert_encoder_open(&e, name, plain != 0, w, h, 30000, kbps, AVCOL_SPC_BT709, err, errlen)) {
        f->format = e.sw_fmt;
        f->width = w;
        f->height = h;
        packets = p_av_frame_get_buffer(f, 0) < 0 ? -1 : 0;
        for (int i = 0; packets >= 0 && i <= 12; ++i) {
            if (i < 12) {
                if (p_av_frame_make_writable(f) < 0) {
                    packets = -1;
                    break;
                }
                for (int y = 0; y < h; ++y) {
                    std::memset(f->data[0] + y * f->linesize[0], 40 + (y + i * 8) % 160, static_cast<size_t>(w));
                }
                const bool nv12 = f->format == AV_PIX_FMT_NV12;
                for (int c = 1; c < (nv12 ? 2 : 3); ++c) {
                    for (int y = 0; y < h / 2; ++y) {
                        std::memset(f->data[c] + y * f->linesize[c], 128, static_cast<size_t>(nv12 ? w : w / 2));
                    }
                }
                f->pts = static_cast<int64_t>(i) * 3000;
            }
            const int ret = convert_encoder_send(&e, i < 12 ? f : nullptr, err, errlen);
            if (ret < 0 && ret != AVERROR(EAGAIN)) {
                packets = -1;
                break;
            }
            while (p_avcodec_receive_packet(e.ctx, pkt) == 0) {
                ++packets;
                p_av_packet_unref(pkt);
            }
        }
        if (packets == 0) {
            copy_err(err, errlen, "the encoder returned nothing");
        }
    }
    convert_encoder_free(&e);
    p_av_frame_free(&f);
    p_av_packet_free(&pkt);
    return packets > 0 ? 0 : -1;
}
#endif
