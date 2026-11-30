import { useEffect, useState } from "react";
import { Desktop } from "./os/Desktop";
import { Ico } from "./os/Icons";
import { OSProvider } from "./os/store";
import { Showcase } from "./site/Showcase";

const useRoute = () => {
  const [r, setR] = useState(() => (location.hash.startsWith("#/workspace") ? "workspace" : "site"));
  useEffect(() => {
    const h = () => setR(location.hash.startsWith("#/workspace") ? "workspace" : "site");
    window.addEventListener("hashchange", h);
    return () => window.removeEventListener("hashchange", h);
  }, []);
  return r;
};

export default function App() {
  const route = useRoute();
  useEffect(() => {
    document.title = route === "workspace" ? "Whirlpool Workspace · live shell preview" : "Whirlpool · The taskbar, rebuilt as a dock";
  }, [route]);
  if (route === "workspace")
    return (
      <OSProvider>
        <div className="fixed inset-0">
          <Desktop primary />
          <a href="#/" className="glass-flyout absolute left-3 top-3 z-[100] flex h-9 items-center gap-1.5 rounded-full pl-2.5 pr-3.5 text-[12.5px] font-medium text-white/90 hover:text-white">
            <Ico n="chevL" size={15} sw={2.2} /> Whirlpool site
          </a>
        </div>
      </OSProvider>
    );
  return <Showcase />;
}
