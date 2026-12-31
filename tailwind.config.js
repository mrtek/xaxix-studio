/** @type {import('tailwindcss').Config} */
export default {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  theme: {
    extend: {
      colors: {
        brand: {
          black: "rgb(var(--brand-black) / <alpha-value>)",
          bg: "rgb(var(--brand-black) / <alpha-value>)",
          card: "rgb(var(--brand-card) / <alpha-value>)",
          surface: "rgb(var(--brand-input) / <alpha-value>)",
          input: "rgb(var(--brand-input) / <alpha-value>)",
          border: "rgb(var(--brand-border) / <alpha-value>)",
          accent: "rgb(var(--brand-accent) / <alpha-value>)",
          "accent-hover": "rgb(var(--brand-accent-hover) / <alpha-value>)",
          "accent-active": "rgb(var(--brand-accent-active) / <alpha-value>)",
          muted: "rgb(var(--brand-muted) / <alpha-value>)",
          text: "rgb(var(--brand-text) / <alpha-value>)",
        },
      },
    },
  },
  plugins: [],
}
