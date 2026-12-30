module.exports = {
  content: ["./templates/**/*.html", "./static/js/**/*.js", "!./static/js/vendor/**", "./static/i18n/*.json"],
  darkMode: "class",
  theme: {
    extend: {
      colors: {
        slate: { 700: "#2A4857", 800: "#203A47" },
        dark1: "#0E1A21", dark2: "#14252E", dark3: "#1C333F",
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
