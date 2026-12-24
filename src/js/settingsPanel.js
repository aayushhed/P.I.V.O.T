import { listThemes, getTheme } from "./themes.js";
import { FONT_PRESETS } from "./settingsStore.js";
import { getAlternativeGreetings, getContextualSalutation, getStartupGreeting } from "./greeting.js";

const TABS = [
  { id: "appearance", label: "Appearance" },
  { id: "themes", label: "Themes" },
  { id: "background", label: "Background" },
  { id: "typography", label: "Typography" },
  { id: "window", label: "Window Effects" },
  { id: "animations", label: "Animations" },
  { id: "greetings", label: "Greetings" },
];

const MAX_UPLOAD_BYTES = 4 * 1024 * 1024;

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

/**
 * Clean, tabbed slide-over Settings drawer for PIVOT Phase 2.
 * All UI is constructed via DOM APIs (no inline style attributes or HTML injection).
 */
export class SettingsPanel {
  /**
   * @param {{ store: import("./settingsStore.js").SettingsStore, onClose?: () => void }} options
   */
  constructor({ store, onClose }) {
    this.store = store;
    this.onClose = onClose;
    this.activeTab = "appearance";
    this.isOpen = false;
    this.lastEffectNote = "Windows 11 DWM backdrop effects are optional. Lower Surface Opacity to see Mica/Acrylic/Blur behind the interface.";
    this.statusMessage = "";
    this.buildShell();
  }

  buildShell() {
    this.backdrop = el("div", "settings-backdrop");
    this.backdrop.addEventListener("click", () => this.close());

    this.drawer = el("aside", "settings-drawer");
    this.drawer.setAttribute("role", "dialog");
    this.drawer.setAttribute("aria-modal", "true");
    this.drawer.setAttribute("aria-label", "PIVOT Settings");

    // Header
    const header = el("div", "settings-header");
    const titleGroup = el("div", "settings-title-group");
    titleGroup.append(
      el("h2", "", "Personalisation"),
      el("p", "", "Instant preview · Saved locally as JSON")
    );
    const closeBtn = el("button", "icon-btn", "Close");
    closeBtn.type = "button";
    closeBtn.addEventListener("click", () => this.close());
    header.append(titleGroup, closeBtn);

    // Tabs
    this.tabsEl = el("nav", "settings-tabs");
    this.tabsEl.setAttribute("aria-label", "Settings sections");
    for (const tab of TABS) {
      const btn = el("button", "settings-tab", tab.label);
      btn.type = "button";
      btn.dataset.tab = tab.id;
      btn.addEventListener("click", () => {
        this.activeTab = tab.id;
        this.render();
      });
      this.tabsEl.append(btn);
    }

    // Scrollable Body
    this.bodyEl = el("div", "settings-body");

    // Footer
    const footer = el("div", "settings-footer");
    this.statusEl = el("span", "settings-status", "Local JSON storage");
    const resetBtn = el("button", "btn-danger", "Reset to Default");
    resetBtn.type = "button";
    resetBtn.addEventListener("click", async () => {
      await this.store.reset();
      const effectResult = await this.store.applyWindowEffect("none");
      this.lastEffectNote = effectResult.note;
      this.statusMessage = "Defaults restored";
      this.render();
    });
    footer.append(this.statusEl, resetBtn);

    this.drawer.append(header, this.tabsEl, this.bodyEl, footer);
    document.body.append(this.backdrop, this.drawer);
  }

  open(tabId) {
    if (tabId && TABS.some((t) => t.id === tabId)) {
      this.activeTab = tabId;
    }
    this.isOpen = true;
    this.backdrop.classList.add("open");
    this.drawer.classList.add("open");
    this.render();
  }

  close() {
    if (!this.isOpen) return;
    this.isOpen = false;
    this.backdrop.classList.remove("open");
    this.drawer.classList.remove("open");
    this.onClose?.();
  }

  toggle() {
    if (this.isOpen) {
      this.close();
    } else {
      this.open();
    }
  }

  render() {
    for (const btn of this.tabsEl.querySelectorAll(".settings-tab")) {
      btn.classList.toggle("active", btn.dataset.tab === this.activeTab);
    }

    this.bodyEl.replaceChildren();
    const s = this.store.settings;

    switch (this.activeTab) {
      case "appearance":
        this.renderAppearanceTab(s);
        break;
      case "themes":
        this.renderThemesTab(s);
        break;
      case "background":
        this.renderBackgroundTab(s);
        break;
      case "typography":
        this.renderTypographyTab(s);
        break;
      case "window":
        this.renderWindowTab(s);
        break;
      case "animations":
        this.renderAnimationsTab(s);
        break;
      case "greetings":
        this.renderGreetingsTab(s);
        break;
      default:
        this.renderAppearanceTab(s);
    }

    if (this.statusMessage) {
      this.statusEl.textContent = this.statusMessage;
      this.statusMessage = "";
    } else if (this.store.warning) {
      this.statusEl.textContent = "Recovered defaults (check log)";
    } else {
      this.statusEl.textContent = this.store.storagePath ? "Saved locally (settings.json)" : "Session preview mode";
    }
  }

  makeToggleRow(labelText, hintText, checked, onChange) {
    const row = el("div", "setting-row");
    const label = el("div", "setting-label");
    label.append(el("span", "", labelText));
    if (hintText) label.append(el("span", "setting-hint", hintText));

    const input = document.createElement("input");
    input.type = "checkbox";
    input.className = "toggle-input";
    input.checked = Boolean(checked);
    input.addEventListener("change", () => onChange(input.checked));

    row.append(label, input);
    return row;
  }

  makeRangeRow(labelText, value, min, max, step, unit, onInput) {
    const row = el("div", "setting-row stacked");
    const top = el("div", "setting-row");
    const label = el("span", "setting-label", labelText);
    const valSpan = el("span", "setting-value", `${value}${unit}`);
    top.append(label, valSpan);

    const input = document.createElement("input");
    input.type = "range";
    input.className = "setting-range";
    input.min = String(min);
    input.max = String(max);
    input.step = String(step);
    input.value = String(value);
    input.addEventListener("input", () => {
      valSpan.textContent = `${input.value}${unit}`;
      onInput(Number(input.value));
    });

    row.append(top, input);
    return row;
  }

  makeSelectRow(labelText, hintText, value, options, onChange) {
    const row = el("div", "setting-row stacked");
    const label = el("div", "setting-label");
    label.append(el("span", "", labelText));
    if (hintText) label.append(el("span", "setting-hint", hintText));

    const select = document.createElement("select");
    select.className = "setting-select";
    for (const opt of options) {
      const optionEl = document.createElement("option");
      optionEl.value = opt.value;
      optionEl.textContent = opt.label;
      if (String(opt.value) === String(value)) {
        optionEl.selected = true;
      }
      select.append(optionEl);
    }
    select.addEventListener("change", () => onChange(select.value));

    row.append(label, select);
    return row;
  }

  makeColorRow(labelText, value, onInput) {
    const row = el("div", "setting-row");
    const label = el("span", "setting-label", labelText);
    const controls = el("div", "setting-color-row");
    const hex = el("span", "setting-value", value.toUpperCase());
    const input = document.createElement("input");
    input.type = "color";
    input.className = "setting-color";
    input.value = value;
    input.addEventListener("input", () => {
      hex.textContent = input.value.toUpperCase();
      onInput(input.value);
    });
    controls.append(hex, input);
    row.append(label, controls);
    return row;
  }

  renderAppearanceTab(s) {
    const currentTheme = getTheme(s.theme);
    this.bodyEl.append(el("h3", "setting-section-title", "Quick Overview"));

    const summary = el("div", "setting-group");
    const themeRow = el("div", "setting-row");
    const meta = el("div", "setting-label");
    meta.append(
      el("span", "", `Active Theme: ${currentTheme.name}`),
      el("span", "setting-hint", currentTheme.description)
    );
    const changeBtn = el("button", "btn-secondary", "Change");
    changeBtn.type = "button";
    changeBtn.addEventListener("click", () => {
      this.activeTab = "themes";
      this.render();
    });
    themeRow.append(meta, changeBtn);
    summary.append(
      themeRow,
      this.makeToggleRow("Neon accent border", "Subtle glowing border & focus outline", s.window.neonBorder, (v) => {
        this.store.update((d) => { d.window.neonBorder = v; }, "window");
      }),
      this.makeToggleRow("Rounded inner frame", "Rounds the PIVOT workspace shell edges", s.window.roundedCorners, (v) => {
        this.store.update((d) => { d.window.roundedCorners = v; }, "window");
      }),
      this.makeToggleRow("Animations", "Respects Windows reduced-motion setting", s.animations.enabled, (v) => {
        this.store.update((d) => { d.animations.enabled = v; }, "animations");
      })
    );
    this.bodyEl.append(summary);

    const note = el("div", "setting-note");
    note.append(
      el("strong", "", "Phase 2 Scope: "),
      document.createTextNode("Use the tabs above to customise themes, background, typography, Windows 11 backdrop effects, animations, and greetings. All settings apply live and persist locally.")
    );
    this.bodyEl.append(note);
  }

  renderThemesTab(s) {
    this.bodyEl.append(el("h3", "setting-section-title", "Select Theme"));
    const grid = el("div", "theme-grid");

    for (const theme of listThemes()) {
      const card = el("button", "theme-card");
      card.type = "button";
      if (theme.id === s.theme) card.classList.add("active");

      const swatches = el("div", "theme-swatches");
      for (const color of theme.swatch) {
        const dot = el("span", "theme-swatch-dot");
        dot.style.setProperty("background-color", color);
        swatches.append(dot);
      }

      const meta = el("div", "theme-card-meta");
      meta.append(el("span", "theme-card-name", theme.name));
      meta.append(el("span", "theme-card-desc", theme.description));

      card.append(swatches, meta);
      if (theme.id === s.theme) {
        card.append(el("span", "theme-active-badge", "ACTIVE"));
      }

      card.addEventListener("click", () => {
        this.store.update((d) => {
          d.theme = theme.id;
          d.background.mode = "solid";
          d.background.solidColor = theme.defaults.solidColor;
          d.background.gradientStart = theme.defaults.gradientStart;
          d.background.gradientEnd = theme.defaults.gradientEnd;
        }, "theme");
        this.render();
      });
      grid.append(card);
    }

    this.bodyEl.append(grid);
    const note = el("div", "setting-note");
    note.append(
      el("strong", "", "Extensible Registry: "),
      document.createTextNode("Theme tokens are stored in src/js/themes.js, ready for custom user themes in a future release.")
    );
    this.bodyEl.append(note);
  }

  renderBackgroundTab(s) {
    this.bodyEl.append(el("h3", "setting-section-title", "Background Mode"));
    const group = el("div", "setting-group");

    group.append(
      this.makeSelectRow(
        "Style",
        "Choose a solid colour, gradient, or local custom image.",
        s.background.mode,
        [
          { value: "gradient", label: "Gradient" },
          { value: "solid", label: "Solid Colour" },
          { value: "image", label: "Custom Image (local)" },
        ],
        (value) => {
          this.store.update((d) => { d.background.mode = value; }, "background");
          this.render();
        }
      )
    );

    if (s.background.mode === "solid") {
      group.append(
        this.makeColorRow("Solid colour", s.background.solidColor, (v) => {
          this.store.update((d) => { d.background.solidColor = v; }, "background");
        })
      );
    } else if (s.background.mode === "gradient") {
      group.append(
        this.makeColorRow("Gradient start", s.background.gradientStart, (v) => {
          this.store.update((d) => { d.background.gradientStart = v; }, "background");
        }),
        this.makeColorRow("Gradient end", s.background.gradientEnd, (v) => {
          this.store.update((d) => { d.background.gradientEnd = v; }, "background");
        }),
        this.makeRangeRow("Gradient angle", s.background.gradientAngle, 0, 355, 5, "°", (v) => {
          this.store.update((d) => { d.background.gradientAngle = v; }, "background");
        })
      );
    } else {
      const btnRow = el("div", "setting-btn-row");
      const fileInput = document.createElement("input");
      fileInput.type = "file";
      fileInput.accept = "image/png,image/jpeg,image/webp,image/gif";
      fileInput.className = "file-input-hidden";

      const pickBtn = el("button", "btn-secondary", s.background.hasCustomImage ? "Replace Image" : "Choose Image…");
      pickBtn.type = "button";
      pickBtn.addEventListener("click", () => fileInput.click());

      fileInput.addEventListener("change", () => {
        const file = fileInput.files?.[0];
        if (!file) return;
        if (file.size > MAX_UPLOAD_BYTES) {
          this.statusMessage = "Image exceeds 4 MB limit";
          this.render();
          return;
        }
        const reader = new FileReader();
        reader.onload = async () => {
          try {
            await this.store.setBackgroundImage(String(reader.result));
            this.statusMessage = "Background image saved";
          } catch (err) {
            this.statusMessage = String(err);
          }
          this.render();
        };
        reader.readAsDataURL(file);
      });

      btnRow.append(pickBtn, fileInput);
      if (s.background.hasCustomImage) {
        const removeBtn = el("button", "btn-danger", "Remove Image");
        removeBtn.type = "button";
        removeBtn.addEventListener("click", async () => {
          await this.store.clearBackgroundImage();
          this.statusMessage = "Background image removed";
          this.render();
        });
        btnRow.append(removeBtn);
      }

      const hint = el(
        "span",
        "setting-hint",
        s.background.hasCustomImage
          ? "Custom local image active (stored separately from settings.json)."
          : "Supports PNG, JPEG, WebP, or GIF up to 4 MB. Stored locally only."
      );
      group.append(btnRow, hint);
    }

    group.append(
      this.makeRangeRow("Background intensity", s.background.intensity, 0, 100, 1, "%", (v) => {
        this.store.update((d) => { d.background.intensity = v; }, "background");
      }),
      this.makeToggleRow(
        "Subtle ambient motion",
        "Slow CSS drift & glow pulse (no heavy GPU loop)",
        s.background.animated,
        (v) => {
          this.store.update((d) => { d.background.animated = v; }, "background");
        }
      )
    );

    this.bodyEl.append(group);
  }

  renderTypographyTab(s) {
    this.bodyEl.append(el("h3", "setting-section-title", "Fonts & Metrics"));
    const group = el("div", "setting-group");

    group.append(
      this.makeSelectRow("UI font family", "Headers, controls, and labels", s.typography.uiFont, FONT_PRESETS.ui, (v) => {
        this.store.update((d) => { d.typography.uiFont = v; }, "typography");
      }),
      this.makeSelectRow("Terminal font", "Prompt, input, and output text", s.typography.terminalFont, FONT_PRESETS.terminal, (v) => {
        this.store.update((d) => { d.typography.terminalFont = v; }, "typography");
      }),
      this.makeSelectRow("Greeting font", "Main startup greeting headline", s.typography.greetingFont, FONT_PRESETS.greeting, (v) => {
        this.store.update((d) => { d.typography.greetingFont = v; }, "typography");
      }),
      this.makeRangeRow("Base font size", s.typography.fontSize, 12, 18, 1, "px", (v) => {
        this.store.update((d) => { d.typography.fontSize = v; }, "typography");
      }),
      this.makeSelectRow(
        "Font weight",
        "Applies to UI and terminal copy",
        String(s.typography.fontWeight),
        [
          { value: "400", label: "400 — Regular" },
          { value: "500", label: "500 — Medium" },
          { value: "600", label: "600 — SemiBold" },
          { value: "700", label: "700 — Bold" },
        ],
        (v) => {
          this.store.update((d) => { d.typography.fontWeight = Number(v); }, "typography");
        }
      )
    );

    this.bodyEl.append(group);
  }

  renderWindowTab(s) {
    this.bodyEl.append(el("h3", "setting-section-title", "Native Window Effects"));
    const group = el("div", "setting-group");

    group.append(
      this.makeSelectRow(
        "Windows 11 backdrop",
        "Uses real Tauri 2 / DWM window-vibrancy APIs.",
        s.window.effect,
        [
          { value: "none", label: "None (Opaque surface)" },
          { value: "mica-dark", label: "Mica Dark (Windows 11)" },
          { value: "acrylic", label: "Acrylic Blur" },
          { value: "blur", label: "DWM Blur Behind" },
        ],
        async (effect) => {
          this.store.update((d) => {
            d.window.effect = effect;
            if (effect !== "none" && d.window.surfaceOpacity > 90) {
              d.window.surfaceOpacity = 78;
            } else if (effect === "none" && d.window.surfaceOpacity < 95) {
              d.window.surfaceOpacity = 100;
            }
          }, "window");
          const result = await this.store.applyWindowEffect(effect);
          this.lastEffectNote = result.note;
          this.render();
        }
      ),
      this.makeRangeRow("Surface opacity", s.window.surfaceOpacity, 45, 100, 1, "%", (v) => {
        this.store.update((d) => { d.window.surfaceOpacity = v; }, "window");
      }),
      this.makeToggleRow("Rounded inner corners", "Rounds the inner PIVOT workspace frame", s.window.roundedCorners, (v) => {
        this.store.update((d) => { d.window.roundedCorners = v; }, "window");
      }),
      this.makeToggleRow("Neon accent border", "Subtle luminous border & active focus ring", s.window.neonBorder, (v) => {
        this.store.update((d) => { d.window.neonBorder = v; }, "window");
      }),
      this.makeToggleRow("Inner elevation shadow", "Depth highlight inside the command frame", s.window.windowShadow, (v) => {
        this.store.update((d) => { d.window.windowShadow = v; }, "window");
      })
    );

    this.bodyEl.append(group);

    const statusNote = el("div", "setting-note");
    statusNote.append(el("strong", "", "Effect Status: "), document.createTextNode(this.lastEffectNote));
    this.bodyEl.append(statusNote);

    const limitNote = el("div", "setting-note");
    limitNote.append(
      el("strong", "", "Windows 11 Technical Limitations: "),
      document.createTextNode(
        "Decorated windows always keep native DWM outer rounded corners and outer shadows (Tauri's set_shadow(false) has no effect on decorated windows). Tabbed backdrop is omitted because Tauri 2.13.1's Windows clear_effects() does not clear it. Blur/Acrylic tint colours are ignored on Windows 11."
      )
    );
    this.bodyEl.append(limitNote);
  }

  renderAnimationsTab(s) {
    this.bodyEl.append(el("h3", "setting-section-title", "Motion & Transitions"));
    const group = el("div", "setting-group");

    group.append(
      this.makeToggleRow("Enable animations", "Entrance, greeting, command, and hover transitions", s.animations.enabled, (v) => {
        this.store.update((d) => { d.animations.enabled = v; }, "animations");
      }),
      this.makeSelectRow(
        "Animation intensity",
        "Controls motion depth for startup and terminal entries",
        s.animations.level,
        [
          { value: "none", label: "None" },
          { value: "subtle", label: "Subtle (Recommended)" },
          { value: "standard", label: "Standard" },
        ],
        (v) => {
          this.store.update((d) => { d.animations.level = v; }, "animations");
        }
      )
    );

    this.bodyEl.append(group);

    const reducedMotion = window.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches;
    const note = el("div", "setting-note");
    note.append(
      el("strong", "", "Reduced Motion: "),
      document.createTextNode(
        reducedMotion
          ? "Windows reduced-motion preference is currently ON — animations are automatically minimized."
          : "PIVOT automatically respects Windows reduced-motion settings when enabled in OS Accessibility."
      )
    );
    this.bodyEl.append(note);
  }

  renderGreetingsTab(s) {
    this.bodyEl.append(el("h3", "setting-section-title", "Greeting Personalisation"));
    const group = el("div", "setting-group");

    const nameRow = el("div", "setting-row stacked");
    const nameLabel = el("div", "setting-label");
    nameLabel.append(el("span", "", "Display name"), el("span", "setting-hint", "Used in startup and time-based greetings (local only)."));
    const nameInput = document.createElement("input");
    nameInput.type = "text";
    nameInput.className = "setting-text";
    nameInput.maxLength = 40;
    nameInput.value = s.greetings.displayName;
    nameInput.placeholder = "Aayushhed";

    const previewBox = el("div", "greeting-preview-box");
    const previewSalutation = el("p", "greeting-preview-salutation");
    const previewMain = el("p", "greeting-preview-main");
    previewBox.append(previewSalutation, previewMain);

    const refreshPreview = () => {
      const cfg = this.store.settings.greetings;
      previewSalutation.textContent = getContextualSalutation(
        cfg.alternativeEnabled && cfg.alternativeFrequency >= 50 ? 0.1 : 0.99,
        cfg
      );
      previewMain.textContent = getStartupGreeting(cfg);
    };
    refreshPreview();

    nameInput.addEventListener("input", () => {
      this.store.update((d) => { d.greetings.displayName = nameInput.value || "Aayushhed"; }, "greetings");
      refreshPreview();
    });
    nameRow.append(nameLabel, nameInput);

    group.append(
      nameRow,
      this.makeSelectRow(
        "Greeting style",
        "Preserves default Phase 1 greeting unless changed.",
        s.greetings.style,
        [
          { value: "default", label: "Default (\"Hello ..., what can I do for you today?\")" },
          { value: "minimal", label: "Minimal (\"Ready, ...\")" },
          { value: "friendly", label: "Friendly" },
          { value: "formal", label: "Formal" },
        ],
        (v) => {
          this.store.update((d) => { d.greetings.style = v; }, "greetings");
          refreshPreview();
        }
      ),
      this.makeToggleRow("Time-based greetings", "Morning, afternoon, evening, and night", s.greetings.timeBased, (v) => {
        this.store.update((d) => { d.greetings.timeBased = v; }, "greetings");
        refreshPreview();
      }),
      this.makeToggleRow(
        "Alternative greetings",
        `Includes ${getAlternativeGreetings().join(", ")}`,
        s.greetings.alternativeEnabled,
        (v) => {
          this.store.update((d) => { d.greetings.alternativeEnabled = v; }, "greetings");
          refreshPreview();
        }
      ),
      this.makeRangeRow("Alternative frequency", s.greetings.alternativeFrequency, 0, 100, 1, "%", (v) => {
        this.store.update((d) => { d.greetings.alternativeFrequency = v; }, "greetings");
        refreshPreview();
      })
    );

    this.bodyEl.append(group, el("h3", "setting-section-title", "Live Preview"), previewBox);
  }
}
