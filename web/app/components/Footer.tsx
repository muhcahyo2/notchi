export function Footer() {
  return (
    <footer className="site-footer">
      <div className="container footer-inner">
        <div className="footer-brand">
          <svg
            className="brand-mark"
            width="24"
            height="14"
            viewBox="0 0 28 16"
            aria-hidden="true"
          >
            <rect
              x="0.75"
              y="0.75"
              width="26.5"
              height="14.5"
              rx="7.25"
              fill="#10131B"
              stroke="#303848"
              strokeWidth="1.5"
            />
            <circle cx="8" cy="8" r="3" fill="#38BDF8" />
          </svg>
          <span>Notchi. MIT Licensed, built in Rust for Windows.</span>
        </div>
        <div className="footer-links">
          <a
            href="https://github.com/muhcahyo2/notchi/releases"
            target="_blank"
            rel="noopener noreferrer"
          >
            Releases
          </a>
          <a
            href="https://github.com/muhcahyo2/notchi"
            target="_blank"
            rel="noopener noreferrer"
          >
            Source
          </a>
          <a
            href="https://github.com/muhcahyo2/notchi/blob/main/ROADMAP.md"
            target="_blank"
            rel="noopener noreferrer"
          >
            Roadmap
          </a>
          <a
            href="https://github.com/muhcahyo2/notchi/blob/main/CONTRIBUTING.md"
            target="_blank"
            rel="noopener noreferrer"
          >
            Contributing
          </a>
          <a
            href="https://github.com/sponsors/muhcahyo2"
            target="_blank"
            rel="noopener noreferrer"
          >
            Sponsor
          </a>
        </div>
      </div>
    </footer>
  );
}
