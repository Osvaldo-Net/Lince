module.exports = {
  content: ["./templates/**/*.html", "./static/js/**/*.js", "!./static/js/vendor/**", "./static/i18n/*.json"],
  darkMode: "class",
  theme: {
    extend: {
      colors: {
        dark1: "#0b0d12", dark2: "#11141b", dark3: "#1a1e28",
        brand: {
          50: "#EAF2FA", 100: "#D6E4EE", 400: "#5E9AB2",
          500: "#2C5468", 600: "#243F50", 700: "#1B3140"
        }
      },
      fontFamily: {
        sans: ["Inter", "system-ui", "sans-serif"],
        display: ["Inter Tight", "Inter", "system-ui", "sans-serif"]
      }
    }
  }
};
