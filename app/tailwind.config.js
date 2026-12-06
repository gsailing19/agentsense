import tailwindAnimate from "tailwindcss-animate";

/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      borderRadius: {
        brand: "var(--radius-brand)",
        card: "var(--radius-card)",
        pill: "var(--radius-pill)",
      },
      fontFamily: {
        sans: ["var(--font-sans)"],
        mono: ["var(--font-mono)"],
      },
      fontSize: {
        "large-title": "var(--text-large-title)",
        "title-1": "var(--text-title-1)",
        "title-2": "var(--text-title-2)",
        "title-3": "var(--text-title-3)",
        headline: "var(--text-headline)",
        body: "var(--text-body)",
        callout: "var(--text-callout)",
        subheadline: "var(--text-subheadline)",
        footnote: "var(--text-footnote)",
        caption: "var(--text-caption)",
      },
    },
  },
  plugins: [tailwindAnimate],
};
