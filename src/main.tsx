import ReactDOM from "react-dom/client";
import { Workspace } from "./whisperbuddy/Workspace";
import { I18nProvider } from "./whisperbuddy/i18n";
import "./whisperbuddy/workspace.css";

ReactDOM.createRoot(document.getElementById("root")!).render(<I18nProvider><Workspace /></I18nProvider>);
