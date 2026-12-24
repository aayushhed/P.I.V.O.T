/**
 * Left sidebar navigation definition and monochrome SVG icon builder.
 * Clearly distinguishes functional Phase 1–3 sections from planned future modules.
 */

const SVG_NS = "http://www.w3.org/2000/svg";

/**
 * @typedef {{
 *   id: string,
 *   label: string,
 *   route: string,
 *   functional: boolean,
 *   group: "core" | "modules" | "utility",
 *   description: string,
 *   iconPaths: string[],
 * }} SidebarSection
 */

/** @type {SidebarSection[]} */
export const SIDEBAR_SECTIONS = [
  {
    id: "home",
    label: "Home",
    route: "pivot://home",
    functional: true,
    group: "core",
    description: "Dashboard overview, signature greeting, and active terminal.",
    iconPaths: ["M3 10.5 12 3l9 7.5", "M5.5 9.5V20h13V9.5", "M9.5 20v-6h5v6"],
  },
  {
    id: "commands",
    label: "Commands",
    route: "pivot://commands",
    functional: true,
    group: "core",
    description: "Focused command terminal and local command index.",
    iconPaths: ["M4 5h16v14H4z", "M8 10l3 2.5L8 15", "M12.5 15H16"],
  },
  {
    id: "applications",
    label: "Applications",
    route: "pivot://applications",
    functional: false,
    group: "modules",
    description: "Windows application launcher (planned for a future phase).",
    iconPaths: ["M4 4h6v6H4z", "M14 4h6v6h-6z", "M4 14h6v6H4z", "M14 14h6v6h-6z"],
  },
  {
    id: "files",
    label: "Files",
    route: "pivot://files",
    functional: false,
    group: "modules",
    description: "Directory navigator and safe file operations (planned for a future phase).",
    iconPaths: ["M3 6h6l2 2h10v11H3z"],
  },
  {
    id: "workflows",
    label: "Workflows",
    route: "pivot://workflows",
    functional: false,
    group: "modules",
    description: "Repeatable multi-step local tasks and undo/redo (planned).",
    iconPaths: ["M4 7h6v5H4z", "M14 12h6v5h-6z", "M10 9.5h4v5"],
  },
  {
    id: "ai",
    label: "AI Assistant",
    route: "pivot://ai-assistant",
    functional: false,
    group: "modules",
    description: "Optional natural-language assistant layer (planned for a future phase).",
    iconPaths: ["M12 3l2.1 5.9L20 11l-5.9 2.1L12 19l-2.1-5.9L4 11l5.9-2.1z"],
  },
  {
    id: "history",
    label: "History",
    route: "pivot://history",
    functional: true,
    group: "utility",
    description: "In-memory commands submitted during the current session.",
    iconPaths: ["M12 4a8 8 0 1 1-6.9 4", "M5 4v4h4", "M12 8v4l3 2"],
  },
  {
    id: "bookmarks",
    label: "Bookmarks",
    route: "pivot://bookmarks",
    functional: false,
    group: "utility",
    description: "Saved quick-access paths and commands (planned for a future phase).",
    iconPaths: ["M6 4h12v16l-6-4-6 4z"],
  },
  {
    id: "notifications",
    label: "Notifications",
    route: "pivot://notifications",
    functional: true,
    group: "utility",
    description: "Session system notices, shortcut status, and settings alerts.",
    iconPaths: ["M6 16h12l-1.5-2.5V10a4.5 4.5 0 0 0-9 0v3.5z", "M10 18.5a2 2 0 0 0 4 0"],
  },
  {
    id: "settings",
    label: "Settings",
    route: "pivot://settings",
    functional: true,
    group: "utility",
    description: "Open theme, typography, background, window, animation, and greeting settings.",
    iconPaths: [
      "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
      "M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4",
    ],
  },
];

function createIcon(paths) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", "18");
  svg.setAttribute("height", "18");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.6");
  svg.setAttribute("stroke-linecap", "square");
  svg.setAttribute("stroke-linejoin", "miter");
  svg.setAttribute("aria-hidden", "true");

  for (const d of paths) {
    const p = document.createElementNS(SVG_NS, "path");
    p.setAttribute("d", d);
    svg.append(p);
  }
  return svg;
}

/**
 * Renders the vertical monochrome sidebar with thin group separators.
 * @param {HTMLElement} container
 * @param {(section: SidebarSection) => void} onSelect
 */
export function renderSidebar(container, onSelect) {
  container.replaceChildren();
  let lastGroup = null;

  for (const section of SIDEBAR_SECTIONS) {
    if (lastGroup && lastGroup !== section.group) {
      const sep = document.createElement("div");
      sep.className = "sidebar-sep";
      sep.setAttribute("role", "separator");
      container.append(sep);
    }
    lastGroup = section.group;

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "sidebar-btn";
    if (!section.functional) {
      btn.classList.add("is-planned");
    }
    btn.dataset.section = section.id;
    btn.setAttribute("aria-label", section.functional ? section.label : `${section.label} (Planned)`);
    btn.title = section.functional
      ? `${section.label}`
      : `${section.label} — Planned`;

    btn.append(createIcon(section.iconPaths));

    if (!section.functional) {
      const dot = document.createElement("span");
      dot.className = "sidebar-planned-dot";
      dot.setAttribute("aria-hidden", "true");
      btn.append(dot);
    }

    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      onSelect(section);
    });

    container.append(btn);
  }
}

/**
 * Highlights the active sidebar button.
 * @param {HTMLElement} container
 * @param {string} sectionId
 */
export function setActiveSidebarItem(container, sectionId) {
  for (const btn of container.querySelectorAll(".sidebar-btn")) {
    const isActive = btn.dataset.section === sectionId;
    btn.classList.toggle("active", isActive);
    btn.setAttribute("aria-current", isActive ? "page" : "false");
  }
}
