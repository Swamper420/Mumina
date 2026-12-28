// Real-time AudioWorkletProcessor: captures 960-sample (20 ms @ 48 kHz) mono frames and plays
// back mixed PCM frames via a pre-allocated ring buffer.

class MuminaAudioProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.capBuf = new Float32Array(960);
    this.capPos = 0;
    // 100 ms playback ring buffer @ 48 kHz.
    this.playRing = new Float32Array(4800);
    this.playRead = 0;
    this.playWrite = 0;

    this.port.onmessage = (ev) => {
      const pcm = ev.data;
      if (!(pcm instanceof Float32Array)) return;
      for (let i = 0; i < pcm.length; i++) {
        const next = (this.playWrite + 1) % this.playRing.length;
        if (next === this.playRead) {
          this.playRead = (this.playRead + 1) % this.playRing.length;
        }
        this.playRing[this.playWrite] = pcm[i];
        this.playWrite = next;
      }
    };
  }

  process(inputs, outputs) {
    const input = inputs[0]?.[0];
    if (input) {
      for (let i = 0; i < input.length; i++) {
        this.capBuf[this.capPos++] = input[i];
        if (this.capPos === 960) {
          this.port.postMessage(this.capBuf.slice());
          this.capPos = 0;
        }
      }
    }

    const outL = outputs[0]?.[0];
    const outR = outputs[0]?.[1];
    if (outL) {
      for (let i = 0; i < outL.length; i++) {
        let s = 0;
        if (this.playRead !== this.playWrite) {
          s = this.playRing[this.playRead];
          this.playRead = (this.playRead + 1) % this.playRing.length;
        }
        outL[i] = s;
        if (outR) outR[i] = s;
      }
    }
    return true;
  }
}

registerProcessor('mumina-audio-processor', MuminaAudioProcessor);
