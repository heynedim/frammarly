import { createRoot } from "react-dom/client";
import App from "./App";
import "@fontsource/edu-vic-wa-nt-hand/600.css";

// On the Mac the panel hangs below the menu bar instead of standing on the taskbar.
if (navigator.userAgent.includes("Mac")) document.documentElement.classList.add("mac");
import "./styles.css";

createRoot(document.getElementById("root")!).render(<App />);
