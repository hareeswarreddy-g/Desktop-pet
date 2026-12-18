import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { DashboardApp } from "./dashboard/DashboardApp";
import "./styles.css";

const params = new URLSearchParams(window.location.search);
const mode = params.get("mode") || "pet";
const instanceId = params.get("id") || "pet-main";

if (mode === "dashboard") {
  document.documentElement.classList.add("is-dashboard");
}

class RootErrorBoundary extends React.Component<
  { children: React.ReactNode },
  { error: string | null }
> {
  constructor(props: { children: React.ReactNode }) {
    super(props);
    this.state = { error: null };
  }

  static getDerivedStateFromError(err: unknown) {
    return { error: String(err) };
  }

  render() {
    if (this.state.error) {
      return (
        <div
          style={{
            background: "#040405",
            color: "#ff9ca8",
            height: "100vh",
            padding: 24,
            fontFamily: "Segoe UI, system-ui, sans-serif",
          }}
        >
          <strong>UI Render Error:</strong>
          <pre style={{ whiteSpace: "pre-wrap", marginTop: 10 }}>{this.state.error}</pre>
        </div>
      );
    }
    return this.props.children;
  }
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <RootErrorBoundary>
      {mode === "dashboard" ? <DashboardApp /> : <App instanceId={instanceId} />}
    </RootErrorBoundary>
  </React.StrictMode>
);
