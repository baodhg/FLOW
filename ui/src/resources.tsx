import { createRoot } from "react-dom/client";
import "./kit/fonts.css";
import "./kit/tokens.css";
import "./kit/kit.css";
import "./screens/resource-panel.css";
import { ResourcePanel } from "./screens/ResourcePanel";

createRoot(document.getElementById("root")!).render(<ResourcePanel />);
