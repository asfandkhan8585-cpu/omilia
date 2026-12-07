import { useEffect, useRef } from "react";

const WIDTH = 64; // the control row's center slot, as the old bar meter
const HEIGHT = 24;

// Layered ribbons: [color, frequency, phase speed, amplitude share].
const RIBBONS: [string, number, number, number][] = [
  ["accent", 1.5, 0.055, 1],
  ["rgb(72 210 236)", 2.3, -0.075, 0.8],
  ["rgb(178 132 246)", 3.1, 0.095, 0.62],
];

/** Relative brightness (0..1) of a computed CSS color; 1 when unparseable. */
export function luminance(color: string): number {
  const [r, g, b] = (color.match(/[\d.]+/g) ?? []).map(Number);
  if ([r, g, b].some((v) => !Number.isFinite(v))) return 1;
  // color(srgb ...) reports 0..1 channels, rgb()/rgba() 0..255.
  const scale = color.startsWith("color(") ? 1 : 255;
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / scale;
}

interface SiriWaveProps {
  /** Latest smoothed mic levels (0..1); read every frame, never re-rendered. */
  levels: number[];
  /** Microphone delivering audio: colorful and voice-driven, else a grey idle line. */
  ready: boolean;
  /** Draw only while the overlay is shown. */
  running: boolean;
}

/** Siri-like voice animation: glowing ribbons that swell with the voice. */
export function SiriWave({ levels, ready, running }: SiriWaveProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const levelsRef = useRef(levels);
  const readyRef = useRef(ready);
  levelsRef.current = levels;
  readyRef.current = ready;

  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx || !running) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = WIDTH * dpr;
    canvas.height = HEIGHT * dpr;
    ctx.scale(dpr, dpr);
    const style = getComputedStyle(canvas);
    const accent = style.getPropertyValue("--s-accent").trim() || "#3b82f6";
    const muted = style.getPropertyValue("--s-muted").trim() || "#888";
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    // Additive glow reads on a dark card; on a light one it washes to white,
    // so light cards blend the ribbons like ink instead.
    const card = canvas.closest(".scard");
    const dark = card
      ? luminance(getComputedStyle(card).backgroundColor) < 0.5
      : true;

    let amp = 0;
    let phase = 0;
    let frame = 0;
    const mid = HEIGHT / 2;

    const draw = () => {
      const current = levelsRef.current;
      const voice =
        current.reduce((sum, v) => sum + v, 0) / Math.max(1, current.length);
      const target = readyRef.current
        ? Math.min(1, 0.08 + Math.pow(voice, 0.7) * 1.8)
        : 0;
      amp += (target - amp) * 0.16;
      if (!still) phase += 1;
      ctx.clearRect(0, 0, WIDTH, HEIGHT);

      if (!readyRef.current) {
        // Arming: a calm breathing line in the muted color.
        const breathe = still ? 0.5 : 0.5 + 0.5 * Math.sin(phase * 0.07);
        ctx.globalCompositeOperation = "source-over";
        ctx.globalAlpha = 0.3 + 0.25 * breathe;
        ctx.strokeStyle = muted;
        ctx.lineWidth = 1.5;
        ctx.lineCap = "round";
        ctx.beginPath();
        ctx.moveTo(6, mid);
        ctx.lineTo(WIDTH - 6, mid);
        ctx.stroke();
      } else {
        ctx.globalCompositeOperation = dark ? "lighter" : "multiply";
        for (const [color, freq, speed, share] of RIBBONS) {
          const height = (mid - 1.5) * amp * share;
          ctx.beginPath();
          for (let px = 0; px <= WIDTH; px += 2) {
            const x = (px / WIDTH) * 2 - 1;
            const envelope = Math.pow(1 - x * x, 2);
            const y = Math.sin(freq * Math.PI * x + phase * speed) * envelope;
            ctx.lineTo(px, mid - Math.abs(y) * height - 0.6);
          }
          for (let px = WIDTH; px >= 0; px -= 2) {
            const x = (px / WIDTH) * 2 - 1;
            const envelope = Math.pow(1 - x * x, 2);
            const y = Math.sin(freq * Math.PI * x + phase * speed) * envelope;
            ctx.lineTo(px, mid + Math.abs(y) * height + 0.6);
          }
          ctx.closePath();
          ctx.globalAlpha = dark ? 0.62 : 0.78;
          ctx.fillStyle = color === "accent" ? accent : color;
          ctx.shadowColor = ctx.fillStyle;
          ctx.shadowBlur = 6;
          ctx.fill();
        }
        // A fine bright core keeps the shape crisp at low volume.
        ctx.shadowBlur = 0;
        ctx.globalCompositeOperation = "source-over";
        ctx.globalAlpha = dark ? 0.55 : 0.35;
        ctx.strokeStyle = dark ? "rgb(255 255 255)" : accent;
        ctx.lineWidth = 0.8;
        ctx.beginPath();
        ctx.moveTo(8, mid);
        ctx.lineTo(WIDTH - 8, mid);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [running]);

  return (
    <canvas
      ref={canvasRef}
      className="siri-wave"
      style={{ width: WIDTH, height: HEIGHT }}
      aria-hidden="true"
    />
  );
}
