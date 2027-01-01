import { createRoot } from "react-dom/client";
import "./kit/fonts.css";
import "./kit/tokens.css";
import "./kit/kit.css";
import "./screens/resource-panel.css";
import "./screens/render-failure.css";
import { WindowBoundary } from "./screens/RenderBoundary";
import { ResourcePanel } from "./screens/ResourcePanel";
import { showLanguage, t } from "./language";

showLanguage(new URLSearchParams(location.search).get("language"));
document.title = `FLOW · ${t("resources")}`;

createRoot(document.getElementById("root")!).render(
  <WindowBoundary theme={new URLSearchParams(location.search).get("theme")}>
    <ResourcePanel />
  </WindowBoundary>,
);
