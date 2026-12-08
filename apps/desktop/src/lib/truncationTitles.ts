/** "Truncated text always has a tooltip" (Step 3): when the pointer or focus reaches an element whose
 *  text is cut off (`truncate`, `line-clamp-*` or any overflow ellipsis), its full text becomes the
 *  native tooltip. One delegated listener for the whole app; costs nothing until hovered. */
export function isTruncated(el: HTMLElement): boolean {
  return el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1;
}

export function installTruncationTitles(root: Document = document): () => void {
  const onOver = (e: Event) => {
    const el = (e.target as HTMLElement | null)?.closest?.<HTMLElement>(".truncate, [class*='line-clamp-']");
    if (!el || el.hasAttribute("title") || el.dataset.autoTitle === "0") return;
    if (isTruncated(el)) {
      const text = el.textContent?.trim();
      if (text) el.title = text;
    }
  };
  root.addEventListener("pointerover", onOver, { passive: true });
  root.addEventListener("focusin", onOver);
  return () => {
    root.removeEventListener("pointerover", onOver);
    root.removeEventListener("focusin", onOver);
  };
}
