package org.mumina.app;

import android.media.MediaCodecInfo;
import android.media.MediaCodecInfo.CodecCapabilities;
import android.media.MediaCodecInfo.CodecProfileLevel;
import android.media.MediaCodecInfo.EncoderCapabilities;
import android.media.MediaCodecInfo.VideoCapabilities;
import android.media.MediaCodecList;
import android.os.Build;

/**
 * Lists the phone's H.264 codecs for Rust, which picks one. The NDK can only do that from API 36
 * on. The format of the lines is described at {@code catalog::parse} in {@code mumina-video}.
 */
final class AvcCodecs {
    private static final String MIME = "video/avc";

    private AvcCodecs() {}

    static String list(boolean encoders, int width, int height) {
        StringBuilder text = new StringBuilder();
        for (MediaCodecInfo info : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) {
            if (info.isEncoder() != encoders) continue;
            if (Build.VERSION.SDK_INT >= 29 && info.isAlias()) continue;
            try {
                describe(text, info, info.getCapabilitiesForType(MIME), width, height);
            } catch (IllegalArgumentException ignored) {
                // Not an H.264 codec.
            }
        }
        return text.toString();
    }

    private static void describe(StringBuilder text, MediaCodecInfo info, CodecCapabilities caps,
                                 int width, int height) {
        VideoCapabilities video = caps.getVideoCapabilities();
        boolean fits = video.isSizeSupported(width, height);
        double fps = fits ? video.getSupportedFrameRatesFor(width, height).getUpper() : 0;
        int acceleration = Build.VERSION.SDK_INT < 29 ? -1 : info.isHardwareAccelerated() ? 1 : 0;
        boolean lowLatency = Build.VERSION.SDK_INT >= 30 && !info.isEncoder()
                && caps.isFeatureSupported(CodecCapabilities.FEATURE_LowLatency);
        boolean cbr = info.isEncoder() && caps.getEncoderCapabilities()
                .isBitrateModeSupported(EncoderCapabilities.BITRATE_MODE_CBR);
        text.append(info.getName()).append('\t').append(acceleration)
                .append('\t').append(caps.getMaxSupportedInstances())
                .append('\t').append(lowLatency ? 1 : 0)
                .append('\t').append(cbr ? 1 : 0)
                .append('\t').append(fits ? 1 : 0)
                .append('\t').append(fps)
                .append('\t');
        String separator = "";
        for (int format : caps.colorFormats) {
            text.append(separator).append(format);
            separator = ",";
        }
        text.append('\t');
        separator = "";
        for (CodecProfileLevel level : caps.profileLevels) {
            text.append(separator).append(level.profile).append(':').append(level.level);
            separator = ",";
        }
        text.append('\n');
    }
}
