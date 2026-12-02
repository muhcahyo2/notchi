import { useEffect, useState } from "react";
import { motion } from "framer-motion";
import { Header } from "../components/Header";
import { LivingNotchStage } from "../components/LivingNotchStage";
import { ScreenshotGallery } from "../components/ScreenshotGallery";
import { FootprintSection } from "../components/FootprintSection";
import { CapabilitiesSection } from "../components/CapabilitiesSection";
import { DownloadSection } from "../components/DownloadSection";
import { Footer } from "../components/Footer";

const HERO_SPECS = [
  { value: "566.5 KB", label: "Portable .exe" },
  { value: "1.9 MB", label: "Measured idle RAM" },
  { value: "2 crates", label: "windows + windows-core" },
  { value: "0", label: "Electron / WebView2" },
];

export default function Index() {
  const [releaseText, setReleaseText] = useState(
    "Checking latest release on GitHub..."
  );
  const [downloadUrl, setDownloadUrl] = useState(
    "https://github.com/muhcahyo2/notchi/releases/latest"
  );
  const [downloadLabel, setDownloadLabel] = useState("Download Notchi v1.0.0");

  useEffect(() => {
    fetch("https://api.github.com/repos/muhcahyo2/notchi/releases/latest", {
      headers: { Accept: "application/vnd.github+json" },
    })
      .then((res) => {
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        return res.json();
      })
      .then((data) => {
        if (data?.tag_name) {
          const date = data.published_at ? data.published_at.slice(0, 10) : "";
          setReleaseText(
            `Latest release: ${data.tag_name}${date ? ` (${date})` : ""} · Portable Windows x64`
          );
          if (data.html_url) setDownloadUrl(data.html_url);
          setDownloadLabel(`Download Notchi ${data.tag_name}`);
        } else {
          setReleaseText("v1.0.0 portable build available on GitHub Releases.");
        }
      })
      .catch(() => {
        setReleaseText("v1.0.0 portable build available on GitHub Releases.");
      });
  }, []);

  return (
    <>
      <a className="skip-link" href="#main">
        Skip to main content
      </a>
      <Header />
      <main id="main">
        <section id="preview" className="hero section">
          <div className="container">
            <motion.div
              className="hero-header"
              initial={{ opacity: 0, y: 18 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ type: "spring", stiffness: 280, damping: 26 }}
            >
              <h1>
                <span className="hero-accent">566.5 KB.</span>{" "}
                <span>Everything your Windows top bar was missing.</span>
              </h1>
              <p className="lead">
                Notchi is a native Win32 and WinRT desktop utility written in
                pure Rust, with zero Electron or WebView2. Media controls,
                synced lyrics, file staging, clipboard history, screen OCR, and
                offline utilities in one living notch.
              </p>
              <div className="cta-row">
                <a
                  id="primary-download"
                  className="btn-primary"
                  href={downloadUrl}
                >
                  {downloadLabel}
                </a>
                <a
                  className="btn-secondary"
                  href="https://github.com/muhcahyo2/notchi"
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  Read source on GitHub
                </a>
              </div>
              <p
                id="release-status"
                className="release-status"
                aria-live="polite"
              >
                {releaseText}
              </p>

              <div className="spec-strip" aria-label="Verified specifications">
                {HERO_SPECS.map((spec, idx) => (
                  <motion.div
                    key={spec.label}
                    className="spec-item"
                    initial={{ opacity: 0, y: 10 }}
                    animate={{ opacity: 1, y: 0 }}
                    transition={{ delay: 0.08 * idx, duration: 0.3 }}
                  >
                    <span className="spec-val mono-small">{spec.value}</span>
                    <span className="spec-lbl">{spec.label}</span>
                  </motion.div>
                ))}
              </div>
            </motion.div>

            <LivingNotchStage />
          </div>
        </section>

        <ScreenshotGallery />
        <FootprintSection />
        <CapabilitiesSection />
        <DownloadSection />
      </main>
      <Footer />
    </>
  );
}
