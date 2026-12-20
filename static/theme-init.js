// Applies the saved or system theme before the first paint, so the window
// never flashes the wrong colours. Loaded as a file because the CSP allows
// no inline scripts. Kept in step with src/lib/theme.svelte.ts.
(function () {
  var pref = "system";
  try {
    pref = localStorage.getItem("nakil.theme") || "system";
  } catch (e) {}
  var dark = pref === "dark" || (pref !== "light" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
})();
