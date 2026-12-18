import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Play,
  Settings,
  FolderOpen,
  User,
  LogOut,
  Wifi,
  WifiOff,
  Terminal,
  Minus,
  X,
  RefreshCw,
  ShieldCheck,
  Sparkles
} from "lucide-react";
import { SERVER_CONFIG } from "./config/server";
import logoImg from "./assets/logo.png";

type Account =
  | { mode: "microsoft"; username: string; uuid: string; accessToken: string }
  | { mode: "offline"; username: string; uuid: string };

interface ServerStatus {
  online: boolean;
  players_online: number;
  players_max: number;
  motd: string;
  latency_ms: number;
}

interface ProgressPayload {
  stage: string;
  message: string;
  percent: number;
}

interface LauncherSettings {
  ramGb: number;
  autoConnect: boolean;
  closeOnLaunch: boolean;
}

export default function App() {
  const [tab, setTab] = useState<"home" | "settings" | "logs">("home");
  const [account, setAccount] = useState<Account | null>(() => {
    const saved = localStorage.getItem("mc_account");
    return saved ? JSON.parse(saved) : null;
  });
  const [offlineName, setOfflineName] = useState("");
  const [authModal, setAuthModal] = useState(false);
  const [deviceCode, setDeviceCode] = useState<{
    user_code: string;
    verification_uri: string;
  } | null>(null);
  const [authBusy, setAuthBusy] = useState(false);
  const [authError, setAuthError] = useState("");

  const [status, setStatus] = useState<ServerStatus | null>(null);
  const [loadingStatus, setLoadingStatus] = useState(false);

  const [launching, setLaunching] = useState(false);
  const [progress, setProgress] = useState<ProgressPayload>({
    stage: "idle",
    message: "Listo para jugar",
    percent: 0
  });
  const [logs, setLogs] = useState<string[]>([]);

  const [settings, setSettings] = useState<LauncherSettings>(() => {
    const saved = localStorage.getItem("mc_settings");
    return saved
      ? JSON.parse(saved)
      : { ramGb: 4, autoConnect: true, closeOnLaunch: false };
  });

  useEffect(() => {
    localStorage.setItem("mc_settings", JSON.stringify(settings));
  }, [settings]);

  useEffect(() => {
    if (account) {
      localStorage.setItem("mc_account", JSON.stringify(account));
    } else {
      localStorage.removeItem("mc_account");
    }
  }, [account]);

  useEffect(() => {
    refreshStatus();
    const timer = setInterval(refreshStatus, 30000);

    const unlistenProgress = listen<ProgressPayload>("launch-progress", (e) => {
      setProgress(e.payload);
    });
    const unlistenLog = listen<string>("launch-log", (e) => {
      setLogs((prev) => [...prev.slice(-200), e.payload]);
    });

    return () => {
      clearInterval(timer);
      unlistenProgress.then((fn) => fn());
      unlistenLog.then((fn) => fn());
    };
  }, []);

  async function refreshStatus() {
    setLoadingStatus(true);
    try {
      const res = await invoke<ServerStatus>("get_server_status", {
        host: SERVER_CONFIG.serverIp,
        port: SERVER_CONFIG.serverPort
      });
      setStatus(res);
    } catch {
      setStatus({
        online: false,
        players_online: 0,
        players_max: 0,
        motd: "",
        latency_ms: 0
      });
    } finally {
      setLoadingStatus(false);
    }
  }

  async function handleOfflineLogin(e: React.FormEvent) {
    e.preventDefault();
    const clean = offlineName.trim();
    if (clean.length < 3 || clean.length > 16 || !/^[a-zA-Z0-9_]+$/.test(clean)) {
      setAuthError("Usa entre 3 y 16 caracteres (letras, números o _).");
      return;
    }
    setAuthError("");
    const acc = await invoke<Account>("create_offline_account", { username: clean });
    setAccount(acc);
    setAuthModal(false);
  }

  async function handleMicrosoftLogin() {
    setAuthError("");
    setAuthBusy(true);
    try {
      const acc = await invoke<Account>("login_microsoft_webview");
      setAccount(acc);
      setAuthModal(false);
    } catch (err) {
      setAuthError(String(err));
    } finally {
      setAuthBusy(false);
    }
  }

  async function handlePlay() {
    if (!account) {
      setAuthModal(true);
      return;
    }
    setLaunching(true);
    setProgress({ stage: "starting", message: "Preparando lanzamiento...", percent: 2 });
    try {
      await invoke("install_and_launch", {
        options: {
          serverName: SERVER_CONFIG.serverName,
          serverIp: SERVER_CONFIG.serverIp,
          serverPort: SERVER_CONFIG.serverPort,
          minecraftVersion: SERVER_CONFIG.minecraftVersion,
          fabricLoaderVersion: SERVER_CONFIG.fabricLoaderVersion,
          modsManifestUrl: SERVER_CONFIG.modsManifestUrl,
          discordClientId: SERVER_CONFIG.discordClientId,
          ramGb: settings.ramGb,
          autoConnect: settings.autoConnect,
          account
        }
      });
      setProgress({ stage: "running", message: "Minecraft iniciado", percent: 100 });
      if (settings.closeOnLaunch) {
        getCurrentWindow().close();
      }
    } catch (err) {
      setLogs((prev) => [...prev, `[ERROR] ${String(err)}`]);
      setProgress({ stage: "error", message: `Error: ${String(err)}`, percent: 0 });
    } finally {
      setLaunching(false);
    }
  }

  const appWindow = getCurrentWindow();

  return (
    <div className="h-screen w-screen flex flex-col bg-[#0b0d14] text-slate-100 border border-white/10 rounded-xl overflow-hidden">
      {/* Titlebar */}
      <header
        data-tauri-drag-region
        className="h-11 px-4 flex items-center justify-between bg-[#10131e]/90 border-b border-white/5"
      >
        <div className="flex items-center gap-2.5 pointer-events-none">
          <img src={logoImg} alt="Logo" className="w-6 h-6 rounded-md object-contain" />
          <span className="font-semibold text-sm tracking-wide">
            {SERVER_CONFIG.serverName}
          </span>
          <span className="text-[11px] px-2 py-0.5 rounded-full bg-white/5 text-slate-400">
            Fabric {SERVER_CONFIG.minecraftVersion}
          </span>
        </div>

        <div className="flex items-center gap-1">
          <button
            onClick={() => appWindow.minimize()}
            className="p-1.5 rounded-md hover:bg-white/10 text-slate-400 hover:text-white transition"
            title="Minimizar"
          >
            <Minus className="w-4 h-4" />
          </button>
          <button
            onClick={() => appWindow.close()}
            className="p-1.5 rounded-md hover:bg-rose-500/80 text-slate-400 hover:text-white transition"
            title="Cerrar"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      </header>

      {/* Main Content */}
      <div className="flex-1 flex overflow-hidden">
        {/* Sidebar */}
        <aside className="w-56 bg-[#0e111a] border-r border-white/5 p-4 flex flex-col justify-between">
          <div className="space-y-1.5">
            <button
              onClick={() => setTab("home")}
              className={`w-full flex items-center gap-2.5 px-3 py-2.5 rounded-lg text-sm font-medium transition ${
                tab === "home"
                  ? "bg-violet-600/20 text-violet-300 border border-violet-500/30"
                  : "text-slate-400 hover:bg-white/5 hover:text-slate-200"
              }`}
            >
              <Sparkles className="w-4 h-4" /> Inicio
            </button>
            <button
              onClick={() => setTab("settings")}
              className={`w-full flex items-center gap-2.5 px-3 py-2.5 rounded-lg text-sm font-medium transition ${
                tab === "settings"
                  ? "bg-violet-600/20 text-violet-300 border border-violet-500/30"
                  : "text-slate-400 hover:bg-white/5 hover:text-slate-200"
              }`}
            >
              <Settings className="w-4 h-4" /> Ajustes
            </button>
            <button
              onClick={() => setTab("logs")}
              className={`w-full flex items-center gap-2.5 px-3 py-2.5 rounded-lg text-sm font-medium transition ${
                tab === "logs"
                  ? "bg-violet-600/20 text-violet-300 border border-violet-500/30"
                  : "text-slate-400 hover:bg-white/5 hover:text-slate-200"
              }`}
            >
              <Terminal className="w-4 h-4" /> Consola
            </button>
            <button
              onClick={() =>
                invoke("open_game_folder", {
                  serverName: SERVER_CONFIG.serverName
                })
              }
              className="w-full flex items-center gap-2.5 px-3 py-2.5 rounded-lg text-sm font-medium text-slate-400 hover:bg-white/5 hover:text-slate-200 transition"
            >
              <FolderOpen className="w-4 h-4" /> Carpeta del juego
            </button>
          </div>

          {/* Account Box */}
          <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10">
            {account ? (
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2.5 min-w-0">
                  <img
                    src={`https://mc-heads.net/avatar/${account.username}/36`}
                    alt={account.username}
                    className="w-9 h-9 rounded-lg bg-slate-800"
                  />
                  <div className="min-w-0">
                    <p className="text-sm font-semibold truncate">{account.username}</p>
                    <p className="text-[11px] text-slate-400">
                      {account.mode === "microsoft" ? "Microsoft" : "Offline"}
                    </p>
                  </div>
                </div>
                <button
                  onClick={() => setAccount(null)}
                  className="p-1.5 rounded-md hover:bg-white/10 text-slate-400 hover:text-rose-400"
                  title="Cerrar sesión"
                >
                  <LogOut className="w-4 h-4" />
                </button>
              </div>
            ) : (
              <button
                onClick={() => setAuthModal(true)}
                className="w-full py-2 px-3 rounded-lg bg-violet-600 hover:bg-violet-500 text-sm font-medium flex items-center justify-center gap-2 transition"
              >
                <User className="w-4 h-4" /> Iniciar sesión
              </button>
            )}
          </div>
        </aside>

        {/* Body */}
        <main className="flex-1 p-6 overflow-y-auto flex flex-col justify-between bg-[radial-gradient(ellipse_at_top_right,_var(--tw-gradient-stops))] from-violet-900/20 via-[#0b0d14] to-[#0b0d14]">
          {tab === "home" && (
            <div className="space-y-5">
              {/* Hero Card */}
              <div className="p-6 rounded-2xl bg-gradient-to-br from-[#171b2d] to-[#111422] border border-white/10 shadow-xl">
                <div className="flex items-start justify-between gap-4">
                  <div>
                    <span className="inline-flex items-center gap-1.5 text-xs font-medium px-2.5 py-1 rounded-full bg-violet-500/15 text-violet-300 border border-violet-500/20 mb-3">
                      <ShieldCheck className="w-3.5 h-3.5" /> Modpack Sincronizado
                    </span>
                    <h1 className="text-2xl font-bold tracking-tight">
                      {SERVER_CONFIG.serverName}
                    </h1>
                    <p className="text-sm text-slate-400 mt-1">
                      {SERVER_CONFIG.serverTagline}
                    </p>
                  </div>

                  {/* Live Server Status */}
                  <div className="px-3.5 py-2.5 rounded-xl bg-black/30 border border-white/10 flex items-center gap-3">
                    {status?.online ? (
                      <Wifi className="w-4 h-4 text-emerald-400" />
                    ) : (
                      <WifiOff className="w-4 h-4 text-rose-400" />
                    )}
                    <div>
                      <p className="text-xs font-semibold">
                        {status?.online
                          ? `Online (${status.players_online}/${status.players_max})`
                          : "Servidor Offline"}
                      </p>
                      <p className="text-[11px] text-slate-400">
                        {SERVER_CONFIG.serverIp}
                        {status?.online ? ` • ${status.latency_ms}ms` : ""}
                      </p>
                    </div>
                    <button
                      onClick={refreshStatus}
                      disabled={loadingStatus}
                      className="p-1 text-slate-400 hover:text-white"
                      title="Actualizar estado"
                    >
                      <RefreshCw
                        className={`w-3.5 h-3.5 ${loadingStatus ? "animate-spin" : ""}`}
                      />
                    </button>
                  </div>
                </div>
              </div>

              {/* News Grid */}
              <div>
                <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400 mb-3">
                  Novedades del servidor
                </h2>
                <div className="grid grid-cols-2 gap-3.5">
                  {SERVER_CONFIG.news.map((item) => (
                    <div
                      key={item.id}
                      className="p-4 rounded-xl bg-white/[0.03] border border-white/10 hover:border-violet-500/30 transition"
                    >
                      <div className="flex items-center justify-between mb-2">
                        <span className="text-[10px] font-bold px-2 py-0.5 rounded bg-violet-500/20 text-violet-300">
                          {item.tag}
                        </span>
                        <span className="text-[11px] text-slate-500">{item.date}</span>
                      </div>
                      <h3 className="font-semibold text-sm">{item.title}</h3>
                      <p className="text-xs text-slate-400 mt-1.5 leading-relaxed">
                        {item.summary}
                      </p>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}

          {tab === "settings" && (
            <div className="space-y-5 max-w-lg">
              <h2 className="text-lg font-bold">Ajustes del Launcher</h2>

              <div className="p-4 rounded-xl bg-white/[0.03] border border-white/10 space-y-3">
                <div className="flex justify-between text-sm">
                  <span className="font-medium">Memoria RAM asignada</span>
                  <span className="text-violet-300 font-semibold">{settings.ramGb} GB</span>
                </div>
                <input
                  type="range"
                  min={2}
                  max={16}
                  step={1}
                  value={settings.ramGb}
                  onChange={(e) =>
                    setSettings({ ...settings, ramGb: Number(e.target.value) })
                  }
                  className="w-full accent-violet-500"
                />
                <p className="text-xs text-slate-400">
                  Recomendado para modpacks en Fabric 1.21.1: entre 4 GB y 8 GB.
                </p>
              </div>

              <label className="p-4 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between cursor-pointer">
                <div>
                  <p className="text-sm font-medium">Conectar automáticamente al servidor</p>
                  <p className="text-xs text-slate-400">
                    Entra directo a {SERVER_CONFIG.serverIp} al abrir Minecraft.
                  </p>
                </div>
                <input
                  type="checkbox"
                  checked={settings.autoConnect}
                  onChange={(e) =>
                    setSettings({ ...settings, autoConnect: e.target.checked })
                  }
                  className="w-4 h-4 accent-violet-500"
                />
              </label>

              <label className="p-4 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between cursor-pointer">
                <div>
                  <p className="text-sm font-medium">Cerrar launcher al iniciar el juego</p>
                  <p className="text-xs text-slate-400">
                    Ahorra memoria mientras juegas.
                  </p>
                </div>
                <input
                  type="checkbox"
                  checked={settings.closeOnLaunch}
                  onChange={(e) =>
                    setSettings({ ...settings, closeOnLaunch: e.target.checked })
                  }
                  className="w-4 h-4 accent-violet-500"
                />
              </label>
            </div>
          )}

          {tab === "logs" && (
            <div className="flex flex-col h-full">
              <div className="flex items-center justify-between mb-2">
                <h2 className="text-sm font-semibold text-slate-300">Registro de actividad</h2>
                <button
                  onClick={() => setLogs([])}
                  className="text-xs text-slate-400 hover:text-white"
                >
                  Limpiar
                </button>
              </div>
              <div className="flex-1 p-3 rounded-xl bg-black/50 border border-white/10 font-mono text-xs text-slate-300 overflow-y-auto space-y-1">
                {logs.length === 0 ? (
                  <p className="text-slate-500">Sin registros aún...</p>
                ) : (
                  logs.map((line, i) => <div key={i}>{line}</div>)
                )}
              </div>
            </div>
          )}

          {/* Bottom Play Bar */}
          <div className="pt-4 mt-4 border-t border-white/10 flex items-center gap-4">
            <div className="flex-1">
              <div className="flex justify-between text-xs mb-1.5">
                <span className="text-slate-300 font-medium truncate">
                  {progress.message}
                </span>
                <span className="text-slate-400">{Math.round(progress.percent)}%</span>
              </div>
              <div className="h-2 rounded-full bg-white/10 overflow-hidden">
                <div
                  className="h-full bg-gradient-to-r from-violet-500 to-fuchsia-500 transition-all duration-300"
                  style={{ width: `${progress.percent}%` }}
                />
              </div>
            </div>

            <button
              onClick={handlePlay}
              disabled={launching}
              className="px-8 py-3 rounded-xl bg-gradient-to-r from-violet-600 to-fuchsia-600 hover:from-violet-500 hover:to-fuchsia-500 disabled:opacity-50 font-bold text-sm tracking-wide flex items-center gap-2 shadow-lg shadow-violet-600/25 transition"
            >
              <Play className="w-4 h-4 fill-current" />
              {launching ? "INICIANDO..." : "JUGAR"}
            </button>
          </div>
        </main>
      </div>

      {/* Launching Animation Overlay */}
      {launching && (
        <div className="fixed inset-0 top-11 bg-[#0b0d14]/92 backdrop-blur-md flex flex-col items-center justify-center z-40 animate-fade-in">
          <div className="relative flex items-center justify-center mb-8">
            <div className="absolute w-44 h-44 rounded-full border-2 border-violet-500/40 animate-pulse-ring" />
            <div
              className="absolute w-44 h-44 rounded-full border-2 border-fuchsia-500/30 animate-pulse-ring"
              style={{ animationDelay: "0.9s" }}
            />
            <div className="absolute w-36 h-36 rounded-full bg-violet-600/20 blur-2xl" />
            <img
              src={logoImg}
              alt={SERVER_CONFIG.serverName}
              className="relative w-36 h-36 object-contain animate-float-logo"
            />
          </div>

          <div className="flex items-center gap-2.5 mb-4">
            <RefreshCw className="w-4 h-4 text-violet-400 animate-spin" />
            <p className="text-sm font-medium text-slate-200 tracking-wide">
              {progress.message}
            </p>
          </div>

          <div className="w-80 space-y-1.5">
            <div className="h-2 rounded-full bg-white/10 overflow-hidden">
              <div
                className="h-full bg-gradient-to-r from-violet-500 via-fuchsia-500 to-amber-400 transition-all duration-300"
                style={{ width: `${progress.percent}%` }}
              />
            </div>
            <p className="text-center text-xs text-slate-400 font-mono">
              {Math.round(progress.percent)}%
            </p>
          </div>
        </div>
      )}

      {/* Auth Modal */}
      {authModal && (
        <div className="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4 z-50">
          <div className="w-full max-w-md p-6 rounded-2xl bg-[#141826] border border-white/10 space-y-5">
            <div className="flex items-center justify-between">
              <h3 className="text-lg font-bold">Iniciar sesión</h3>
              <button
                onClick={() => {
                  setAuthModal(false);
                  setDeviceCode(null);
                }}
                className="text-slate-400 hover:text-white"
              >
                <X className="w-5 h-5" />
              </button>
            </div>

            {deviceCode ? (
              <div className="p-4 rounded-xl bg-violet-500/10 border border-violet-500/30 text-center space-y-2">
                <p className="text-sm text-slate-300">
                  Ingresa este código en la página de Microsoft que se abrió:
                </p>
                <p className="text-2xl font-mono font-bold tracking-widest text-violet-300">
                  {deviceCode.user_code}
                </p>
                <p className="text-xs text-slate-400">Esperando confirmación...</p>
              </div>
            ) : (
              <>
                <button
                  onClick={handleMicrosoftLogin}
                  disabled={authBusy}
                  className="w-full py-3 px-4 rounded-xl bg-[#2f2f2f] hover:bg-[#3a3a3a] border border-white/10 font-medium text-sm flex items-center justify-center gap-2.5 transition"
                >
                  <span className="w-4 h-4 grid grid-cols-2 gap-0.5">
                    <span className="bg-[#f25022]" />
                    <span className="bg-[#7fba00]" />
                    <span className="bg-[#00a4ef]" />
                    <span className="bg-[#ffb900]" />
                  </span>
                  Cuenta de Microsoft (Premium)
                </button>

                <div className="relative flex py-1 items-center">
                  <div className="flex-grow border-t border-white/10" />
                  <span className="flex-shrink mx-3 text-xs text-slate-500">o modo Offline</span>
                  <div className="flex-grow border-t border-white/10" />
                </div>

                <form onSubmit={handleOfflineLogin} className="space-y-3">
                  <input
                    type="text"
                    placeholder="Tu nickname de Minecraft"
                    value={offlineName}
                    onChange={(e) => setOfflineName(e.target.value)}
                    className="w-full px-3.5 py-2.5 rounded-xl bg-black/40 border border-white/10 text-sm focus:outline-none focus:border-violet-500"
                  />
                  <button
                    type="submit"
                    className="w-full py-2.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-sm font-semibold transition"
                  >
                    Entrar en modo No-Premium
                  </button>
                </form>
              </>
            )}

            {authError && (
              <p className="text-xs text-rose-400 bg-rose-500/10 border border-rose-500/20 p-2.5 rounded-lg">
                {authError}
              </p>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
