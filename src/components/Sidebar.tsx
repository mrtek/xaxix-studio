import React, { useState, useEffect } from "react";
import {
  Image as ImageIcon,
  Video as VideoIcon,
  Clapperboard,
  Bot,
  FolderHeart,
  Users,
  Sliders,
  Settings,
  Cpu,
  MonitorCheck,
  PanelLeftClose,
  PanelLeftOpen,
  Heart,
} from "lucide-react";
import { AppView, MainSection } from "../types/prompt";
import { SystemSpecs } from "../types/hardware";
import { getAppDisplayVersion, UpdateCheckResult } from "../utils/tauri";
import { useI18n } from "../i18n";
import {
  LAYOUT_STORAGE_KEYS,
  readStoredSize,
  startDragResize,
  writeStoredSize,
} from "../utils/layoutStorage";

export type SidebarNavId = "images" | "videos" | "director" | "assistant" | "gallery" | "characters" | "loras" | "settings";

interface SidebarProps {
  currentView: AppView;
  onViewChange: (view: AppView) => void;
  activeNav: SidebarNavId;
  onNavChange: (nav: SidebarNavId) => void;
  specs: SystemSpecs | null;
  isGenerationBusy?: boolean;
  onOpenSupport: () => void;
  availableUpdate?: UpdateCheckResult | null;
  onOpenUpdateModal?: () => void;
}

import pkg from "../../package.json";
const FALLBACK_APP_VERSION = `v${pkg.version.replace("-", "_")}`;

export const Sidebar: React.FC<SidebarProps> = ({
  currentView,
  onViewChange,
  activeNav,
  onNavChange,
  specs: _specs,
  isGenerationBusy = false,
  onOpenSupport,
  availableUpdate = null,
  onOpenUpdateModal,
}) => {
  const { lang, setLang, t } = useI18n();
  const [appVersion, setAppVersion] = useState<string>(FALLBACK_APP_VERSION);
  const [isCollapsed, setIsCollapsed] = useState<boolean>(() => {
    try {
      return localStorage.getItem("xaxix_sidebar_collapsed") === "1";
    } catch {
      return false;
    }
  });

  useEffect(() => {
    try {
      localStorage.setItem("xaxix_sidebar_collapsed", isCollapsed ? "1" : "0");
    } catch {
      // ignore storage errors
    }
  }, [isCollapsed]);
  const [sidebarWidth, setSidebarWidth] = useState<number>(() =>
    readStoredSize(LAYOUT_STORAGE_KEYS.sidebarWidth, 224, 160, 360)
  );

  const shortVersion = React.useMemo(() => {
    const m = appVersion.match(/v?(\d+\.\d+\.\d+)/i);
    return m ? `v${m[1]}` : appVersion;
  }, [appVersion]);

  useEffect(() => {
    getAppDisplayVersion().then(setAppVersion);
  }, []);
  const navItems: { id: SidebarNavId; label: string; icon: React.ElementType; section?: MainSection }[] = [
    { id: "images", label: t("shell.sidebar.images"), icon: ImageIcon, section: "images" },
    { id: "videos", label: t("shell.sidebar.videos"), icon: VideoIcon, section: "videos" },
    { id: "director", label: t("shell.sidebar.director"), icon: Clapperboard, section: "videos" },
    { id: "assistant", label: t("shell.sidebar.assistant"), icon: Bot },
    { id: "gallery", label: t("shell.sidebar.gallery"), icon: FolderHeart },
    { id: "characters", label: t("shell.sidebar.characters"), icon: Users },
    { id: "loras", label: t("shell.sidebar.loras"), icon: Sliders },
    { id: "settings", label: t("shell.sidebar.settings"), icon: Settings },
  ];

  const effectiveWidth = isCollapsed ? 60 : sidebarWidth;

  return (
    <aside
      style={{ width: `${effectiveWidth}px` }}
      className="relative bg-brand-card border-r border-brand-border flex flex-col justify-between shrink-0 select-none transition-[width] duration-200"
    >
      {!isCollapsed && (
        <div
          onMouseDown={(e) => {
            e.preventDefault();
            startDragResize({
              axis: "x",
              initialSize: sidebarWidth,
              min: 160,
              max: 360,
              startClientPos: e.clientX,
              onResize: setSidebarWidth,
              onCommit: (val) => writeStoredSize(LAYOUT_STORAGE_KEYS.sidebarWidth, val),
            });
          }}
          title={t("shell.sidebar.resizeTitle")}
          className="absolute top-0 right-0 w-1.5 h-full cursor-col-resize hover:bg-brand-accent/60 active:bg-brand-accent transition-colors z-30"
        />
      )}
      {/* Top Nav List */}
      <div className={`${isCollapsed ? "p-2" : "p-3"} space-y-1.5`}>
        <div
          className={`flex items-center ${
            isCollapsed ? "justify-center py-1.5" : "gap-2 px-2 py-1.5"
          }`}
        >
          <button
            type="button"
            onClick={() => setIsCollapsed((v) => !v)}
            title={isCollapsed ? t("shell.sidebar.expand") : t("shell.sidebar.collapse")}
            aria-label={isCollapsed ? t("shell.sidebar.expand") : t("shell.sidebar.collapse")}
            className="p-1 rounded-md text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer shrink-0"
          >
            {isCollapsed ? (
              <PanelLeftOpen className="w-4 h-4" />
            ) : (
              <PanelLeftClose className="w-4 h-4" />
            )}
          </button>
          {!isCollapsed && (
            <span className="text-[11px] font-bold uppercase tracking-wider text-brand-muted truncate">
              {t("shell.sidebar.sectionTitle")}
            </span>
          )}
        </div>
        {navItems.map((item) => {
          const Icon = item.icon;
          const isActive = currentView === "studio" && activeNav === item.id;
          return (
            <button
              key={item.id}
              onClick={() => {
                if (currentView !== "studio") {
                  onViewChange("studio");
                }
                onNavChange(item.id);
              }}
              title={isCollapsed ? item.label : undefined}
              className={`w-full flex items-center ${
                isCollapsed ? "justify-center px-2 py-2.5" : "space-x-3 px-3 py-2.5"
              } rounded-lg text-xs font-semibold transition-all ${
                isActive
                  ? "bg-brand-accent text-black font-bold shadow-sm"
                  : "text-brand-muted hover:text-white hover:bg-brand-input"
              }`}
            >
              <Icon className={`w-4 h-4 shrink-0 ${isActive ? "text-black" : "text-brand-muted"}`} />
              {!isCollapsed && <span className="truncate">{item.label}</span>}
            </button>
          );
        })}
      </div>

      {/* Bottom Wizard Switcher */}
      <div className={`${isCollapsed ? "p-2" : "p-3"} border-t border-brand-border bg-brand-black/40 space-y-2.5`}>
        <button
          type="button"
          disabled={isGenerationBusy && currentView !== "wizard"}
          onClick={() => onViewChange(currentView === "wizard" ? "studio" : "wizard")}
          title={
            isGenerationBusy && currentView !== "wizard"
              ? t("shell.sidebar.wizardBusy")
              : currentView === "wizard"
              ? t("shell.sidebar.toStudio")
              : t("shell.sidebar.wizard")
          }
          className={`w-full flex items-center ${
            isCollapsed ? "justify-center p-2.5" : "justify-start p-2.5"
          } rounded-lg border text-xs font-medium transition-all disabled:opacity-40 disabled:cursor-not-allowed ${
            currentView === "wizard"
              ? "bg-brand-input text-white border-brand-accent/70 font-semibold"
              : "bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-muted"
          }`}
        >
          <div className={`flex items-center ${isCollapsed ? "justify-center" : "space-x-2 truncate"}`}>
            {currentView === "wizard" ? (
              <MonitorCheck className="w-4 h-4 shrink-0 text-brand-accent" />
            ) : (
              <Cpu className="w-4 h-4 shrink-0 text-brand-accent" />
            )}
            {!isCollapsed && (
              <span className="truncate font-semibold">
                {currentView === "wizard" ? t("shell.sidebar.toStudio") : t("shell.sidebar.wizard")}
              </span>
            )}
          </div>
        </button>

        {/* Compact Language Switcher */}
        {isCollapsed ? (
          <button
            type="button"
            onClick={() => setLang(lang === "ru" ? "en" : "ru")}
            title={t("shell.sidebar.langToggleTooltip")}
            aria-label={t("shell.sidebar.langToggleTooltip")}
            className="w-full py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[11px] font-extrabold font-mono text-brand-accent transition-colors cursor-pointer"
          >
            {lang.toUpperCase()}
          </button>
        ) : (
          <div
            className="grid grid-cols-2 rounded-lg bg-brand-input p-0.5 border border-brand-border"
            title={t("shell.sidebar.langToggleTooltip")}
          >
            <button
              type="button"
              onClick={() => setLang("ru")}
              aria-pressed={lang === "ru"}
              className={`py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                lang === "ru"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white"
              }`}
            >
              RU
            </button>
            <button
              type="button"
              onClick={() => setLang("en")}
              aria-pressed={lang === "en"}
              className={`py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                lang === "en"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white"
              }`}
            >
              EN
            </button>
          </div>
        )}

        {/* Subtle Voluntary Support Trigger */}
        <button
          type="button"
          onClick={onOpenSupport}
          title={t("shell.sidebar.supportTooltip")}
          aria-label={t("shell.sidebar.supportTooltip")}
          className="w-full flex items-center justify-center gap-1.5 py-1.5 rounded-lg text-[11px] font-medium text-brand-muted hover:text-brand-accent hover:bg-brand-input/70 border border-transparent hover:border-brand-border transition-colors cursor-pointer"
        >
          <Heart className="w-3.5 h-3.5 shrink-0" />
          {!isCollapsed && <span>{t("shell.sidebar.support")}</span>}
        </button>

        {/* Release Version Display */}
        <div
          className="pt-0.5 pb-1 text-center text-[11px] text-brand-muted/75 font-mono tracking-tight select-none space-y-1"
          title={`XAXiX Studio ${appVersion}`}
        >
          {isCollapsed ? (
            <span className="text-brand-accent/90 font-bold text-[10px]">{shortVersion}</span>
          ) : (
            <div>
              XAXiX Studio <span className="text-brand-accent/90 font-bold">{appVersion}</span>
            </div>
          )}
          {availableUpdate?.update_available && onOpenUpdateModal && (
            <button
              type="button"
              onClick={onOpenUpdateModal}
              title={t("shell.sidebar.updateBadgeTooltip")}
              className={`inline-flex items-center justify-center rounded-full bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/50 text-brand-accent font-sans font-bold transition-colors cursor-pointer ${
                isCollapsed ? "px-1.5 py-0.5 text-[9px]" : "px-2 py-0.5 text-[10px]"
              }`}
            >
              {isCollapsed
                ? "↑"
                : t("shell.sidebar.updateBadge", { version: availableUpdate.latest_version })}
            </button>
          )}
        </div>
      </div>
    </aside>
  );
};
