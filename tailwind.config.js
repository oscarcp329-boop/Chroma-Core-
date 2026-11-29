/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        ink: { 950: "#060609", 900: "#09090D", 850: "#0D0D13", 800: "#121219", 750: "#17171F", 700: "#1E1E28", 600: "#2A2A36", 500: "#3A3A48" },
        violet: { 400: "#A78BFA", 500: "#8B5CF6", 600: "#7C3AED" },
        azure: { 400: "#60A5FA", 500: "#3B82F6", 600: "#2563EB" },
      },
      fontFamily: {
        sans: ['"Segoe UI Variable Text"', '"Segoe UI"', "Inter", "system-ui", "sans-serif"],
        display: ['"Segoe UI Variable Display"', '"Segoe UI"', "Inter", "system-ui", "sans-serif"],
        mono: ['"Cascadia Mono"', "Consolas", "ui-monospace", "monospace"],
      },
      boxShadow: {
        glow: "0 0 0 1px rgba(139,92,246,.35), 0 8px 32px -8px rgba(124,58,237,.45)",
        card: "0 1px 0 rgba(255,255,255,.03) inset, 0 12px 32px -16px rgba(0,0,0,.8)",
      },
      keyframes: {
        "fade-up": { from: { opacity: 0, transform: "translateY(6px)" }, to: { opacity: 1, transform: "none" } },
        "pulse-dot": { "0%,100%": { opacity: 1 }, "50%": { opacity: 0.35 } },
      },
      animation: { "fade-up": "fade-up .28s cubic-bezier(.2,.8,.2,1) both", "pulse-dot": "pulse-dot 1.4s ease-in-out infinite" },
    },
  },
  plugins: [],
};
