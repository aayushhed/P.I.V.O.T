/**
 * Custom geometric outlined/engraved SVG wordmark for "AAYUSHHED".
 * Original retro-futuristic slanted letterforms — no external fonts,
 * no copied logos, sharp at every DPI and size.
 */

const SVG_NS = "http://www.w3.org/2000/svg";

function svgEl(tag, attrs = {}) {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) {
    node.setAttribute(k, String(v));
  }
  return node;
}

// Each letter sits inside a 46x48 cell, spaced by 54px, slanted with skewX(-14).
const LETTER_PATHS = [
  // A
  "M4 48 L20 2 H28 L44 48 H35 L31.5 36 H16.5 L13 48 Z M19 28 H29 L24 12 Z",
  // A
  "M58 48 L74 2 H82 L98 48 H89 L85.5 36 H70.5 L67 48 Z M73 28 H83 L78 12 Z",
  // Y
  "M108 2 H118 L128 22 L138 2 H148 L132.5 30 V48 H123.5 V30 Z",
  // U
  "M162 2 H171 V35 L176 40 H188 L193 35 V2 H202 V38 L192 48 H172 L162 38 Z",
  // S
  "M222 2 H256 V10 H228 L224 14 V19 L228 22 H249 L257 29 V41 L249 48 H216 V40 H244 L248 36 V31 L244 28 H223 L215 21 V9 Z",
  // H
  "M270 2 H279 V21 H301 V2 H310 V48 H301 V29 H279 V48 H270 Z",
  // H
  "M324 2 H333 V21 H355 V2 H364 V48 H355 V29 H333 V48 H324 Z",
  // E
  "M378 2 H416 V10 H387 V21 H410 V29 H387 V40 H416 V48 H378 Z",
  // D
  "M430 2 H458 L470 14 V36 L458 48 H430 Z M439 10 V40 H454 L461 33 V17 L454 10 Z",
];

/**
 * Builds an accessible inline SVG element rendering the AAYUSHHED signature.
 * @param {{ className?: string, compact?: boolean }} [options]
 * @returns {SVGSVGElement}
 */
export function createSignatureWordmark({ className = "aayushhed-wordmark", compact = false } = {}) {
  const svg = svgEl("svg", {
    class: className,
    viewBox: compact ? "0 0 500 62" : "0 0 504 72",
    role: "img",
    "aria-label": "AAYUSHHED",
    preserveAspectRatio: "xMinYMid meet",
  });

  // Subtle engraved top & bottom hairline rails
  svg.append(
    svgEl("line", {
      x1: "4",
      y1: compact ? "56" : "66",
      x2: "494",
      y2: compact ? "56" : "66",
      class: "wordmark-rail",
    })
  );

  if (!compact) {
    svg.append(
      svgEl("line", {
        x1: "14",
        y1: "6",
        x2: "498",
        y2: "6",
        class: "wordmark-rail-subtle",
      })
    );
  }

  // Offset engraved shadow group
  const shadowGroup = svgEl("g", {
    transform: compact ? "translate(18, 6) skewX(-14)" : "translate(20, 12) skewX(-14)",
    class: "wordmark-shadow-group",
  });
  for (const d of LETTER_PATHS) {
    shadowGroup.append(svgEl("path", { d, "fill-rule": "evenodd" }));
  }

  // Primary outlined geometric letterforms
  const letterGroup = svgEl("g", {
    transform: compact ? "translate(16, 4) skewX(-14)" : "translate(18, 10) skewX(-14)",
    class: "wordmark-letter-group",
  });
  for (const d of LETTER_PATHS) {
    letterGroup.append(svgEl("path", { d, "fill-rule": "evenodd" }));
  }

  svg.append(shadowGroup, letterGroup);
  return svg;
}
