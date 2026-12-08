/** Removes the HTML splash from index.html once the app can show real content. */
export function hideBootSplash(): void {
  const el = document.getElementById("boot-splash");
  if (!el || el.dataset.done !== undefined) return;
  el.dataset.done = "";
  // Matches the 200 ms fade in index.html; removed so it costs nothing afterwards.
  setTimeout(() => el.remove(), 220);
}
