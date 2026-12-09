import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { DrawGameApp } from "./DrawGameApp";
import "../styles/tokens.css";
import "../styles/aero.css";
import "../styles/draw.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <DrawGameApp />
  </StrictMode>
);
