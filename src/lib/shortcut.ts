type KeyPress = Pick<
  KeyboardEvent,
  "ctrlKey" | "altKey" | "shiftKey" | "metaKey" | "key" | "keyCode"
>;

const MODIFIER_KEYS = ["Control", "Alt", "AltGraph", "Shift", "Meta"];

export const isModifier = (event: KeyPress) => MODIFIER_KEYS.includes(event.key);

/**
 * Name der Taste, wie ihn das Backend versteht. `keyCode` ist der virtuelle Tastencode,
 * mit dem auch Windows Kürzel registriert. `code` wäre bei Y und Z auf deutschen
 * Tastaturen vertauscht.
 */
export function keyName({ keyCode }: KeyPress): string | null {
  if ((keyCode >= 48 && keyCode <= 57) || (keyCode >= 65 && keyCode <= 90)) {
    return String.fromCharCode(keyCode);
  }
  if (keyCode >= 96 && keyCode <= 105) return `Numpad${keyCode - 96}`;
  if (keyCode >= 112 && keyCode <= 135) return `F${keyCode - 111}`;
  return null;
}

export const modifierNames = (event: KeyPress) =>
  [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift"].filter(
    (name): name is string => Boolean(name),
  );

/** AltGr entspricht Ctrl+Alt: Liefert das Zeichen, das ein solches Kürzel blockieren würde. */
export function blockedCharacter(event: KeyPress): string | null {
  if (!event.ctrlKey || !event.altKey || event.key.length !== 1) return null;
  return /^[a-z0-9]$/i.test(event.key) ? null : event.key;
}
