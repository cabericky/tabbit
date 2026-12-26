import React from "react";
import ReactDOM from "react-dom/client";
import { CompanionApp } from "./CompanionApp";
import "./companion.css";

ReactDOM.createRoot(
  document.getElementById("companion-root") as HTMLElement
).render(
  <React.StrictMode>
    <CompanionApp />
  </React.StrictMode>
);
