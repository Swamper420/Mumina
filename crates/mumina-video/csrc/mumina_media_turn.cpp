// Upright pictures, and what a file says about its tracks.
#include "mumina_media_internal.h"

#ifdef MFM_AVAILABLE
#include <cstdlib>
extern "C" {
#include <libavutil/display.h>
}

// Quarter turns and mirrors only; anything between is shown as it is stored.
static MfmTurn read_matrix(const int32_t *m) {
    MfmTurn t;
    const int64_t a = m[0], b = m[1], c = m[3], d = m[4];
    if (std::llabs(a) + std::llabs(d) >= std::llabs(b) + std::llabs(c)) {
        t.flip_x = a < 0;
        t.flip_y = d < 0;
    } else {
        t.swap = true;
        t.flip_x = c < 0;
        t.flip_y = b < 0;
    }
    return t;
}

MfmTurn stream_turn(const AVStream *st) {
    const AVCodecParameters *par = st->codecpar;
    const AVPacketSideData *sd = p_av_packet_side_data_get(par->coded_side_data, par->nb_coded_side_data,
                                                           AV_PKT_DATA_DISPLAYMATRIX);
    if (!sd || sd->size < 9 * sizeof(int32_t)) {
        return MfmTurn();
    }
    return read_matrix(reinterpret_cast<const int32_t *>(sd->data));
}

bool frame_turn(const AVFrame *f, MfmTurn *turn) {
    const AVFrameSideData *sd = p_av_frame_get_side_data(f, AV_FRAME_DATA_DISPLAYMATRIX);
    if (!sd || sd->size < 9 * sizeof(int32_t)) {
        return false;
    }
    *turn = read_matrix(reinterpret_cast<const int32_t *>(sd->data));
    return true;
}

template <int N>
static void turn_cells(const MfmTurn &t, uint8_t *dst, int dst_stride, const uint8_t *src, int src_stride,
                       int src_w, int src_h) {
    const int out_w = t.swap ? src_h : src_w;
    const int out_h = t.swap ? src_w : src_h;
    // Small squares: a whole column would push everything else out of the CPU's cache.
    const int block = 32;
    for (int by = 0; by < out_h; by += block) {
        const int y_end = by + block < out_h ? by + block : out_h;
        for (int bx = 0; bx < out_w; bx += block) {
            const int x_end = bx + block < out_w ? bx + block : out_w;
            for (int y = by; y < y_end; ++y) {
                uint8_t *to = dst + static_cast<ptrdiff_t>(y) * dst_stride + bx * N;
                const int v = t.flip_y ? out_h - 1 - y : y;
                for (int x = bx; x < x_end; ++x, to += N) {
                    const int u = t.flip_x ? out_w - 1 - x : x;
                    const int sx = t.swap ? v : u;
                    const int sy = t.swap ? u : v;
                    std::memcpy(to, src + static_cast<ptrdiff_t>(sy) * src_stride + sx * N, N);
                }
            }
        }
    }
}

void turn_plane(const MfmTurn &turn, uint8_t *dst, int dst_stride, const uint8_t *src, int src_stride,
                int src_w, int src_h, int size) {
    switch (size) {
    case 1:
        turn_cells<1>(turn, dst, dst_stride, src, src_stride, src_w, src_h);
        break;
    case 2:
        turn_cells<2>(turn, dst, dst_stride, src, src_stride, src_w, src_h);
        break;
    default:
        turn_cells<4>(turn, dst, dst_stride, src, src_stride, src_w, src_h);
        break;
    }
}

bool is_hdr(int transfer) { return transfer == AVCOL_TRC_SMPTE2084 || transfer == AVCOL_TRC_ARIB_STD_B67; }

void describe_tracks(MfmPlayer *p, MfmInfo *info) {
    int64_t audio = 0;
    if (p->aidx >= 0) {
        audio = p->fmt->streams[p->aidx]->codecpar->bit_rate;
        info->audio_kbps = static_cast<int32_t>(audio / 1000);
    }
    if (p->vidx < 0) {
        return;
    }
    const AVStream *st = p->fmt->streams[p->vidx];
    AVRational fps = st->avg_frame_rate.num > 0 ? st->avg_frame_rate : st->r_frame_rate;
    if (fps.num > 0 && fps.den > 0) {
        info->fps_milli = static_cast<int32_t>(static_cast<int64_t>(fps.num) * 1000 / fps.den);
    }
    // Matroska only knows the rate of the whole file.
    int64_t video = st->codecpar->bit_rate;
    if (video <= 0 && p->fmt->bit_rate > audio) {
        video = p->fmt->bit_rate - audio;
    }
    info->video_kbps = static_cast<int32_t>(video / 1000);
    info->hdr = is_hdr(st->codecpar->color_trc);
}
#endif
