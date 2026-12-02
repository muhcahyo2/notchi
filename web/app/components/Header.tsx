import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion, useScroll, useSpring } from "framer-motion";

export function Header() {
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [menuOpen, setMenuOpen] = useState(false);
  const menuBtnRef = useRef<HTMLButtonElement>(null);

  const { scrollYProgress } = useScroll();
  const scaleX = useSpring(scrollYProgress, {
    stiffness: 240,
    damping: 30,
    restDelta: 0.001,
  });

  useEffect(() => {
    const current = document.documentElement.getAttribute("data-theme");
    if (current === "light" || current === "dark") {
      setTheme(current);
    }
  }, []);

  useEffect(() => {
    if (!menuOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setMenuOpen(false);
        menuBtnRef.current?.focus();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [menuOpen]);

  function toggleTheme() {
    const next = theme === "light" ? "dark" : "light";
    setTheme(next);
    document.documentElement.setAttribute("data-theme", next);
    try {
      localStorage.setItem("notchi-theme", next);
    } catch (_) {}
  }

  return (
    <header className="site-header">
      <div className="container header-inner">
        <a className="brand" href="#top">
          <svg
            className="brand-mark"
            width="28"
            height="16"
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
          <span className="brand-name">Notchi</span>
        </a>

        <nav className="desktop-nav" aria-label="Primary">
          <a href="#preview">Preview</a>
          <a href="#gallery">Visuals</a>
          <a href="#footprint">Footprint</a>
          <a href="#capabilities">Capabilities</a>
          <a href="#download">Download</a>
          <a
            href="https://github.com/muhcahyo2/notchi"
            target="_blank"
            rel="noopener noreferrer"
          >
            GitHub
          </a>
        </nav>

        <div className="header-actions">
          <button
            id="theme-toggle"
            className="btn-ghost"
            type="button"
            aria-pressed={theme === "light"}
            onClick={toggleTheme}
          >
            {theme === "light" ? "Dark mode" : "Light mode"}
          </button>
          <button
            ref={menuBtnRef}
            id="menu-toggle"
            className="btn-ghost mobile-only"
            type="button"
            aria-expanded={menuOpen}
            aria-controls="mobile-nav"
            onClick={() => setMenuOpen((o) => !o)}
          >
            Menu
          </button>
        </div>
      </div>

      <AnimatePresence>
        {menuOpen && (
          <motion.nav
            id="mobile-nav"
            className="mobile-nav"
            aria-label="Mobile"
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.22, ease: "easeOut" }}
          >
            <a href="#preview" onClick={() => setMenuOpen(false)}>
              Preview
            </a>
            <a href="#gallery" onClick={() => setMenuOpen(false)}>
              Visuals
            </a>
            <a href="#footprint" onClick={() => setMenuOpen(false)}>
              Footprint
            </a>
            <a href="#capabilities" onClick={() => setMenuOpen(false)}>
              Capabilities
            </a>
            <a href="#download" onClick={() => setMenuOpen(false)}>
              Download
            </a>
            <a
              href="https://github.com/muhcahyo2/notchi"
              target="_blank"
              rel="noopener noreferrer"
              onClick={() => setMenuOpen(false)}
            >
              GitHub
            </a>
          </motion.nav>
        )}
      </AnimatePresence>

      <motion.div
        className="scroll-progress"
        style={{ scaleX }}
        aria-hidden="true"
      />
    </header>
  );
}
