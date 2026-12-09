/** Highest local playback volume for one peer's voice (`MAX_PEER_VOLUME_PCT` in client-core). */
export const MAX_PEER_VOLUME_PCT = 1000;

/** Slider positions: 0–100 map 1:1 to 0–100 %, 100–200 spread 100 % up to the maximum. */
export const PEER_VOLUME_SLIDER_MAX = 200;

const BOOST_PCT_PER_STEP = (MAX_PEER_VOLUME_PCT - 100) / (PEER_VOLUME_SLIDER_MAX - 100);

export function clampPeerVolumePct(pct: number): number {
  return Math.max(0, Math.min(MAX_PEER_VOLUME_PCT, Math.round(pct)));
}

export function peerVolumeToSlider(pct: number): number {
  const clamped = clampPeerVolumePct(pct);
  return clamped <= 100 ? clamped : 100 + (clamped - 100) / BOOST_PCT_PER_STEP;
}

export function sliderToPeerVolume(position: number): number {
  return position <= 100
    ? clampPeerVolumePct(position)
    : clampPeerVolumePct(100 + (position - 100) * BOOST_PCT_PER_STEP);
}
