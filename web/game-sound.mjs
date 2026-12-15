// The simulation produces 48 kHz stereo PCM, eight fixed ticks at most.
// Schedule short blocks only while the owner is active. A stall or device
// suspension must not accumulate a backlog to replay on the next focus.
export function gameSound(create = () => new AudioContext()) {
  let context, cursor = 0, enabled = false;
  const active = new Set();
  function clear() {
    for (const source of active) {
      source.onended = null;
      source.stop();
      source.disconnect();
    }
    active.clear();
    cursor = 0;
  }
  async function enable(on) {
    if (on) {
      context ??= create();
      await context.resume();
      enabled = context.state === "running";
    } else {
      enabled = false;
      clear();
      if (context?.state === "running") await context.suspend();
    }
    return enabled;
  }
  function submit(pcm) {
    if (!enabled || !pcm?.length || context.state !== "running") return;
    if (pcm.length % 2 || pcm.length > 2 * 8 * 800) throw Error("Invalid stereo block");
    const buffer = context.createBuffer(2, pcm.length / 2, 48000);
    for (let channel = 0; channel < 2; ++channel) {
      const out = buffer.getChannelData(channel);
      for (let i = 0; i < out.length; ++i) out[i] = pcm[2 * i + channel];
    }
    const source = context.createBufferSource();
    source.buffer = buffer;
    const now = context.currentTime;
    if (active.size >= 12 || cursor + buffer.duration > now + .18) clear();
    if (cursor < now || !cursor) cursor = now + .015;
    source.connect(context.destination);
    source.onended = () => {
      active.delete(source);
      source.disconnect();
    };
    source.start(cursor);
    active.add(source);
    cursor += buffer.duration;
  }
  return {enable, clear, submit};
}
