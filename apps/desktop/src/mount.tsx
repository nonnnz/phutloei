import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";

export function mount(node: ReactNode) {
  const root = document.getElementById("root");
  if (root) createRoot(root).render(<StrictMode>{node}</StrictMode>);
}
