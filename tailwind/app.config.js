module.exports = {
  content: ["./templates/**/*.html", "./static/js/**/*.js", "!./static/js/vendor/**", "./static/i18n/*.json"],
  darkMode: "class",
  theme: {
    extend: {
      colors: {
        dark1: "#0b0d12", dark2: "#11141b", dark3: "#1a1e28",
        brand: {
          50: "#EFF6FF", 100: "#DBEAFE", 400: "#3B82F6",
          500: "#2563EB", 600: "#1D4ED8", 700: "#1E40AF"
        }
      },
      fontFamily: {
        sans: ["Inter", "system-ui", "sans-serif"],
        display: ["Inter Tight", "Inter", "system-ui", "sans-serif"]
      }
    }
  }
};
