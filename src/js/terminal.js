/**
 * Manages terminal output rendering, scrolling, and input focus.
 */
export class TerminalView {
  /**
   * @param {{ outputEl: HTMLElement, inputEl: HTMLInputElement, historyCounterEl: HTMLElement }} elements
   */
  constructor({ outputEl, inputEl, historyCounterEl }) {
    this.outputEl = outputEl;
    this.inputEl = inputEl;
    this.historyCounterEl = historyCounterEl;
  }

  /**
   * Appends a user command or system response card to the scrollable output.
   * @param {"user" | "system"} role
   * @param {string} text
   * @param {{ isPlaceholder?: boolean, tagLabel?: string, actions?: Array<{ label: string, onClick: (buttons: HTMLButtonElement[]) => void | Promise<void> }> }} [options]
   */
  appendEntry(role, text, options = {}) {
    const entry = document.createElement("article");
    entry.className = `entry entry-${role}`;
    if (options.isPlaceholder) {
      entry.classList.add("entry-placeholder");
    }

    const header = document.createElement("div");
    header.className = "entry-header";

    const tag = document.createElement("span");
    tag.className = "entry-tag";
    tag.textContent =
      options.tagLabel ??
      (role === "user" ? "USER · COMMAND" : options.isPlaceholder ? "PIVOT · LOCAL" : "PIVOT · SYSTEM");

    const timestamp = document.createElement("span");
    timestamp.textContent = new Date().toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });

    header.append(tag, timestamp);

    const body = document.createElement("pre");
    body.className = "entry-body";
    body.textContent = role === "user" ? `~> ${text}` : text;

    entry.append(header, body);

    if (Array.isArray(options.actions) && options.actions.length > 0) {
      const actionBar = document.createElement("div");
      actionBar.className = "entry-actions";
      const buttons = [];
      for (const act of options.actions) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "entry-action-btn";
        btn.textContent = act.label;
        btn.addEventListener("click", async () => {
          await act.onClick(buttons);
        });
        buttons.push(btn);
        actionBar.append(btn);
      }
      entry.append(actionBar);
    }

    this.outputEl.appendChild(entry);
    this.outputEl.scrollTop = this.outputEl.scrollHeight;
  }

  clearOutput() {
    this.outputEl.replaceChildren();
  }

  focusInput() {
    this.inputEl.focus();
  }

  /**
   * @param {number} count
   */
  updateHistoryCount(count) {
    this.historyCounterEl.textContent = `${count} CMD`;
  }
}
