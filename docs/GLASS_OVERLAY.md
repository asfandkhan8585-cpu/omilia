# Translucent transcription overlay

User request, 2026-11-16: a clean, robust translucent transcription UI inspired
by Cluely, Apple's liquid glass and Siri.

The native window was already transparent. Its 98% opaque card fill is replaced
with a 78% theme tint, fine reflected highlights and a restrained cyan/blue/violet
rim. The same material serves compact recording, live text, loading, finalizing
and notices. Reflections follow the theme so dark text/surfaces remain legible
over opposite backgrounds. Live text is upright and long tokens wrap.

Implementation is limited to `src/overlay/RecordingOverlay.css` and two activity
attributes in `RecordingOverlay.tsx`. Native sizes, anchoring, focus, actual
recording readiness, capture, recognition and user settings are unchanged.
Decorative layers ignore pointer input. Inset highlights stay within the native
window bounds. There is no new timer, rendering loop, canvas, shader or animated
blur. Existing waveform/spinner behavior remains.

Accessibility and fallbacks:

- Reduced motion disables overlay CSS animation and transitions.
- Reduced transparency uses a solid themed surface and disables backdrop blur.
- Forced colors remove reflections/rim and use system surface/border colors.
- Unsupported mask composition hides the decorative rim; unsupported backdrop
  filtering uses a stronger surface tint.
- Keyboard focus has a visible cancel-button outline.

CSS backdrop filtering is progressive enhancement. It cannot be assumed to blur
the desktop outside a native WebView. The translucent layered material works
without that blur; no native compositor effect was added or promised.

Verified in this session:

- Actual React component rendered with the official Tauri IPC/event mocks in
  installed Edge. 21 visual/layout cases passed: light/dark/opposite/pure white
  and black backgrounds; arming/compact/live/working/processing/loading/notice;
  long tokens; top/bottom; 150% and 200% zoom; RTL; reduced motion/transparency;
  forced colors; transparent root. No browser errors or measured row/text/window
  overflow. Cancel calls the backend command; hide removes the card.
- Screenshots inspected: light/dark live, opposite background, compact and
  transcribing. Evidence previews: `evidence/glass-overlay-light.png` and
  `evidence/glass-overlay-dark.png`. These use dummy preview text, not user audio.
- Full offline gate passed 449 Rust tests, 17 Node evaluator tests, 3 fixture
  integrity checks, fmt, Clippy with warnings denied, lint and TypeScript.
- Independent read-only source reviewer: No remaining findings after correcting
  the initial fixed-white reflection's dark-on-white contrast risk.
- Frontend and native executable builds passed (18.32s / 2m18s). Installed primary
  hash starts28a88abf; prior648aceb6 build has a verified backup. Launcher and CLI
  help passed, settings remained identical, and no app/model process remains.

Raw local logs: glass-overlay-visual.txt, glass-overlay-suite.txt and build logs
under docs/evidence/. Detailed browser case measurements:
`evidence/glass-overlay-visual.json`. QA harness is ignored under .tools/tmp/;
it uses simulated events and never opens the microphone.

Installation hashes/status: `evidence/glass-overlay-installation.json` and the
current PROGRESS checkpoint. Real microphone/native desktop appearance and
compositor/CPU performance remain unverified. The prior session could not expose
a usable native main window through desktop automation; browser screenshots are
not substituted for that hardware/runtime check.
