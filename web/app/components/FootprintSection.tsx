import { useRef } from "react";
import { motion, useScroll, useTransform } from "framer-motion";
import { asset } from "../lib/asset";

export function FootprintSection() {
  const deskRef = useRef<HTMLDivElement>(null);
  const { scrollYProgress } = useScroll({
    target: deskRef,
    offset: ["start end", "end start"],
  });
  const deskY = useTransform(scrollYProgress, [0, 1], [-16, 16]);

  return (
    <section id="footprint" className="section">
      <div className="container footprint-grid">
        <div className="footprint-copy">
          <h2>Built like a system component, not a browser tab.</h2>
          <p>
            Most desktop HUDs bundle Chromium or WebView2 just to draw a small
            bar at the top of the screen. Notchi renders directly to a layered
            Win32 window via GDI DIB surfaces (<code>src/canvas.rs</code>) and
            compiles with <code>opt-level = &quot;z&quot;</code> and fat LTO.
          </p>

          <div className="size-compare" aria-label="Binary size comparison">
            <div className="compare-row">
              <div className="compare-meta">
                <span>Notchi v1.0.0 (native Rust)</span>
                <span className="mono-small">566.5 KB</span>
              </div>
              <div className="bar-track">
                <motion.div
                  className="bar-fill bar-notchi"
                  initial={{ width: 0 }}
                  whileInView={{ width: "2%" }}
                  viewport={{ once: true, amount: 0.4 }}
                  transition={{ duration: 0.5, ease: "easeOut" }}
                />
              </div>
            </div>
            <div className="compare-row">
              <div className="compare-meta">
                <span>Typical Electron / WebView2 utility</span>
                <span className="mono-small">80 to 200 MB</span>
              </div>
              <div className="bar-track">
                <motion.div
                  className="bar-fill bar-other"
                  initial={{ width: 0 }}
                  whileInView={{ width: "100%" }}
                  viewport={{ once: true, amount: 0.4 }}
                  transition={{ duration: 0.7, ease: "easeOut" }}
                />
              </div>
            </div>
          </div>

          <ul className="fact-list">
            <li>
              Two Rust dependencies only: <code>windows</code> and{" "}
              <code>windows-core</code>.
            </li>
            <li>
              Active working-set trimming via{" "}
              <code>SetProcessWorkingSetSize</code> (measured{" "}
              <code>1.9 MB</code> working set / <code>7 MB</code> private bytes
              idle on Windows 11).
            </li>
            <li>
              100% local state in{" "}
              <code>%LOCALAPPDATA%\Notchi\config.ini</code>, zero telemetry.
            </li>
            <li>SHA-256 verified auto-updater against GitHub Releases.</li>
          </ul>
        </div>

        <div ref={deskRef} className="desk-showcase">
          <motion.div className="desk-frame" style={{ y: deskY }}>
            <img
              src={asset("images/desk-setup.jpg")}
              alt="Dark-matte Windows ultrawide developer desk setup with mechanical keyboard and warm-white monitor light bar"
              width={1376}
              height={768}
              loading="lazy"
            />
          </motion.div>
          <p className="desk-caption">
            Designed to sit cleanly at the top edge of your primary or
            secondary monitor without cluttering the Windows taskbar.
          </p>
        </div>
      </div>
    </section>
  );
}
