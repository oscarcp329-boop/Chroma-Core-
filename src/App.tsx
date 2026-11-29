import { AppProvider, useApp } from "./lib/store";
import { Sidebar } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { Toasts } from "./components/Toasts";
import { Dashboard } from "./pages/Dashboard";
import { Devices } from "./pages/Devices";
import { Lighting } from "./pages/Lighting";
import { Profiles } from "./pages/Profiles";
import { Monitor } from "./pages/Monitor";
import { Audio } from "./pages/Audio";
import { Plugins } from "./pages/Plugins";
import { Settings } from "./pages/Settings";

function Shell() {
  const { page } = useApp();
  const P = { dashboard: Dashboard, devices: Devices, lighting: Lighting, profiles: Profiles, monitor: Monitor, audio: Audio, plugins: Plugins, settings: Settings }[page];
  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main key={page} className="min-w-0 flex-1 overflow-y-auto px-8 py-7">
          <P />
        </main>
      </div>
      <Toasts />
    </div>
  );
}

export default function App() {
  return (
    <AppProvider>
      <Shell />
    </AppProvider>
  );
}
