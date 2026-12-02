import { useState } from "react";

export function DownloadSection() {
  const [shaFeedback, setShaFeedback] = useState("");
  const [buildFeedback, setBuildFeedback] = useState("");

  async function copyText(text: string, setFeedback: (msg: string) => void) {
    let copied = false;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
        copied = true;
      }
    } catch (_) {}
    if (!copied) {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.setAttribute("readonly", "");
      ta.style.position = "absolute";
      ta.style.left = "-9999px";
      document.body.appendChild(ta);
      ta.select();
      try {
        copied = document.execCommand("copy");
      } catch (_) {}
      document.body.removeChild(ta);
    }
    setFeedback(
      copied ? "Copied to clipboard." : "Copy failed. Select and copy manually."
    );
  }

  const shaCmd = "Get-FileHash .\\notchi.exe -Algorithm SHA256";
  const buildCmd = "cargo test --locked && cargo build --release --locked";

  return (
    <section id="download" className="section">
      <div className="container download-grid">
        <div className="download-block">
          <h2>Download &amp; Verify</h2>
          <p>
            Grab the portable executable or zip bundle from GitHub Releases.
            Because Notchi is an independent open-source binary not yet
            code-signed, Windows SmartScreen may prompt on first run (More info,
            then Run anyway).
          </p>
          <div className="code-box">
            <code id="sha-cmd">{shaCmd}</code>
            <button
              className="btn-small copy-btn"
              type="button"
              onClick={() => copyText(shaCmd, setShaFeedback)}
            >
              Copy
            </button>
          </div>
          <p className="copy-feedback mono-small" aria-live="polite">
            {shaFeedback}
          </p>
          <div className="cta-row">
            <a
              className="btn-primary"
              href="https://github.com/muhcahyo2/notchi/releases/latest"
            >
              Download from GitHub Releases
            </a>
          </div>
        </div>

        <div className="download-block">
          <h2>Build from Source &amp; Support</h2>
          <p>
            Notchi is 100% free and open source under the MIT License. You can
            build it locally with Rust 2021, contribute a translation in 5
            minutes via <code>langs/*.ini</code>, or sponsor development.
          </p>
          <div className="code-box">
            <code id="build-cmd">{buildCmd}</code>
            <button
              className="btn-small copy-btn"
              type="button"
              onClick={() => copyText(buildCmd, setBuildFeedback)}
            >
              Copy
            </button>
          </div>
          <p className="copy-feedback mono-small" aria-live="polite">
            {buildFeedback}
          </p>
          <div className="cta-row">
            <a
              className="btn-secondary"
              href="https://github.com/sponsors/muhcahyo2"
              target="_blank"
              rel="noopener noreferrer"
            >
              Sponsor on GitHub
            </a>
            <a
              className="btn-secondary"
              href="https://github.com/muhcahyo2/notchi/blob/main/CONTRIBUTING.md"
              target="_blank"
              rel="noopener noreferrer"
            >
              Contributing guide
            </a>
          </div>
        </div>
      </div>
    </section>
  );
}
