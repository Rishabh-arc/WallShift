/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{vue,js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        bg: "rgb(var(--c-bg) / <alpha-value>)",
        surface: "rgb(var(--c-surface) / <alpha-value>)",
        raised: "rgb(var(--c-raised) / <alpha-value>)",
        line: "rgb(var(--c-line) / <alpha-value>)",
        "line-strong": "rgb(var(--c-line-strong) / <alpha-value>)",
        text: "rgb(var(--c-text) / <alpha-value>)",
        muted: "rgb(var(--c-muted) / <alpha-value>)",
        accent: "rgb(var(--c-accent) / <alpha-value>)",
        "accent-fg": "rgb(var(--c-accent-fg) / <alpha-value>)",
        success: "rgb(var(--c-success) / <alpha-value>)",
        warning: "rgb(var(--c-warning) / <alpha-value>)",
        danger: "rgb(var(--c-danger) / <alpha-value>)",
      },
      borderRadius: {
        sm: "8px",
        DEFAULT: "10px",
        md: "12px",
        lg: "16px",
        xl: "20px",
        "2xl": "24px",
      },
      fontFamily: {
        sans: ['"Instrument Sans"', '"Segoe UI Variable"', '"Segoe UI"', "system-ui", "sans-serif"],
        display: ['"Bricolage Grotesque"', '"Instrument Sans"', '"Segoe UI"', "sans-serif"],
      },
      boxShadow: {
        stage: "0 28px 60px -24px rgb(0 0 0 / 0.65), 0 4px 14px rgb(0 0 0 / 0.3)",
        float: "0 18px 40px -18px rgb(0 0 0 / 0.55)",
        dialog: "0 30px 70px -20px rgb(0 0 0 / 0.7)",
      },
    },
  },
  plugins: [],
};
