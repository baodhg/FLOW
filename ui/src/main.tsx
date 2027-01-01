import { createRoot } from "react-dom/client";
import { App } from "./App";
import { WindowBoundary } from "./screens/RenderBoundary";
import "./kit/fonts.css";
import "./kit/tokens.css";
import "./kit/kit.css";
import "./app.css";
import "./screens/settings.css";
import "./screens/mcp-settings.css";
import "./screens/status-bar.css";
import "./screens/review.css";
import "./screens/workspace.css";
import "./screens/quick-open.css";
import "./screens/agent-usage.css";
import "./screens/activity.css";
import "./screens/history.css";
import "./screens/ask.css";
import "./screens/resource-panel.css";
import "./screens/render-failure.css";

createRoot(document.getElementById("root")!).render(
  <WindowBoundary theme={null}>
    <App />
  </WindowBoundary>,
);
