import {
  Links,
  Meta,
  Outlet,
  Scripts,
  ScrollRestoration,
} from "@remix-run/react";
import { MotionConfig } from "framer-motion";
import "./styles/global.css";

const themeInitScript = `
(function() {
  try {
    var t = localStorage.getItem("notchi-theme");
    if (t === "light" || t === "dark") {
      document.documentElement.setAttribute("data-theme", t);
    }
  } catch (e) {}
})();
`;

export function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" data-theme="dark" suppressHydrationWarning>
      <head>
        <meta charSet="utf-8" />
        <meta name="viewport" content="width=device-width, initial-scale=1" />
        <title>Notchi - 566 KB Native Notch Utility for Windows</title>
        <meta
          name="description"
          content="Dynamic Island / Living Notch for Windows in ~566 KB of pure Rust (Win32/WinRT, zero Electron). Media controls, synced lyrics, file shelf, clipboard history, screen OCR, and offline utilities."
        />
        <link
          rel="icon"
          type="image/svg+xml"
          href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'%3E%3Crect x='2' y='8' width='28' height='16' rx='8' fill='%2310131B' stroke='%23303848' stroke-width='1.5'/%3E%3Ccircle cx='9.5' cy='16' r='3.2' fill='%2338BDF8'/%3E%3C/svg%3E"
        />
        <link rel="preconnect" href="https://fonts.googleapis.com" />
        <link
          rel="preconnect"
          href="https://fonts.gstatic.com"
          crossOrigin="anonymous"
        />
        <link
          href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500&family=Plus+Jakarta+Sans:wght@400;500;600;700&display=swap"
          rel="stylesheet"
        />
        <script dangerouslySetInnerHTML={{ __html: themeInitScript }} />
        <Meta />
        <Links />
      </head>
      <body id="top">
        {children}
        <ScrollRestoration />
        <Scripts />
      </body>
    </html>
  );
}

export function HydrateFallback() {
  return (
    <div className="hydrate-shell">
      <div className="container">
        <h1>A 566 KB notch for Windows.</h1>
        <p className="lead">Loading interactive Notchi preview...</p>
      </div>
    </div>
  );
}

export default function App() {
  return (
    <MotionConfig reducedMotion="user">
      <Outlet />
    </MotionConfig>
  );
}
