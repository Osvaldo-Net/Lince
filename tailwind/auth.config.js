module.exports = {
  content: ["./templates/**/*.html", "./static/js/**/*.js", "!./static/js/vendor/**", "./static/i18n/*.json"],
  darkMode: "class",
  theme: {
    extend: {
      colors: {
        dark1: "#0b0d12", dark2: "#11141b", dark3: "#1a1e28",
        brand: {
          50: "#ECFEFF", 100: "#CFFAFE", 400: "#22D3EE",
          500: "#06B6D4", 600: "#0891B2", 700: "#0E7490"
        }
      },
      fontFamily: {
        sans: ["Inter", "system-ui", "sans-serif"],
        display: ["Inter Tight", "Inter", "system-ui", "sans-serif"]
      }
    }
  }
};
