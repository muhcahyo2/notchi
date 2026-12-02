import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { asset } from "../lib/asset";

interface Slide {
  id: string;
  num: string;
  label: string;
  src: string;
  width: number;
  height: number;
  isNotchCapture: boolean;
  alt: string;
  caption: string;
}

const SLIDES: Slide[] = [
  {
    id: "media",
    num: "01",
    label: "Media & Lyrics",
    src: "images/notchi-media.png",
    width: 936,
    height: 564,
    isNotchCapture: true,
    alt: "Real Notchi v1.0.0 Media tab showing Midnight City by M83, progress bar, synced lyrics, and Quick Tools Dock",
    caption:
      "Actual 2x HiDPI render from Notchi's Win32/GDI engine: Windows SMTC media controls, synced LRC lyrics, and the 7-button Quick Tools Dock.",
  },
  {
    id: "pill",
    num: "02",
    label: "Collapsed Pill",
    src: "images/notchi-pill.png",
    width: 560,
    height: 152,
    isNotchCapture: true,
    alt: "Real Notchi v1.0.0 collapsed pill displaying 3-line synced lyrics at the top of the screen",
    caption:
      "Collapsed pill mode with 3-line synced lyrics floating cleanly at the top center of your monitor.",
  },
  {
    id: "shelf",
    num: "03",
    label: "Shelf & Clipboard",
    src: "images/notchi-shelf.png",
    width: 936,
    height: 564,
    isNotchCapture: true,
    alt: "Real Notchi v1.0.0 Shelf tab showing staged files for drag-and-drop and pinned/recent clipboard history",
    caption:
      "File Shelf (OLE drag-and-drop up to 16 files) paired with real-time Clipboard History and pinned clips.",
  },
  {
    id: "ask",
    num: "04",
    label: "Ask & Utilities",
    src: "images/notchi-ask.png",
    width: 936,
    height: 564,
    isNotchCapture: true,
    alt: "Real Notchi v1.0.0 Ask tab calculating 15% off 240 with result = 204 (save 36)",
    caption:
      "Ask tab with instant offline math, unit/currency conversion, slash commands, and optional Gemini AI.",
  },
  {
    id: "focus",
    num: "05",
    label: "Focus & To-Do",
    src: "images/notchi-focus.png",
    width: 936,
    height: 564,
    isNotchCapture: true,
    alt: "Real Notchi v1.0.0 Focus tab showing 25:00 Pomodoro timer and interactive To-Do checklist",
    caption:
      "Built-in Pomodoro timer (Focus, Short Break, Long Break), Stopwatch, To-Do list, and Notes.",
  },
  {
    id: "settings",
    num: "06",
    label: "Native Settings",
    src: "images/notchi-settings.png",
    width: 1120,
    height: 912,
    isNotchCapture: true,
    alt: "Real Notchi v1.0.0 native Settings window showing General options, opacity, display, and language",
    caption:
      "Native Win32 Settings window with per-monitor display selection, opacity, font scaling, and built-in languages.",
  },
];

export function ScreenshotGallery() {
  const [activeIdx, setActiveIdx] = useState(0);
  const [lightboxOpen, setLightboxOpen] = useState(false);
  const inspectBtnRef = useRef<HTMLButtonElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);

  const slide = SLIDES[activeIdx];

  useEffect(() => {
    if (!lightboxOpen) return;
    closeBtnRef.current?.focus();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setLightboxOpen(false);
        inspectBtnRef.current?.focus();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [lightboxOpen]);

  return (
    <section id="gallery" className="section section-alt">
      <div className="container">
        <div className="section-head">
          <h2>Real App Screenshots</h2>
          <p>
            Captured directly from Notchi&apos;s native Win32/GDI renderer at 2x
            HiDPI. Select any view to inspect it.
          </p>
        </div>

        <div className="gallery-split">
          <div
            className="gallery-switcher"
            role="group"
            aria-label="Gallery views"
          >
            {SLIDES.map((item, idx) => {
              const active = idx === activeIdx;
              return (
                <button
                  key={item.id}
                  id={`gallery-tab-${item.id}`}
                  type="button"
                  className={`gallery-row-btn ${active ? "is-active" : ""}`}
                  aria-pressed={active}
                  onClick={() => setActiveIdx(idx)}
                >
                  <span className="gallery-num mono-small">{item.num}</span>
                  <span className="gallery-row-body">
                    <span className="gallery-row-title">{item.label}</span>
                    {active && (
                      <motion.span
                        className="gallery-row-desc"
                        initial={{ opacity: 0, height: 0 }}
                        animate={{ opacity: 1, height: "auto" }}
                        transition={{ duration: 0.2 }}
                      >
                        {item.caption}
                      </motion.span>
                    )}
                  </span>
                </button>
              );
            })}
          </div>

          <div className="gallery-frame">
            <div className="gallery-media gallery-media-real">
              <img
                className="gallery-backdrop-img"
                src={asset("images/desktop-backdrop.jpg")}
                alt=""
                width={1376}
                height={768}
                loading="lazy"
              />
              <AnimatePresence mode="wait">
                <motion.img
                  key={slide.id}
                  src={asset(slide.src)}
                  alt={slide.alt}
                  width={slide.width}
                  height={slide.height}
                  loading="lazy"
                  className="real-capture-img"
                  initial={{ opacity: 0, scale: 0.94, y: 16 }}
                  animate={{ opacity: 1, scale: 1, y: 0 }}
                  exit={{ opacity: 0, scale: 0.97, y: -12 }}
                  transition={{ type: "spring", stiffness: 360, damping: 28 }}
                />
              </AnimatePresence>
            </div>
            <div className="gallery-caption">
              <span className="mono-small">
                {slide.width} x {slide.height}px · 2x HiDPI PNG
              </span>
              <button
                ref={inspectBtnRef}
                id="inspect-visual-btn"
                type="button"
                className="btn-small"
                onClick={() => setLightboxOpen(true)}
              >
                Inspect full size
              </button>
            </div>
          </div>
        </div>
      </div>

      <AnimatePresence>
        {lightboxOpen && (
          <motion.div
            className="modal-backdrop"
            role="dialog"
            aria-modal="true"
            aria-label={slide.label}
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.14 }}
            onClick={(e) => {
              if (e.target === e.currentTarget) {
                setLightboxOpen(false);
                inspectBtnRef.current?.focus();
              }
            }}
          >
            <motion.div
              className="modal-dialog"
              initial={{ scale: 0.95, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              exit={{ scale: 0.95, opacity: 0 }}
              transition={{ duration: 0.14 }}
            >
              <div className="modal-head">
                <strong>{slide.label}</strong>
                <button
                  ref={closeBtnRef}
                  id="close-lightbox-btn"
                  type="button"
                  className="btn-small"
                  onClick={() => {
                    setLightboxOpen(false);
                    inspectBtnRef.current?.focus();
                  }}
                >
                  Close
                </button>
              </div>
              <div className="modal-body">
                <img
                  src={asset(slide.src)}
                  alt={slide.alt}
                  width={slide.width}
                  height={slide.height}
                />
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </section>
  );
}
