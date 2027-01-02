import { useEffect, useState } from "react";

/**
 * Returns `true` if the user has expressed a preference for reduced motion
 * via the CSS `prefers-reduced-motion` media query.
 * Uses a SSR-safe pattern: on the server, `window` is unavailable, so we
 * default to `false` (no reduced-motion constraint), and on the client we
 * subscribe to the media query change.
 */
export function useWindowReducedMotion(): boolean {
  const [reduced, setReduced] = useState(
    // SSR: window is undefined -> default to false (show overlay).
    typeof window === "undefined" ? false : window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  );

  useEffect(() => {
    const media = window.matchMedia("(prefers-reduced-motion: reduce)");
    const listener = (event: MediaQueryListEvent) => setReduced(event.matches);
    media.addListener(listener);
    return () => media.removeListener(listener);
  }, []);

  return reduced;
}
