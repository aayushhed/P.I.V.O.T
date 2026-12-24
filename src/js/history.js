/**
 * In-memory session command history with Up/Down cursor navigation.
 * No persistent storage is used in Phase 1.
 */
export class CommandHistory {
  constructor() {
    /** @type {string[]} */
    this.items = [];
    this.cursor = 0;
  }

  /**
   * Records a submitted command and resets the navigation cursor to the end.
   * @param {string} command
   */
  push(command) {
    const trimmed = command.trim();
    if (!trimmed) {
      return;
    }

    if (this.items[this.items.length - 1] !== trimmed) {
      this.items.push(trimmed);
    }
    this.cursor = this.items.length;
  }

  /**
   * Moves backward in history (Up arrow).
   * @returns {string | null}
   */
  previous() {
    if (this.items.length === 0) {
      return null;
    }
    if (this.cursor > 0) {
      this.cursor -= 1;
    }
    return this.items[this.cursor] ?? "";
  }

  /**
   * Moves forward in history (Down arrow), returning "" past the newest entry.
   * @returns {string | null}
   */
  next() {
    if (this.items.length === 0) {
      return null;
    }
    if (this.cursor < this.items.length) {
      this.cursor += 1;
    }
    return this.cursor >= this.items.length ? "" : (this.items[this.cursor] ?? "");
  }

  resetCursor() {
    this.cursor = this.items.length;
  }

  /**
   * @returns {number}
   */
  count() {
    return this.items.length;
  }

  /**
   * @returns {string[]}
   */
  list() {
    return [...this.items];
  }
}
