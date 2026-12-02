import { useEffect, useRef, useState } from "react";
import {
  AnimatePresence,
  motion,
  useScroll,
  useTransform,
} from "framer-motion";
import { asset } from "../lib/asset";

type TabId = "media" | "shelf" | "ask" | "hud";

const TRACKS = [
  {
    title: "Midnight City (Sample)",
    artist: "M83 · SMTC Preview",
    duration: "04:03",
    lyrics: [
      "Waiting in a car, waiting for a ride in the dark",
      "The night city grows, look and see her eyes, they glow",
      "Waiting in a car, waiting for a ride in the dark",
    ],
  },
  {
    title: "Resonance (Sample)",
    artist: "HOME · SMTC Preview",
    duration: "03:32",
    lyrics: [
      "Instrumental synthwave · SMTC metadata active",
      "Scroll on the pill to adjust system volume",
      "Middle-click the pill to toggle Play / Pause",
    ],
  },
];

const SAMPLE_FILES = [
  "screenshot_1042.png",
  "release-notes.md",
  "budget-q4.csv",
];

function evaluateAsk(raw: string): string {
  const q = raw.trim();
  if (!q) return "Enter an expression or command first.";
  const lower = q.toLowerCase();

  if (lower === "/uuid") {
    return typeof crypto !== "undefined" && crypto.randomUUID
      ? crypto.randomUUID()
      : "550e8400-e29b-41d4-a716-446655440000";
  }
  if (lower.startsWith("/pass")) {
    const n = Math.min(64, Math.max(8, parseInt(q.slice(5).trim(), 10) || 16));
    const chars =
      "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*";
    let out = "";
    for (let i = 0; i < n; i++) {
      out += chars[Math.floor(Math.random() * chars.length)];
    }
    return out;
  }
  if (lower === "/help") {
    return "Try: 15% off 240, 38 c to f, /uuid, /pass 16, or 12 * (4 + 5)";
  }

  const pctOff = lower.match(/^(\d+(?:\.\d+)?)\s*%\s*off\s*(\d+(?:\.\d+)?)$/);
  if (pctOff) {
    const p = parseFloat(pctOff[1]);
    const v = parseFloat(pctOff[2]);
    return String(Number((v * (1 - p / 100)).toFixed(4)));
  }

  const pctOf = lower.match(/^(\d+(?:\.\d+)?)\s*%\s*of\s*(\d+(?:\.\d+)?)$/);
  if (pctOf) {
    const p = parseFloat(pctOf[1]);
    const v = parseFloat(pctOf[2]);
    return String(Number(((v * p) / 100).toFixed(4)));
  }

  const temp = lower.match(/^(-?\d+(?:\.\d+)?)\s*([cfk])\s+to\s+([cfk])$/);
  if (temp) {
    const val = parseFloat(temp[1]);
    const from = temp[2];
    const to = temp[3];
    const c =
      from === "c" ? val : from === "f" ? (val - 32) * (5 / 9) : val - 273.15;
    const res =
      to === "c" ? c : to === "f" ? c * (9 / 5) + 32 : c + 273.15;
    return `${Number(res.toFixed(2))} ${to.toUpperCase()}`;
  }

  if (/^[0-9+\-*/().\s]+$/.test(q)) {
    try {
      const val = Function(`"use strict"; return (${q});`)();
      if (typeof val === "number" && Number.isFinite(val)) {
        return String(Number(val.toFixed(6)));
      }
    } catch (_) {}
  }

  return "Unrecognized input. Try: 15% off 240, 38 c to f, or /uuid.";
}

const TABS: { id: TabId; label: string }[] = [
  { id: "media", label: "Media" },
  { id: "shelf", label: "Shelf" },
  { id: "ask", label: "Ask" },
  { id: "hud", label: "HUD" },
];

export function LivingNotchStage() {
  const stageRef = useRef<HTMLDivElement>(null);
  const { scrollYProgress } = useScroll({
    target: stageRef,
    offset: ["start end", "center center"],
  });
  const rotateX = useTransform(scrollYProgress, [0, 1], [6, 0]);
  const scale = useTransform(scrollYProgress, [0, 1], [0.97, 1]);

  const [expanded, setExpanded] = useState(true);
  const [activeTab, setActiveTab] = useState<TabId>("media");
  const [trackIdx, setTrackIdx] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [seekPct, setSeekPct] = useState(28);
  const [shelfItems, setShelfItems] = useState<string[]>([]);
  const [askInput, setAskInput] = useState("");
  const [askOutput, setAskOutput] = useState(
    "Enter an expression or click an example above."
  );
  const [micMuted, setMicMuted] = useState(false);
  const [awake, setAwake] = useState(false);
  const [dnd, setDnd] = useState(false);
  const [volume, setVolume] = useState(65);
  const [hudToast, setHudToast] = useState<string | null>(null);

  useEffect(() => {
    if (!playing) return;
    const id = setInterval(() => {
      setSeekPct((prev) => (prev + 2) % 101);
    }, 1000);
    return () => clearInterval(id);
  }, [playing]);

  useEffect(() => {
    if (!hudToast) return;
    const id = setTimeout(() => setHudToast(null), 2200);
    return () => clearTimeout(id);
  }, [hudToast]);

  const track = TRACKS[trackIdx];
  const sec = Math.round((seekPct / 100) * 240);
  const mm = String(Math.floor(sec / 60)).padStart(2, "0");
  const ss = String(sec % 60).padStart(2, "0");
  const lyricIdx = Math.min(
    track.lyrics.length - 1,
    Math.floor((seekPct / 100) * track.lyrics.length)
  );

  let pillDotClass = "state-idle";
  let pillText = "Notchi · Idle";
  if (micMuted) {
    pillDotClass = "state-warn";
    pillText = `Mic Muted · Vol ${volume}%`;
  } else if (playing) {
    pillDotClass = "state-active";
    pillText = `Playing · ${track.title}`;
  } else if (dnd) {
    pillDotClass = "state-warn";
    pillText = "Do Not Disturb";
  } else if (awake) {
    pillDotClass = "state-active";
    pillText = "Keep Awake · On";
  }

  function handleTabKeyDown(e: React.KeyboardEvent, idx: number) {
    let nextIdx: number | null = null;
    if (e.key === "ArrowRight") nextIdx = (idx + 1) % TABS.length;
    else if (e.key === "ArrowLeft")
      nextIdx = (idx - 1 + TABS.length) % TABS.length;
    else if (e.key === "Home") nextIdx = 0;
    else if (e.key === "End") nextIdx = TABS.length - 1;
    if (nextIdx !== null) {
      e.preventDefault();
      const nextTab = TABS[nextIdx];
      setActiveTab(nextTab.id);
      document.getElementById(`tab-${nextTab.id}`)?.focus();
    }
  }

  return (
    <div ref={stageRef} className="stage-perspective">
      <motion.div
        id="notch-stage"
        className="notch-stage"
        aria-label="Interactive Notchi preview"
        style={{ rotateX, scale }}
      >
        <img
          className="stage-backdrop"
          src={asset("images/desktop-backdrop.jpg")}
          alt=""
          width={1376}
          height={768}
          fetchPriority="high"
        />

        <div className="stage-content">
          <div className="stage-topbar">
            <span className="stage-label">Interactive Windows Preview</span>
            <button
              type="button"
              id="notch-pill"
              className="notch-pill"
              aria-expanded={expanded}
              onClick={() => setExpanded((v) => !v)}
            >
              <span
                id="pill-dot"
                className={`pill-dot ${pillDotClass}`}
                aria-hidden="true"
              />
              <span id="pill-text" className="pill-text">
                {pillText}
              </span>
            </button>
            <button
              id="notch-collapse-toggle"
              className="btn-small"
              type="button"
              aria-expanded={expanded}
              onClick={() => setExpanded((v) => !v)}
            >
              {expanded ? "Collapse pill" : "Expand notch"}
            </button>
          </div>

          <AnimatePresence>
            {hudToast && (
              <motion.div
                className="hud-toast"
                role="status"
                aria-live="polite"
                initial={{ opacity: 0, y: -10, scale: 0.96 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: -8, scale: 0.96 }}
                transition={{ type: "spring", stiffness: 420, damping: 28 }}
              >
                {hudToast}
              </motion.div>
            )}
          </AnimatePresence>

          <AnimatePresence initial={false}>
            {expanded && (
              <motion.div
                key="notch-expanded-shell"
                className="notch-morph-shell"
                initial={{ opacity: 0, height: 0, borderRadius: 999 }}
                animate={{ opacity: 1, height: "auto", borderRadius: 14 }}
                exit={{ opacity: 0, height: 0, borderRadius: 999 }}
                transition={{ type: "spring", stiffness: 420, damping: 28 }}
              >
                <div className="notch-morph-inner">
                  <div
                    className="notch-tabs"
                    role="tablist"
                    aria-label="Notchi tabs"
                  >
                    {TABS.map((tab, idx) => {
                      const selected = activeTab === tab.id;
                      return (
                        <button
                          key={tab.id}
                          id={`tab-${tab.id}`}
                          className="notch-tab"
                          type="button"
                          role="tab"
                          aria-selected={selected}
                          aria-controls={`panel-${tab.id}`}
                          tabIndex={selected ? 0 : -1}
                          onClick={() => setActiveTab(tab.id)}
                          onKeyDown={(e) => handleTabKeyDown(e, idx)}
                        >
                          {selected && (
                            <motion.span
                              layoutId="notch-tab-pill"
                              className="tab-active-bg"
                              transition={{
                                type: "spring",
                                stiffness: 440,
                                damping: 32,
                              }}
                            />
                          )}
                          {tab.label}
                        </button>
                      );
                    })}
                  </div>

                  <AnimatePresence mode="wait">
                    {activeTab === "media" && (
                      <motion.div
                        key="media"
                        id="panel-media"
                        className="tab-panel"
                        role="tabpanel"
                        aria-labelledby="tab-media"
                        initial={{ opacity: 0, y: 6 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -6 }}
                        transition={{ duration: 0.16 }}
                      >
                        <div className="media-head">
                          <div className="album-box" aria-hidden="true">
                            {[0.45, 0.9, 0.65, 0.8].map((h, i) => (
                              <motion.span
                                key={i}
                                className="eq-bar"
                                animate={
                                  playing
                                    ? { scaleY: [h, 0.25, 1, h] }
                                    : { scaleY: 0.35 }
                                }
                                transition={
                                  playing
                                    ? {
                                        duration: 0.65 + i * 0.12,
                                        repeat: Infinity,
                                        ease: "easeInOut",
                                      }
                                    : { duration: 0.2 }
                                }
                              />
                            ))}
                          </div>
                          <div className="track-info">
                            <div id="track-title" className="track-title">
                              {track.title}
                            </div>
                            <div id="track-artist" className="track-artist">
                              {track.artist}
                            </div>
                          </div>
                          <div className="media-controls">
                            <button
                              id="media-prev"
                              className="icon-btn"
                              type="button"
                              aria-label="Previous track"
                              onClick={() => {
                                setTrackIdx(
                                  (i) => (i - 1 + TRACKS.length) % TRACKS.length
                                );
                                setSeekPct(10);
                              }}
                            >
                              Prev
                            </button>
                            <button
                              id="media-play"
                              className="icon-btn primary-ctrl"
                              type="button"
                              aria-label={
                                playing
                                  ? "Pause sample track"
                                  : "Play sample track"
                              }
                              aria-pressed={playing}
                              onClick={() => setPlaying((p) => !p)}
                            >
                              {playing ? "Pause" : "Play"}
                            </button>
                            <button
                              id="media-next"
                              className="icon-btn"
                              type="button"
                              aria-label="Next track"
                              onClick={() => {
                                setTrackIdx((i) => (i + 1) % TRACKS.length);
                                setSeekPct(10);
                              }}
                            >
                              Next
                            </button>
                          </div>
                        </div>
                        <div className="seek-row">
                          <label className="sr-only" htmlFor="media-seek">
                            Track progress
                          </label>
                          <input
                            id="media-seek"
                            type="range"
                            min={0}
                            max={100}
                            value={seekPct}
                            onChange={(e) => setSeekPct(Number(e.target.value))}
                          />
                          <span id="media-time" className="mono-small">
                            {mm}:{ss} / {track.duration}
                          </span>
                        </div>
                        <p id="lyric-line" className="lyric-line">
                          {track.lyrics[lyricIdx]}
                        </p>
                      </motion.div>
                    )}

                    {activeTab === "shelf" && (
                      <motion.div
                        key="shelf"
                        id="panel-shelf"
                        className="tab-panel"
                        role="tabpanel"
                        aria-labelledby="tab-shelf"
                        initial={{ opacity: 0, y: 6 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -6 }}
                        transition={{ duration: 0.16 }}
                      >
                        <div className="shelf-head">
                          <span id="shelf-count" className="mono-small">
                            {shelfItems.length} / 16 staged
                          </span>
                          <div className="shelf-actions">
                            <button
                              id="shelf-add"
                              className="btn-small"
                              type="button"
                              disabled={shelfItems.length >= SAMPLE_FILES.length}
                              onClick={() =>
                                setShelfItems((items) =>
                                  items.length < SAMPLE_FILES.length
                                    ? [...items, SAMPLE_FILES[items.length]]
                                    : items
                                )
                              }
                            >
                              Add sample file
                            </button>
                            <button
                              id="shelf-clear"
                              className="btn-small"
                              type="button"
                              disabled={shelfItems.length === 0}
                              onClick={() => setShelfItems([])}
                            >
                              Clear shelf
                            </button>
                          </div>
                        </div>
                        {shelfItems.length === 0 ? (
                          <div id="shelf-empty" className="state-box">
                            Shelf is empty. Add a sample file to preview
                            drag-and-drop staging.
                          </div>
                        ) : (
                          <ul id="shelf-list" className="shelf-list">
                            <AnimatePresence>
                              {shelfItems.map((name, idx) => (
                                <motion.li
                                  key={name}
                                  className="shelf-item"
                                  initial={{ opacity: 0, y: -6, scale: 0.97 }}
                                  animate={{ opacity: 1, y: 0, scale: 1 }}
                                  exit={{ opacity: 0, x: 12 }}
                                  transition={{
                                    type: "spring",
                                    stiffness: 420,
                                    damping: 28,
                                  }}
                                >
                                  <span>{name}</span>
                                  <button
                                    type="button"
                                    className="btn-small"
                                    aria-label={`Remove ${name}`}
                                    onClick={() =>
                                      setShelfItems((items) =>
                                        items.filter((_, i) => i !== idx)
                                      )
                                    }
                                  >
                                    Remove
                                  </button>
                                </motion.li>
                              ))}
                            </AnimatePresence>
                          </ul>
                        )}
                      </motion.div>
                    )}

                    {activeTab === "ask" && (
                      <motion.div
                        key="ask"
                        id="panel-ask"
                        className="tab-panel"
                        role="tabpanel"
                        aria-labelledby="tab-ask"
                        initial={{ opacity: 0, y: 6 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -6 }}
                        transition={{ duration: 0.16 }}
                      >
                        <form
                          id="ask-form"
                          className="ask-form"
                          noValidate
                          onSubmit={(e) => {
                            e.preventDefault();
                            setAskOutput(evaluateAsk(askInput));
                          }}
                        >
                          <label className="ask-label" htmlFor="ask-input">
                            Offline calculator, unit converter, and slash
                            utilities
                          </label>
                          <div className="ask-row">
                            <input
                              id="ask-input"
                              type="text"
                              value={askInput}
                              onChange={(e) => setAskInput(e.target.value)}
                              placeholder="Try: 15% off 240, 38 c to f, /uuid, /pass 16"
                              autoComplete="off"
                            />
                            <button
                              className="btn-small accent-btn"
                              type="submit"
                            >
                              Run
                            </button>
                          </div>
                        </form>
                        <div className="chip-row" aria-label="Quick examples">
                          {["15% off 240", "38 c to f", "/uuid"].map(
                            (example) => (
                              <button
                                key={example}
                                className="chip-btn"
                                type="button"
                                data-ask={example}
                                onClick={() => {
                                  setAskInput(example);
                                  setAskOutput(evaluateAsk(example));
                                }}
                              >
                                {example}
                              </button>
                            )
                          )}
                        </div>
                        <div
                          id="ask-output"
                          className="state-box"
                          aria-live="polite"
                        >
                          {askOutput}
                        </div>
                      </motion.div>
                    )}

                    {activeTab === "hud" && (
                      <motion.div
                        key="hud"
                        id="panel-hud"
                        className="tab-panel"
                        role="tabpanel"
                        aria-labelledby="tab-hud"
                        initial={{ opacity: 0, y: 6 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -6 }}
                        transition={{ duration: 0.16 }}
                      >
                        <div className="hud-toggles">
                          <button
                            id="hud-mic"
                            className="toggle-chip"
                            type="button"
                            aria-pressed={micMuted}
                            onClick={() => {
                              const next = !micMuted;
                              setMicMuted(next);
                              setHudToast(
                                next ? "Microphone muted" : "Microphone active"
                              );
                            }}
                          >
                            Mic mute: {micMuted ? "On" : "Off"}
                          </button>
                          <button
                            id="hud-awake"
                            className="toggle-chip"
                            type="button"
                            aria-pressed={awake}
                            onClick={() => {
                              const next = !awake;
                              setAwake(next);
                              setHudToast(
                                next ? "Keep Awake enabled" : "Keep Awake off"
                              );
                            }}
                          >
                            Keep awake: {awake ? "On" : "Off"}
                          </button>
                          <button
                            id="hud-dnd"
                            className="toggle-chip"
                            type="button"
                            aria-pressed={dnd}
                            onClick={() => {
                              const next = !dnd;
                              setDnd(next);
                              setHudToast(
                                next ? "Do Not Disturb on" : "Do Not Disturb off"
                              );
                            }}
                          >
                            Do Not Disturb: {dnd ? "On" : "Off"}
                          </button>
                        </div>
                        <div className="seek-row">
                          <label className="hud-vol-label" htmlFor="hud-volume">
                            System volume
                          </label>
                          <input
                            id="hud-volume"
                            type="range"
                            min={0}
                            max={100}
                            value={volume}
                            onChange={(e) => {
                              const v = Number(e.target.value);
                              setVolume(v);
                              setHudToast(`System Volume: ${v}%`);
                            }}
                          />
                          <span id="hud-vol-val" className="mono-small">
                            {volume}%
                          </span>
                        </div>
                      </motion.div>
                    )}
                  </AnimatePresence>
                </div>
              </motion.div>
            )}
          </AnimatePresence>

          <div className="stage-dock" aria-label="Quick hotkey triggers">
            <button
              id="dock-ask-btn"
              type="button"
              className="dock-key-btn"
              onClick={() => {
                setExpanded(true);
                setActiveTab("ask");
              }}
            >
              <kbd>Ctrl+Alt+Space</kbd>
              <span>Open Ask</span>
            </button>
            <button
              id="dock-mic-btn"
              type="button"
              className="dock-key-btn"
              onClick={() => {
                const next = !micMuted;
                setMicMuted(next);
                setHudToast(next ? "Microphone muted" : "Microphone active");
              }}
            >
              <kbd>Ctrl+Alt+M</kbd>
              <span>{micMuted ? "Unmute Mic" : "Mute Mic"}</span>
            </button>
            <button
              id="dock-play-btn"
              type="button"
              className="dock-key-btn"
              onClick={() => {
                setExpanded(true);
                setActiveTab("media");
                setPlaying((p) => !p);
              }}
            >
              <kbd>Middle-Click</kbd>
              <span>{playing ? "Pause Media" : "Play Media"}</span>
            </button>
          </div>
        </div>
      </motion.div>
    </div>
  );
}
