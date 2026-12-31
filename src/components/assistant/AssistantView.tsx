import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  ArrowDown,
  Bot,
  Compass,
  Cpu,
  Download,
  FileText,
  FolderHeart,
  Image as ImageIcon,
  Loader2,
  Mic,
  PanelLeft,
  Paperclip,
  Plus,
  Send,
  Sparkles,
  Square,
  Stamp,
  Trash2,
  Video as VideoIcon,
  Wand2,
  X,
} from "lucide-react";
import { useI18n } from "../../i18n";
import {
  AssistantActionCard,
  AssistantChatSummary,
  AssistantMessage,
  AssistantStatus,
} from "../../types/assistant";
import { AssetRecord } from "../../types/gallery";
import {
  assistantAbort,
  assistantDeleteChat,
  assistantGetStatus,
  assistantListChats,
  assistantLoadChat,
  assistantNewChat,
  assistantSendMessage,
  assistantSetProfile,
  assistantTranscribeAudio,
  assistantUnloadLlm,
  convertFileSrc,
  onAssistantDone,
  onAssistantError,
  onAssistantToken,
  pickMultipleImageFiles,
} from "../../utils/tauri";
import { AudioRecorderHandle, startMicRecorder } from "../../utils/audioRecorder";
import { AssetPickerModal } from "../modals/AssetPickerModal";
import { AssistantMarkdown } from "./AssistantMarkdown";

interface PendingAttachment {
  id: string;
  /** File path or data URL sent to backend */
  source: string;
  /** Display URL for thumbnail preview */
  previewUrl: string;
  name: string;
}

export interface AssistantViewProps {
  workspacePath: string;
  onExecuteAction: (action: AssistantActionCard) => void;
  onAddLog?: (message: string, level?: "info" | "warn" | "error") => void;
}

const MAX_IMAGES = 3;

function formatTimer(seconds: number): string {
  const m = Math.floor(seconds / 60);
  const s = Math.floor(seconds % 60);
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

function formatShortDate(iso: string): string {
  if (!iso) return "";
  try {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso.slice(0, 10);
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${pad(d.getDate())}.${pad(d.getMonth() + 1)} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  } catch {
    return "";
  }
}

function getActionIcon(actionId: AssistantActionCard["action_id"]) {
  switch (actionId) {
    case "send_prompt_to_photo":
      return ImageIcon;
    case "send_prompt_to_video":
      return VideoIcon;
    case "open_preset":
      return Wand2;
    case "open_tab":
      return Compass;
    case "open_component_manager":
      return Download;
    case "open_watermark_settings":
      return Stamp;
    default:
      return Sparkles;
  }
}

export const AssistantView: React.FC<AssistantViewProps> = ({
  workspacePath,
  onExecuteAction,
  onAddLog,
}) => {
  const { lang, t } = useI18n();

  const [status, setStatus] = useState<AssistantStatus | null>(null);
  const [chats, setChats] = useState<AssistantChatSummary[]>([]);
  const [activeChatId, setActiveChatId] = useState<string>("");
  const [activeChatTitle, setActiveChatTitle] = useState<string>("");
  const [messages, setMessages] = useState<AssistantMessage[]>([]);
  const [pendingDeleteChatId, setPendingDeleteChatId] = useState<string | null>(null);

  const [historyOpen, setHistoryOpen] = useState<boolean>(() =>
    typeof window !== "undefined" ? window.innerWidth >= 1100 : true
  );
  const [includeLogs, setIncludeLogs] = useState<boolean>(false);
  const [inputText, setInputText] = useState<string>("");
  const [attachments, setAttachments] = useState<PendingAttachment[]>([]);
  const [isDragging, setIsDragging] = useState<boolean>(false);
  const [galleryPickerOpen, setGalleryPickerOpen] = useState<boolean>(false);

  const [isStreaming, setIsStreaming] = useState<boolean>(false);
  const [streamingMsgId, setStreamingMsgId] = useState<string | null>(null);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [showWhisperBanner, setShowWhisperBanner] = useState<boolean>(false);
  const [isSwitchingProfile, setIsSwitchingProfile] = useState<boolean>(false);

  // Voice recording state
  const [micState, setMicState] = useState<"idle" | "recording" | "transcribing">("idle");
  const [recordingSec, setRecordingSec] = useState<number>(0);
  const [micLevel, setMicLevel] = useState<number>(0);
  const [isSpeaking, setIsSpeaking] = useState<boolean>(false);
  const recorderRef = useRef<AudioRecorderHandle | null>(null);
  const timerRef = useRef<number | null>(null);
  const stoppingMicRef = useRef<boolean>(false);

  // Smart scroll
  const scrollContainerRef = useRef<HTMLDivElement | null>(null);
  const isNearBottomRef = useRef<boolean>(true);
  const [showScrollBottom, setShowScrollBottom] = useState<boolean>(false);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const activeChatIdRef = useRef<string>("");
  activeChatIdRef.current = activeChatId;

  const refreshStatus = useCallback(async () => {
    if (!workspacePath) return;
    try {
      const s = await assistantGetStatus(workspacePath);
      setStatus(s);
    } catch {
      // ignore transient status errors
    }
  }, [workspacePath]);

  const refreshChats = useCallback(async () => {
    if (!workspacePath) return [];
    try {
      const list = await assistantListChats(workspacePath);
      setChats(list);
      return list;
    } catch {
      return [];
    }
  }, [workspacePath]);

  // Initial load
  useEffect(() => {
    void refreshStatus();
    void refreshChats();
    const interval = window.setInterval(() => {
      void refreshStatus();
    }, 5000);
    return () => window.clearInterval(interval);
  }, [refreshStatus, refreshChats]);

  // Collapse history rail automatically on narrow screens
  useEffect(() => {
    const onResize = () => {
      if (window.innerWidth < 1020) {
        setHistoryOpen(false);
      }
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  // Cleanup active mic recording on unmount
  useEffect(() => {
    return () => {
      if (timerRef.current) window.clearInterval(timerRef.current);
      recorderRef.current?.cancel();
    };
  }, []);

  // Streaming event listeners (guarded against React StrictMode async double-subscribe)
  useEffect(() => {
    let disposed = false;
    const unsubs: (() => void)[] = [];

    (async () => {
      const uToken = await onAssistantToken((payload) => {
        if (disposed || payload.chat_id !== activeChatIdRef.current) return;
        setStreamingMsgId(payload.message_id);
        setMessages((prev) => {
          const exists = prev.some((m) => m.id === payload.message_id);
          if (!exists) {
            return [
              ...prev,
              {
                id: payload.message_id,
                role: "assistant",
                content: payload.delta,
                timestamp: new Date().toISOString(),
                attachments: [],
                actions: [],
                included_logs: false,
              },
            ];
          }
          return prev.map((m) =>
            m.id === payload.message_id ? { ...m, content: m.content + payload.delta } : m
          );
        });
      });
      if (disposed) {
        uToken();
        return;
      }
      unsubs.push(uToken);

      const uDone = await onAssistantDone((payload) => {
        if (disposed || payload.chat_id !== activeChatIdRef.current) return;
        setIsStreaming(false);
        setStreamingMsgId(null);
        setMessages((prev) => {
          const exists = prev.some((m) => m.id === payload.message_id);
          const finalContent = payload.aborted
            ? `${payload.content}${payload.content ? "\n\n" : ""}_${t("assistant.abortedNote")}_`
            : payload.content;
          if (!exists) {
            if (!finalContent && payload.actions.length === 0) return prev;
            return [
              ...prev,
              {
                id: payload.message_id,
                role: "assistant",
                content: finalContent,
                timestamp: new Date().toISOString(),
                attachments: [],
                actions: payload.actions,
                included_logs: false,
              },
            ];
          }
          return prev.map((m) =>
            m.id === payload.message_id
              ? { ...m, content: finalContent, actions: payload.actions }
              : m
          );
        });
        void refreshChats();
        void refreshStatus();
      });
      if (disposed) {
        uDone();
        return;
      }
      unsubs.push(uDone);

      const uErr = await onAssistantError((payload) => {
        if (disposed || payload.chat_id !== activeChatIdRef.current) return;
        setIsStreaming(false);
        setStreamingMsgId(null);
        setErrorBanner(t("assistant.errorPrefix", { error: payload.error }));
        void refreshStatus();
      });
      if (disposed) {
        uErr();
        return;
      }
      unsubs.push(uErr);
    })();

    return () => {
      disposed = true;
      for (const fn of unsubs) fn();
    };
  }, [refreshChats, refreshStatus, t]);

  // Smart scroll
  const scrollToBottom = useCallback((behavior: ScrollBehavior = "smooth") => {
    const el = scrollContainerRef.current;
    if (!el) return;
    el.scrollTo({ top: el.scrollHeight, behavior });
    isNearBottomRef.current = true;
    setShowScrollBottom(false);
  }, []);

  useEffect(() => {
    if (isNearBottomRef.current) {
      scrollToBottom("auto");
    }
  }, [messages, scrollToBottom]);

  const handleScroll = () => {
    const el = scrollContainerRef.current;
    if (!el) return;
    const distance = el.scrollHeight - el.scrollTop - el.clientHeight;
    const near = distance < 96;
    isNearBottomRef.current = near;
    setShowScrollBottom(!near && messages.length > 0);
  };

  // Auto-grow textarea
  useEffect(() => {
    const ta = textareaRef.current;
    if (!ta) return;
    ta.style.height = "auto";
    ta.style.height = `${Math.min(180, Math.max(44, ta.scrollHeight))}px`;
  }, [inputText]);

  const handleNewChat = useCallback(async () => {
    if (isStreaming) return;
    setErrorBanner(null);
    setActiveChatId("");
    setActiveChatTitle("");
    setMessages([]);
    setAttachments([]);
    setPendingDeleteChatId(null);
    textareaRef.current?.focus();
  }, [isStreaming]);

  const handleSelectChat = useCallback(
    async (chatId: string) => {
      if (isStreaming) return;
      setErrorBanner(null);
      setPendingDeleteChatId(null);
      try {
        const chat = await assistantLoadChat(workspacePath, chatId);
        setActiveChatId(chat.id);
        setActiveChatTitle(chat.title);
        setMessages(chat.messages || []);
        window.setTimeout(() => scrollToBottom("auto"), 0);
      } catch (e) {
        setErrorBanner(t("assistant.errorPrefix", { error: String(e) }));
      }
    },
    [isStreaming, scrollToBottom, t, workspacePath]
  );

  const handleDeleteChat = useCallback(
    async (chatId: string) => {
      if (pendingDeleteChatId !== chatId) {
        setPendingDeleteChatId(chatId);
        return;
      }
      setPendingDeleteChatId(null);
      try {
        await assistantDeleteChat(workspacePath, chatId);
        if (activeChatId === chatId) {
          setActiveChatId("");
          setActiveChatTitle("");
          setMessages([]);
        }
        await refreshChats();
      } catch (e) {
        setErrorBanner(t("assistant.errorPrefix", { error: String(e) }));
      }
    },
    [activeChatId, pendingDeleteChatId, refreshChats, t, workspacePath]
  );

  const addFileAttachments = useCallback(
    (items: PendingAttachment[]) => {
      setAttachments((prev) => {
        const room = MAX_IMAGES - prev.length;
        if (room <= 0) {
          setErrorBanner(t("assistant.maxImagesReached"));
          return prev;
        }
        if (items.length > room) {
          setErrorBanner(t("assistant.maxImagesReached"));
        }
        return [...prev, ...items.slice(0, room)];
      });
    },
    [t]
  );

  const handlePickFiles = async () => {
    const paths = await pickMultipleImageFiles();
    if (!paths.length) return;
    const mapped: PendingAttachment[] = paths.map((p) => {
      const name = p.split(/[\\/]/).pop() || "image.png";
      return {
        id: `${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
        source: p,
        previewUrl: convertFileSrc(p),
        name,
      };
    });
    addFileAttachments(mapped);
  };

  const handleSelectGalleryAsset = (asset: AssetRecord) => {
    setGalleryPickerOpen(false);
    addFileAttachments([
      {
        id: `${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
        source: asset.path,
        previewUrl: convertFileSrc(asset.path),
        name: asset.filename || "gallery_image.png",
      },
    ]);
  };

  const readImageFileAsDataUrl = (file: File): Promise<string> =>
    new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = () => reject(reader.error || new Error("Read failed"));
      reader.readAsDataURL(file);
    });

  const handlePaste = async (e: React.ClipboardEvent<HTMLTextAreaElement>) => {
    const items = Array.from(e.clipboardData?.items || []);
    const imageItems = items.filter((it) => it.type.startsWith("image/"));
    if (!imageItems.length) return;
    e.preventDefault();
    const added: PendingAttachment[] = [];
    for (const it of imageItems) {
      const file = it.getAsFile();
      if (!file) continue;
      try {
        const dataUrl = await readImageFileAsDataUrl(file);
        added.push({
          id: `${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
          source: dataUrl,
          previewUrl: dataUrl,
          name: file.name || "pasted_image.png",
        });
      } catch {
        // ignore bad paste
      }
    }
    if (added.length) addFileAttachments(added);
  };

  const handleDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setIsDragging(false);
    const files = Array.from(e.dataTransfer.files || []).filter((f) =>
      f.type.startsWith("image/")
    );
    if (!files.length) return;
    const added: PendingAttachment[] = [];
    for (const file of files) {
      try {
        const dataUrl = await readImageFileAsDataUrl(file);
        added.push({
          id: `${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
          source: dataUrl,
          previewUrl: dataUrl,
          name: file.name || "dropped_image.png",
        });
      } catch {
        // ignore
      }
    }
    if (added.length) addFileAttachments(added);
  };

  const handleSend = useCallback(
    async (overrideText?: string, overrideIncludeLogs?: boolean) => {
      const text = (overrideText ?? inputText).trim();
      if ((!text && attachments.length === 0) || isStreaming) return;
      setErrorBanner(null);

      let chatId = activeChatId;
      if (!chatId) {
        try {
          const created = await assistantNewChat(workspacePath, text.slice(0, 48) || t("assistant.newChat"));
          chatId = created.id;
          setActiveChatId(created.id);
          setActiveChatTitle(created.title);
          activeChatIdRef.current = created.id;
        } catch (e) {
          setErrorBanner(t("assistant.errorPrefix", { error: String(e) }));
          return;
        }
      }

      const willIncludeLogs = overrideIncludeLogs ?? includeLogs;
      const sendAttachments = [...attachments];
      const userMsg: AssistantMessage = {
        id: `local_${Date.now()}`,
        role: "user",
        content: text,
        timestamp: new Date().toISOString(),
        attachments: sendAttachments.map((a) => ({
          path: a.source.startsWith("data:") ? null : a.source,
          preview_data_url: a.source.startsWith("data:") ? a.previewUrl : null,
          name: a.name,
        })),
        actions: [],
        included_logs: willIncludeLogs,
      };

      setMessages((prev) => [...prev, userMsg]);
      if (!overrideText) setInputText("");
      setAttachments([]);
      setIsStreaming(true);
      isNearBottomRef.current = true;
      window.setTimeout(() => scrollToBottom("auto"), 0);

      try {
        await assistantSendMessage({
          workspace_path: workspacePath,
          chat_id: chatId,
          user_text: text,
          images: sendAttachments.map((a) => a.source),
          attachment_names: sendAttachments.map((a) => a.name),
          include_logs: willIncludeLogs,
          ui_language: lang,
        });
      } catch (e) {
        setIsStreaming(false);
        setStreamingMsgId(null);
        setErrorBanner(t("assistant.errorPrefix", { error: String(e) }));
      }
    },
    [
      activeChatId,
      attachments,
      includeLogs,
      inputText,
      isStreaming,
      lang,
      scrollToBottom,
      t,
      workspacePath,
    ]
  );

  const handleStop = async () => {
    try {
      await assistantAbort();
    } catch {
      // ignore
    }
  };

  const handleUnloadVram = async () => {
    try {
      await assistantUnloadLlm();
      await refreshStatus();
      onAddLog?.(t("assistant.unloadVramTooltip"), "info");
    } catch (e) {
      setErrorBanner(t("assistant.errorPrefix", { error: String(e) }));
    }
  };

  const handleProfileChange = async (nextProfile: string) => {
    if (isStreaming || isSwitchingProfile) return;
    setIsSwitchingProfile(true);
    setErrorBanner(null);
    try {
      await assistantSetProfile(workspacePath, nextProfile);
      await refreshStatus();
    } catch (e) {
      setErrorBanner(t("assistant.errorPrefix", { error: String(e) }));
    } finally {
      setIsSwitchingProfile(false);
    }
  };

  const clearMicTimer = () => {
    if (timerRef.current) {
      window.clearInterval(timerRef.current);
      timerRef.current = null;
    }
  };

  const cancelRecording = useCallback(() => {
    clearMicTimer();
    const handle = recorderRef.current;
    recorderRef.current = null;
    handle?.cancel();
    stoppingMicRef.current = false;
    setMicState("idle");
    setRecordingSec(0);
    setMicLevel(0);
    setIsSpeaking(false);
  }, []);

  const finishRecording = useCallback(
    async (reason: "manual" | "silence" | "no_speech") => {
      if (stoppingMicRef.current) return;
      stoppingMicRef.current = true;
      clearMicTimer();
      const handle = recorderRef.current;
      recorderRef.current = null;
      setMicLevel(0);
      setIsSpeaking(false);

      if (!handle) {
        stoppingMicRef.current = false;
        setMicState("idle");
        setRecordingSec(0);
        return;
      }

      if (reason === "no_speech") {
        handle.cancel();
        stoppingMicRef.current = false;
        setMicState("idle");
        setRecordingSec(0);
        return;
      }

      setMicState("transcribing");
      try {
        const { wavBase64, hasSpeech } = await handle.stop();
        // If user clicked manually immediately before speaking, skip empty Whisper call
        if (reason === "manual" && !hasSpeech) {
          return;
        }
        const resp = await assistantTranscribeAudio(
          workspacePath,
          wavBase64,
          lang === "ru" ? "ru" : "auto"
        );
        if (!resp.whisper_installed) {
          setShowWhisperBanner(true);
        } else if (resp.text) {
          setInputText((prev) => (prev.trim() ? `${prev.trim()} ${resp.text}` : resp.text));
          textareaRef.current?.focus();
        }
      } catch (e) {
        setErrorBanner(t("assistant.micError", { error: String(e) }));
      } finally {
        stoppingMicRef.current = false;
        setMicState("idle");
        setRecordingSec(0);
      }
    },
    [lang, t, workspacePath]
  );

  const handleMicToggle = async () => {
    if (micState === "transcribing") return;

    if (micState === "idle") {
      if (status && !status.whisper_installed) {
        setShowWhisperBanner(true);
        return;
      }
      setShowWhisperBanner(false);
      setErrorBanner(null);
      stoppingMicRef.current = false;
      try {
        const handle = await startMicRecorder({
          silenceStopMs: 2000,
          noSpeechTimeoutMs: 7000,
          minSpeechMs: 250,
          onLevel: (level, speaking) => {
            setMicLevel(level);
            setIsSpeaking(speaking);
          },
          onAutoStop: (reason) => {
            void finishRecording(reason);
          },
        });
        recorderRef.current = handle;
        setRecordingSec(0);
        setMicState("recording");
        timerRef.current = window.setInterval(() => {
          setRecordingSec((s) => s + 1);
        }, 1000);
      } catch (e) {
        setErrorBanner(t("assistant.micError", { error: String(e) }));
      }
      return;
    }

    await finishRecording("manual");
  };

  const quickCards = [
    {
      key: "photo",
      icon: ImageIcon,
      title: t("assistant.quickPrompts.photoTitle"),
      desc: t("assistant.quickPrompts.photoDesc"),
      prompt: t("assistant.quickPrompts.photoText"),
      logs: false,
    },
    {
      key: "engine",
      icon: Cpu,
      title: t("assistant.quickPrompts.engineTitle"),
      desc: t("assistant.quickPrompts.engineDesc"),
      prompt: t("assistant.quickPrompts.engineText"),
      logs: false,
    },
    {
      key: "log",
      icon: FileText,
      title: t("assistant.quickPrompts.logTitle"),
      desc: t("assistant.quickPrompts.logDesc"),
      prompt: t("assistant.quickPrompts.logText"),
      logs: true,
    },
    {
      key: "video",
      icon: VideoIcon,
      title: t("assistant.quickPrompts.videoTitle"),
      desc: t("assistant.quickPrompts.videoDesc"),
      prompt: t("assistant.quickPrompts.videoText"),
      logs: false,
    },
  ];

  const llmStatus = status?.llm_status || "idle";
  const isLoaded = llmStatus === "ready" || llmStatus === "busy";
  const whisperMissing = status ? !status.whisper_installed : false;

  const renderComposer = (isHero: boolean) => (
    <div className="w-full max-w-4xl mx-auto space-y-2">
      {/* Whisper missing helper banner */}
      {showWhisperBanner && (
        <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 rounded-xl bg-brand-accent/10 border border-brand-accent/35 text-xs">
          <span className="text-white/90">{t("assistant.whisperBannerTitle")}</span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => {
                setShowWhisperBanner(false);
                onExecuteAction({
                  action_id: "open_component_manager",
                  label: t("assistant.whisperBannerAction"),
                  params: {},
                });
              }}
              className="px-2.5 py-1 rounded-lg bg-brand-accent text-black font-bold hover:brightness-110 transition-all cursor-pointer"
            >
              {t("assistant.whisperBannerAction")}
            </button>
            <button
              type="button"
              onClick={() => setShowWhisperBanner(false)}
              className="p-1 text-brand-muted hover:text-white cursor-pointer"
              aria-label="Close"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* mmproj hint when images attached without vision projector */}
      {attachments.length > 0 && status && !status.mmproj_available && (
        <div className="flex items-center gap-2 px-3 py-1.5 rounded-lg bg-amber-500/10 border border-amber-500/30 text-[11px] text-amber-300">
          <span>{t("assistant.mmprojHint")}</span>
        </div>
      )}

      {/* Error banner */}
      {errorBanner && (
        <div className="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-red-500/10 border border-red-500/35 text-xs text-red-300">
          <span className="break-words">{errorBanner}</span>
          <button
            type="button"
            onClick={() => setErrorBanner(null)}
            className="p-0.5 hover:text-white cursor-pointer shrink-0"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* Live voice recording status & manual stop hint */}
      {micState === "recording" && (
        <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 rounded-xl bg-red-500/10 border border-red-500/35 text-xs">
          <div className="flex items-center gap-2.5 min-w-0">
            <span className="flex items-center gap-0.5 h-4 shrink-0" aria-hidden="true">
              {[0.55, 1.0, 0.75, 0.45].map((scale, i) => {
                const h = Math.max(4, Math.round(4 + micLevel * 12 * scale));
                return (
                  <span
                    key={i}
                    style={{ height: `${h}px` }}
                    className={`w-1 rounded-full transition-all duration-100 ${
                      isSpeaking ? "bg-brand-accent" : "bg-red-400/80"
                    }`}
                  />
                );
              })}
            </span>
            <span className="font-mono text-[11px] font-semibold text-red-300 shrink-0">
              {formatTimer(recordingSec)}
            </span>
            <span className="text-white/90 truncate">{t("assistant.micListeningHint")}</span>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => void finishRecording("manual")}
              className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-red-500 text-white font-semibold hover:brightness-110 transition-all cursor-pointer"
            >
              <Square className="w-3 h-3 fill-current" />
              <span>{t("assistant.micStopManual")}</span>
            </button>
            <button
              type="button"
              onClick={cancelRecording}
              className="px-2 py-1 rounded-lg text-brand-muted hover:text-white hover:bg-white/5 transition-colors cursor-pointer"
            >
              {t("assistant.micCancel")}
            </button>
          </div>
        </div>
      )}

      {/* Two-tier studio composer card */}
      <div className="rounded-2xl bg-brand-input/90 border border-brand-border focus-within:border-brand-accent/70 shadow-lg transition-colors px-3.5 pt-3 pb-2.5 space-y-2">
        {/* Attached image strip */}
        {attachments.length > 0 && (
          <div className="flex flex-wrap gap-2 pb-1">
            {attachments.map((att) => (
              <div
                key={att.id}
                className="relative group w-16 h-16 rounded-lg overflow-hidden border border-brand-border bg-black/50"
              >
                <img
                  src={att.previewUrl}
                  alt={att.name}
                  className="w-full h-full object-cover"
                />
                <button
                  type="button"
                  onClick={() => setAttachments((prev) => prev.filter((x) => x.id !== att.id))}
                  title={t("assistant.removeAttachment")}
                  aria-label={t("assistant.removeAttachment")}
                  className="absolute top-0.5 right-0.5 p-0.5 rounded-full bg-black/75 text-white hover:bg-red-500 transition-colors cursor-pointer"
                >
                  <X className="w-3 h-3" />
                </button>
              </div>
            ))}
          </div>
        )}

        {/* Top tier: spacious text input */}
        <textarea
          ref={textareaRef}
          rows={isHero ? 2 : 1}
          value={inputText}
          onChange={(e) => setInputText(e.target.value)}
          onPaste={handlePaste}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void handleSend();
            }
          }}
          placeholder={t("assistant.composerPlaceholder")}
          className={`w-full bg-transparent text-[13.5px] text-white placeholder:text-brand-muted/70 focus:outline-none resize-none max-h-[180px] leading-relaxed ${
            isHero ? "min-h-[54px]" : "min-h-[40px]"
          }`}
        />

        {/* Bottom tier: attachments on left, mic + send on right */}
        <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-brand-border/50">
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => void handlePickFiles()}
              title={t("assistant.attachFile")}
              aria-label={t("assistant.attachFile")}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium text-brand-muted hover:text-white hover:bg-white/5 border border-transparent hover:border-brand-border/60 transition-colors cursor-pointer"
            >
              <Paperclip className="w-3.5 h-3.5" />
              <span>{t("assistant.attachFileShort")}</span>
            </button>
            <button
              type="button"
              onClick={() => setGalleryPickerOpen(true)}
              title={t("assistant.attachGallery")}
              aria-label={t("assistant.attachGallery")}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium text-brand-muted hover:text-white hover:bg-white/5 border border-transparent hover:border-brand-border/60 transition-colors cursor-pointer"
            >
              <FolderHeart className="w-3.5 h-3.5" />
              <span>{t("assistant.attachGalleryShort")}</span>
            </button>
            <button
              type="button"
              onClick={() => setIncludeLogs((v) => !v)}
              title={t("assistant.attachLogTooltip")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
                includeLogs
                  ? "bg-brand-accent/15 text-brand-accent border-brand-accent/45"
                  : "text-brand-muted hover:text-white hover:bg-white/5 border-transparent hover:border-brand-border/60"
              }`}
            >
              <FileText className="w-3.5 h-3.5" />
              <span>{t("assistant.attachLogShort")}</span>
            </button>
          </div>

          <div className="flex items-center gap-1.5">
            {/* Microphone button with 4 clear states */}
            <button
              type="button"
              onClick={() => void handleMicToggle()}
              title={
                micState === "recording"
                  ? t("assistant.micRecording", { time: formatTimer(recordingSec) })
                  : micState === "transcribing"
                  ? t("assistant.micTranscribing")
                  : whisperMissing
                  ? t("assistant.micMissing")
                  : t("assistant.micReady")
              }
              aria-label={t("assistant.micReady")}
              className={`relative inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl text-xs font-semibold transition-all cursor-pointer ${
                micState === "recording"
                  ? "bg-red-500/20 text-red-400 border border-red-500/50 animate-pulse"
                  : micState === "transcribing"
                  ? "bg-brand-accent/15 text-brand-accent border border-brand-accent/40"
                  : whisperMissing
                  ? "text-brand-muted/60 hover:text-brand-accent hover:bg-white/5 border border-transparent"
                  : "text-brand-muted hover:text-white hover:bg-white/5 border border-transparent"
              }`}
            >
              {micState === "transcribing" ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <Mic className="w-4 h-4" />
              )}
              {whisperMissing && micState === "idle" && (
                <span className="w-1.5 h-1.5 rounded-full bg-brand-accent/80 absolute top-1 right-1" />
              )}
              {micState === "recording" && (
                <span className="font-mono text-[11px]">{formatTimer(recordingSec)}</span>
              )}
            </button>

            {/* Send / Stop button */}
            {isStreaming ? (
              <button
                type="button"
                onClick={() => void handleStop()}
                title={t("assistant.stop")}
                aria-label={t("assistant.stop")}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-red-500 text-white text-xs font-bold hover:brightness-110 transition-all cursor-pointer"
              >
                <Square className="w-3.5 h-3.5 fill-current" />
                <span>{t("assistant.stop")}</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={() => void handleSend()}
                disabled={!inputText.trim() && attachments.length === 0}
                title={t("assistant.send")}
                aria-label={t("assistant.send")}
                className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded-xl bg-brand-accent text-black text-xs font-bold hover:brightness-110 disabled:opacity-40 disabled:cursor-not-allowed transition-all cursor-pointer"
              >
                <Send className="w-3.5 h-3.5" />
                <span>{t("assistant.send")}</span>
              </button>
            )}
          </div>
        </div>
      </div>

      {!isHero && (
        <div className="px-1 text-[11px] text-brand-muted/70 text-center">
          {t("assistant.keyboardHint")}
        </div>
      )}
    </div>
  );

  return (
    <div
      className="relative flex-1 min-w-0 h-full min-h-0 flex bg-brand-bg overflow-hidden"
      onDragOver={(e) => {
        e.preventDefault();
        if (!isDragging) setIsDragging(true);
      }}
      onDragLeave={(e) => {
        if (e.currentTarget === e.target) setIsDragging(false);
      }}
      onDrop={handleDrop}
    >
      {/* Drag overlay */}
      {isDragging && (
        <div className="pointer-events-none absolute inset-0 z-40 flex items-center justify-center bg-black/75 border-2 border-dashed border-brand-accent rounded-xl m-2">
          <div className="flex flex-col items-center gap-2 text-brand-accent">
            <Paperclip className="w-8 h-8" />
            <span className="text-sm font-semibold">{t("assistant.dropHere")}</span>
          </div>
        </div>
      )}

      {/* Left collapsible chat history rail */}
      {historyOpen && (
        <aside className="w-60 shrink-0 border-r border-brand-border/80 bg-brand-card/45 flex flex-col min-h-0">
          <div className="p-3 border-b border-brand-border/60 flex flex-col gap-2">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                {t("assistant.historyTitle")}
              </span>
              <span className="text-[10px] px-1.5 py-0.5 rounded bg-brand-input text-brand-muted">
                {chats.length}
              </span>
            </div>
            <button
              type="button"
              onClick={handleNewChat}
              disabled={isStreaming}
              className="w-full flex items-center justify-center gap-2 px-3 py-2 rounded-lg bg-brand-input border border-brand-border hover:border-brand-accent/60 hover:bg-white/5 text-white text-xs font-semibold disabled:opacity-50 transition-all cursor-pointer"
            >
              <Plus className="w-4 h-4 text-brand-accent" />
              <span>{t("assistant.newChat")}</span>
            </button>
          </div>

          <div className="flex-1 overflow-y-auto p-2 space-y-1">
            {chats.length === 0 ? (
              <div className="px-3 py-10 text-center text-xs text-brand-muted/75">
                {t("assistant.emptyChats")}
              </div>
            ) : (
              chats.map((chat) => {
                const isActive = chat.id === activeChatId;
                const isConfirming = pendingDeleteChatId === chat.id;
                return (
                  <div
                    key={chat.id}
                    onMouseLeave={() => {
                      if (pendingDeleteChatId === chat.id) setPendingDeleteChatId(null);
                    }}
                    className={`group flex items-center gap-1.5 px-2.5 py-2 rounded-lg cursor-pointer transition-colors ${
                      isActive
                        ? "bg-brand-input text-white border border-brand-accent/40"
                        : "text-brand-muted hover:text-white hover:bg-brand-input/60 border border-transparent"
                    }`}
                    onClick={() => handleSelectChat(chat.id)}
                  >
                    <div className="flex-1 min-w-0">
                      <div className="text-xs font-medium truncate">{chat.title}</div>
                      <div className="text-[10px] text-brand-muted/80 mt-0.5">
                        {formatShortDate(chat.updated_at)} ·{" "}
                        {t("assistant.messagesCount", { count: chat.message_count })}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleDeleteChat(chat.id);
                      }}
                      title={isConfirming ? t("assistant.deleteConfirm") : t("assistant.deleteChat")}
                      aria-label={t("assistant.deleteChat")}
                      className={`shrink-0 px-1.5 py-1 rounded-md text-[10px] font-semibold transition-colors cursor-pointer ${
                        isConfirming
                          ? "bg-red-500/20 text-red-400 border border-red-500/40"
                          : "opacity-0 group-hover:opacity-100 text-brand-muted hover:text-red-400 hover:bg-white/5"
                      }`}
                    >
                      {isConfirming ? (
                        t("assistant.deleteConfirm")
                      ) : (
                        <Trash2 className="w-3.5 h-3.5" />
                      )}
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </aside>
      )}

      {/* Main chat column */}
      <div className="flex-1 min-w-0 flex flex-col min-h-0">
        {/* Clean full-width top bar */}
        <div className="shrink-0 flex items-center justify-between gap-3 px-4 py-2.5 border-b border-brand-border/80 bg-brand-card/50">
          <div className="flex items-center gap-2.5 min-w-0">
            <button
              type="button"
              onClick={() => setHistoryOpen((v) => !v)}
              title={t("assistant.toggleHistory")}
              aria-label={t("assistant.toggleHistory")}
              className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer shrink-0"
            >
              <PanelLeft className="w-4 h-4" />
            </button>
            <h1
              title={t("assistant.sandboxTooltip")}
              className="text-sm font-bold text-white truncate"
            >
              {activeChatTitle || t("assistant.title")}
            </h1>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            {/* LLM Profile selector */}
            <div className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-brand-input border border-brand-border text-xs">
              <span className="text-brand-muted hidden sm:inline">{t("assistant.modelLabel")}</span>
              <select
                value={status?.active_profile || "auto"}
                disabled={isStreaming || isSwitchingProfile}
                onChange={(e) => void handleProfileChange(e.target.value)}
                className="bg-transparent text-white font-medium focus:outline-none cursor-pointer"
              >
                {(status?.available_profiles || [{ id: "auto", label: t("assistant.profileAuto"), installed: true }]).map(
                  (p) => (
                    <option
                      key={p.id}
                      value={p.id}
                      disabled={!p.installed && p.id !== "auto"}
                      className="bg-[#1b1b1b] text-white"
                    >
                      {p.id === "auto" ? t("assistant.profileAuto") : p.label}
                      {!p.installed && p.id !== "auto" ? " — ✗" : ""}
                    </option>
                  )
                )}
              </select>
            </div>

            {/* VRAM status pill + Unload button */}
            <div
              title={t("assistant.sandboxTooltip")}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-brand-input border border-brand-border text-xs"
            >
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  llmStatus === "busy"
                    ? "bg-brand-accent animate-pulse"
                    : llmStatus === "ready"
                    ? "bg-emerald-400"
                    : "bg-brand-muted/50"
                }`}
              />
              <span className="text-white/90 font-medium">
                {llmStatus === "busy"
                  ? t("assistant.vramBusy")
                  : llmStatus === "ready"
                  ? t("assistant.vramLoaded")
                  : t("assistant.vramFree")}
              </span>
              {isLoaded && llmStatus !== "busy" && (
                <button
                  type="button"
                  onClick={() => void handleUnloadVram()}
                  title={t("assistant.unloadVramTooltip")}
                  className="ml-1 pl-2 border-l border-brand-border text-[11px] font-semibold text-brand-accent hover:text-white transition-colors cursor-pointer"
                >
                  {t("assistant.unloadVram")}
                </button>
              )}
            </div>
          </div>
        </div>

        {/* Empty state: centered hero + composer + quick-start cards */}
        {messages.length === 0 ? (
          <div className="flex-1 min-h-0 overflow-y-auto px-6 py-8 flex flex-col items-center justify-center">
            <div className="w-full max-w-4xl mx-auto flex flex-col items-center">
              <div className="w-12 h-12 rounded-2xl bg-brand-accent/15 border border-brand-accent/30 flex items-center justify-center mb-4">
                <Bot className="w-6 h-6 text-brand-accent" />
              </div>
              <h2 className="text-2xl font-bold text-white mb-2 text-center">
                {t("assistant.emptyTitle")}
              </h2>
              <p className="text-sm text-brand-muted mb-7 text-center max-w-2xl">
                {t("assistant.emptyDesc")}
              </p>

              {/* Centered two-tier composer */}
              <div className="w-full mb-5">{renderComposer(true)}</div>

              {/* Quick-start cards directly beneath composer */}
              <div className="w-full grid grid-cols-1 sm:grid-cols-2 gap-2.5 text-left">
                {quickCards.map((card) => {
                  const Icon = card.icon;
                  return (
                    <button
                      key={card.key}
                      type="button"
                      onClick={() => {
                        if (card.logs) setIncludeLogs(true);
                        void handleSend(card.prompt, card.logs);
                      }}
                      className="group flex items-start gap-3 p-3 rounded-xl bg-brand-card/70 border border-brand-border/80 hover:border-brand-accent/60 hover:bg-brand-input/60 transition-all text-left cursor-pointer"
                    >
                      <div className="p-2 rounded-lg bg-brand-input group-hover:bg-brand-accent/15 transition-colors shrink-0">
                        <Icon className="w-4 h-4 text-brand-accent" />
                      </div>
                      <div className="min-w-0">
                        <div className="text-xs font-semibold text-white group-hover:text-brand-accent transition-colors">
                          {card.title}
                        </div>
                        <div className="text-[11px] text-brand-muted mt-0.5 leading-snug">
                          {card.desc}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        ) : (
          <>
            {/* Active chat: scrollable feed */}
            <div
              ref={scrollContainerRef}
              onScroll={handleScroll}
              className="relative flex-1 min-h-0 overflow-y-auto px-6 py-5"
            >
              <div className="max-w-4xl mx-auto space-y-5">
                {messages.map((msg) => {
                  const isUser = msg.role === "user";
                  const isThisStreaming = isStreaming && msg.id === streamingMsgId;
                  return (
                    <div
                      key={msg.id}
                      className={`flex flex-col ${isUser ? "items-end" : "items-start"}`}
                    >
                      <div className="flex items-center gap-2 mb-1 px-1">
                        <span className="text-[11px] font-semibold text-brand-muted">
                          {isUser ? t("assistant.userLabel") : t("assistant.assistantLabel")}
                        </span>
                        {isUser && msg.included_logs && (
                          <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-brand-accent/10 text-brand-accent text-[10px] font-medium">
                            <FileText className="w-2.5 h-2.5" />
                            {t("assistant.logsAttachedBadge")}
                          </span>
                        )}
                      </div>

                      <div
                        className={`max-w-[92%] sm:max-w-[85%] rounded-2xl px-4 py-3 ${
                          isUser
                            ? "bg-brand-input border border-brand-border/80 text-white"
                            : "bg-brand-card border border-brand-border/80 w-full"
                        }`}
                      >
                        {isUser && msg.attachments && msg.attachments.length > 0 && (
                          <div className="flex flex-wrap gap-2 mb-2.5">
                            {msg.attachments.map((att, ai) => {
                              const src = att.preview_data_url
                                ? att.preview_data_url
                                : att.path
                                ? convertFileSrc(att.path)
                                : "";
                              if (!src) {
                                return (
                                  <div
                                    key={ai}
                                    className="inline-flex items-center gap-1.5 px-2 py-1 rounded-lg bg-black/40 border border-brand-border text-[11px] text-brand-muted"
                                  >
                                    <ImageIcon className="w-3.5 h-3.5" />
                                    <span className="truncate max-w-[140px]">{att.name}</span>
                                  </div>
                                );
                              }
                              return (
                                <img
                                  key={ai}
                                  src={src}
                                  alt={att.name}
                                  className="w-20 h-20 object-cover rounded-lg border border-brand-border"
                                />
                              );
                            })}
                          </div>
                        )}

                        {isUser ? (
                          <p className="text-[13.5px] leading-relaxed whitespace-pre-wrap break-words">
                            {msg.content}
                          </p>
                        ) : (
                          <AssistantMarkdown content={msg.content} isStreaming={isThisStreaming} />
                        )}
                      </div>

                      {/* Safe Action Cards under assistant message */}
                      {!isUser && msg.actions && msg.actions.length > 0 && (
                        <div className="mt-2.5 flex flex-wrap gap-2">
                          {msg.actions.map((action, ai) => {
                            const Icon = getActionIcon(action.action_id);
                            return (
                              <button
                                key={ai}
                                type="button"
                                onClick={() => onExecuteAction(action)}
                                className="inline-flex items-center gap-2 px-3 py-1.5 rounded-xl bg-brand-accent/15 hover:bg-brand-accent hover:text-black border border-brand-accent/40 text-brand-accent text-xs font-semibold transition-all cursor-pointer"
                              >
                                <Icon className="w-3.5 h-3.5 shrink-0" />
                                <span>{action.label}</span>
                              </button>
                            );
                          })}
                        </div>
                      )}
                    </div>
                  );
                })}
                {isStreaming && !streamingMsgId && (
                  <div className="flex items-center gap-2 text-xs text-brand-muted px-1 py-2">
                    <Loader2 className="w-4 h-4 animate-spin text-brand-accent" />
                    <span>{t("assistant.vramBusy")}...</span>
                  </div>
                )}
              </div>

              {showScrollBottom && (
                <button
                  type="button"
                  onClick={() => scrollToBottom("smooth")}
                  className="sticky bottom-3 left-1/2 -translate-x-1/2 inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-brand-card border border-brand-border text-xs text-white shadow-lg hover:border-brand-accent/60 transition-colors cursor-pointer"
                >
                  <ArrowDown className="w-3.5 h-3.5 text-brand-accent" />
                  <span>{t("assistant.scrollToBottom")}</span>
                </button>
              )}
            </div>

            {/* Active chat: docked bottom composer */}
            <div className="shrink-0 border-t border-brand-border/70 bg-brand-card/40 px-6 py-3">
              {renderComposer(false)}
            </div>
          </>
        )}
      </div>

      {/* Reuse existing Gallery picker modal */}
      <AssetPickerModal
        isOpen={galleryPickerOpen}
        onClose={() => setGalleryPickerOpen(false)}
        onSelectAsset={handleSelectGalleryAsset}
        workspacePath={workspacePath}
        title={t("assistant.galleryPickerTitle")}
        initialCategory="image"
      />
    </div>
  );
};
