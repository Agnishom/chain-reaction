// The UI's line icons: a name each, and its outline. Icon.svelte draws them.

/** The icons of the UI. */
export type IconName =
  | "home"
  | "newGame"
  | "replay"
  | "undo"
  | "skip"
  | "crown"
  | "brokenCrown"
  | "skipped"
  | "endless"
  | "minus"
  | "plus"
  | "online"
  | "here"
  | "you"
  | "computer"
  | "remote"
  | "disconnected"
  | "open"
  | "copy"
  | "copied"
  | "qr"
  | "share"
  | "invite"
  | "dismiss"
  | "warning"
  | "out"
  | "shuffle"
  | "info"
  | "explode"
  | "tree"
  | "zoom"
  | "chevron"
  | "analyse"
  | "best"
  | "first"
  | "previous"
  | "next"
  | "last"
  | "update";

/** The outline of an icon, as an SVG path in a 24 × 24 box. */
export function iconPath(name: IconName): string {
  switch (name) {
    case "home":
      return "M3 11l9-8 9 8M5 9.5V20h5v-6h4v6h5V9.5";
    case "newGame":
      return "M20 12a8 8 0 1 1-2.6-5.9L20 8.5M20 3.5v5h-5";
    case "replay":
      return "M4 12a8 8 0 1 0 2.6-5.9L4 8.5M4 3.5v5h5M10 9l5 3-5 3z";
    case "undo":
      return "M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11";
    case "skip":
      return "M5 5l10 7-10 7zM19 5v14";
    case "crown":
      return "M3 8l4.5 4L12 5l4.5 7L21 8l-2 10H5z";
    case "brokenCrown":
      return "M3 8l4.5 4L12 5l4.5 7L21 8l-2 10H5zM12.5 8l-2 4 2.5 2-2 4";
    case "skipped":
      return "M3 17a9 8 0 0 1 16-5M19 6v6h-6";
    case "endless":
      return "M12 12c-2-2.7-4-4-6-4a4 4 0 0 0 0 8c2 0 4-1.3 6-4zm0 0c2 2.7 4 4 6 4a4 4 0 0 0 0-8c-2 0-4 1.3-6 4z";
    case "minus":
      return "M5 12h14";
    case "plus":
      return "M12 5v14M5 12h14";
    case "online":
      return "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M3.5 9h17M3.5 15h17M12 3c-3 3.5-3 14.5 0 18M12 3c3 3.5 3 14.5 0 18";
    case "here":
      return "M3 5h18v11H3zM8 20h8M12 16v4";
    case "you":
      return "M12 4a4 4 0 1 0 0 8 4 4 0 1 0 0-8M4.5 20.5a7.5 7.5 0 0 1 15 0";
    case "computer":
      return "M7 7h10v10H7zM10 10h4v4h-4zM9.5 3v4M14.5 3v4M9.5 17v4M14.5 17v4M3 9.5h4M3 14.5h4M17 9.5h4M17 14.5h4";
    case "remote":
      return "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1";
    case "disconnected":
      return "M9.5 6.5l1-1a4 4 0 0 1 5.7 5.7l-1 1M14.5 17.5l-1 1a4 4 0 0 1-5.7-5.7l1-1M4 4l16 16";
    case "open":
      return "M6 3h12M6 21h12M7 3v2a5 5 0 0 0 10 0V3M7 21v-2a5 5 0 0 1 10 0v2";
    case "copy":
      return "M9 9h11v11H9zM5 15H4V4h11v1";
    case "copied":
      return "M5 12l5 5L20 7";
    case "qr":
      return "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h3v3h-3zM20 14v3M14 20h3M20 20v.5";
    case "share":
      return "M18 2.5a3 3 0 1 0 0 6 3 3 0 1 0 0-6M6 9a3 3 0 1 0 0 6 3 3 0 1 0 0-6M18 15.5a3 3 0 1 0 0 6 3 3 0 1 0 0-6M8.6 10.5l6.8-4M8.6 13.5l6.8 4";
    case "invite":
      return "M9 4a4 4 0 1 0 0 8 4 4 0 1 0 0-8M1.5 20.5a7.5 7.5 0 0 1 15 0M19 8v6M16 11h6";
    case "dismiss":
      return "M6 6l12 12M18 6L6 18";
    case "warning":
      return "M12 3l10 18H2zM12 10v5M12 18v.5";
    case "out":
      return "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M5.6 5.6l12.8 12.8";
    case "shuffle":
      return "M3 7h3c5 0 7 10 12 10h3M3 17h3c5 0 7-10 12-10h3M18 4l3 3-3 3M18 14l3 3-3 3";
    case "info":
      return "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M12 11v6M12 7.5v.5";
    case "explode":
      return "M12 2l1.9 5.4 5.2-2.5-2.5 5.2L22 12l-5.4 1.9 2.5 5.2-5.2-2.5L12 22l-1.9-5.4-5.2 2.5 2.5-5.2L2 12l5.4-1.9-2.5-5.2 5.2 2.5z";
    case "tree":
      return "M9.5 3h5v4h-5zM12 7v4M5.5 11h13M5.5 11v3M18.5 11v3M3 14h5v4H3zM16 14h5v4h-5zM12 11v6M10 17h4v4h-4z";
    case "analyse":
      return "M10.5 3a7.5 7.5 0 1 0 0 15 7.5 7.5 0 1 0 0-15M16 16l5 5M6.5 12.5l2.5-3 2 2 3-4";
    case "best":
      return "M5 12.5l4.5 4.5L19 7.5";
    case "first":
      return "M6 5v14M18 5l-8 7 8 7";
    case "previous":
      return "M15 5l-7 7 7 7";
    case "next":
      return "M9 5l7 7-7 7";
    case "last":
      return "M18 5v14M6 5l8 7-8 7";
    case "update":
      // An arrow up in a circle: a newer version, not a download.
      return "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M12 16V8M8.5 11.5L12 8l3.5 3.5";
    case "zoom":
      return "M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 1 0 0-13M15.5 15.5L20 20M10.5 8v5M8 10.5h5";
    case "chevron":
      return "M9 6l6 6-6 6";
  }
}
