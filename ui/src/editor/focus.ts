/** Window event asking the editor to take keyboard focus. */
export const FOCUS_EDITOR_EVENT = "querymoon:focus-editor";

/** Moves keyboard focus to the editor (e.g. after opening a file from the tree). */
export function focusEditor() {
  window.dispatchEvent(new Event(FOCUS_EDITOR_EVENT));
}
