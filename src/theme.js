'use strict';

// Applies the last theme before the page draws, so the window never flashes the other one.
// The theme lives in Mergewatch's settings; renderer.js keeps this copy in step with them.
(function () {
  try {
    const theme = localStorage.getItem('mw.theme');
    if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme;
  } catch {
    // Without storage, the window follows the system until the settings arrive.
  }
})();
