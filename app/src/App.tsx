import { useEffect, useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./design.css";

// Espelha claude_usage_core::Report (serde)
type Win = { utilization: number | null; resets_at: string | null };
type Usage = { five_hour: Win | null; seven_day: Win | null };
type Report = { subscription: string | null; source: string; usage: Usage };

const POLL_MS = 90_000;       // intervalo normal entre leituras
const POLL_MS_ERR = 300_000;  // backoff quando dá erro/429 (5 min)
const ALERT_AT = 90; // % — barra/numero ficam vermelhos a partir daqui (do design)
const FILL = "#2b2d31";
const ALERT = "#d92d20";

const fillFor = (util: number | null) => (util != null && util >= ALERT_AT ? ALERT : FILL);

function fmtReset(iso: string | null): string {
  if (!iso) return "—";
  const when = new Date(iso);
  const diffMin = Math.max(0, Math.round((when.getTime() - Date.now()) / 60000));
  const d = Math.floor(diffMin / 1440);
  const h = Math.floor((diffMin % 1440) / 60);
  const m = diffMin % 60;
  const rel = [d ? `${d}d` : "", h ? `${h}h` : "", `${m}m`].filter(Boolean).join(" ");
  const hh = when.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  return `reseta em ${rel} · ${hh}`;
}

function Spark({ size = 14, color = "currentColor" }: { size?: number; color?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden style={{ display: "block" }}>
      <path
        d="M12 2.5 L13.4 9.2 L20 6.6 L15.1 11.8 L22 13.2 L15.1 14.6 L18 21 L12 16.8 L6 21 L8.9 14.6 L2 13.2 L8.9 11.8 L4 6.6 L10.6 9.2 Z"
        fill={color}
        opacity="0.92"
      />
    </svg>
  );
}

function ResetIcon() {
  return (
    <svg width="13" height="13" viewBox="0 0 24 24" fill="none" aria-hidden>
      <path d="M21 12a9 9 0 1 1-2.64-6.36M21 4v5h-5" stroke="#8a8d95" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

function WindowSection({ label, win }: { label: string; win: Win | null }) {
  const util = win?.utilization ?? null;
  const c = fillFor(util);
  return (
    <div className="win">
      <div className="win-top">
        <span className="win-label">{label}</span>
        <span className="win-pct" style={{ color: c }}>
          {util == null ? "—" : `${util.toLocaleString("pt-BR", { maximumFractionDigits: 1 })}%`}
        </span>
      </div>
      <div className="bar">
        <span style={{ width: `${Math.min(100, util ?? 0)}%`, background: c }} />
      </div>
      <div className="reset-chip">
        <ResetIcon />
        {fmtReset(win?.resets_at ?? null)}
      </div>
    </div>
  );
}

function App() {
  const [report, setReport] = useState<Report | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [updated, setUpdated] = useState<Date | null>(null);
  const [needsLogin, setNeedsLogin] = useState(false);
  const [loggingIn, setLoggingIn] = useState(false);

  const load = useCallback(async (force = false): Promise<boolean> => {
    setLoading(true);
    try {
      const r = await invoke<Report>("get_usage", { forceRefresh: force });
      setReport(r);
      setError(null);
      setNeedsLogin(false);
      setUpdated(new Date());
      // atualiza o ícone da bandeja com a % da janela de 5h
      invoke("update_tray", { pct: r.usage.five_hour?.utilization ?? null }).catch(() => {});
      return true;
    } catch (e) {
      const msg = String(e);
      if (msg.includes("nenhuma credencial")) {
        setNeedsLogin(true);
        setError(null);
        invoke("update_tray", { pct: null }).catch(() => {});
      } else if (msg.includes("429")) {
        setError("limite de requisições — aguardando");
      } else {
        setError(msg);
      }
      // NÃO limpa o report: mantém o último valor bom na tela
      return false;
    } finally {
      setLoading(false);
    }
  }, []);

  const doLogin = useCallback(async () => {
    setLoggingIn(true);
    setError(null);
    try {
      await invoke("login");
      setNeedsLogin(false);
      await load();
    } catch (e) {
      setError(String(e));
    } finally {
      setLoggingIn(false);
    }
  }, [load]);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    let cancelled = false;
    const tick = async () => {
      const ok = await load();
      if (cancelled) return;
      // sucesso → 90s; erro/429 → recua pra 5min (não martela o limite)
      timer = setTimeout(tick, ok ? POLL_MS : POLL_MS_ERR);
    };
    tick();
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [load]);

  // ----- tela de login (Model B: sem Claude Code) -----
  if (needsLogin) {
    return (
      <div className="flyout" style={{ alignItems: "center", justifyContent: "center", textAlign: "center" }}>
        <Spark size={26} color="#3a3c41" />
        <div style={{ fontSize: 15, fontWeight: 640, marginTop: 12 }}>Entrar na sua conta Claude</div>
        <div style={{ fontSize: 12, color: "var(--ink-2)", margin: "6px 0 16px", maxWidth: 240 }}>
          Nenhuma credencial encontrada. Faça login para ver o uso da assinatura.
        </div>
        <button
          onClick={doLogin}
          disabled={loggingIn}
          style={{
            background: "#2b2d31",
            color: "#fff",
            border: "none",
            borderRadius: 9,
            padding: "9px 16px",
            fontSize: 13,
            fontWeight: 600,
            cursor: loggingIn ? "default" : "pointer",
            opacity: loggingIn ? 0.7 : 1,
          }}
        >
          {loggingIn ? "Abrindo o navegador…" : "Entrar com a Anthropic"}
        </button>
        {loggingIn && (
          <div style={{ fontSize: 11, color: "var(--ink-2)", marginTop: 10 }}>
            Conclua o login na aba que abriu.
          </div>
        )}
        {error && <div style={{ color: ALERT, fontSize: 12, marginTop: 10 }}>{error}</div>}
      </div>
    );
  }

  return (
    <div className="flyout">
      <div className="flyout-head">
        <Spark size={15} color="#3a3c41" />
        <div>
          <div className="flyout-title">Claude · assinatura</div>
          <div className="flyout-sub">plano {report?.subscription ?? "—"}</div>
        </div>
        <button
          className={"btn-refresh" + (loading ? " spin" : "")}
          onClick={() => load(true)}
          disabled={loading}
          title="Atualizar agora"
        >
          <ResetIcon />
        </button>
      </div>

      {report ? (
        <>
          <WindowSection label="Sessão (5 h)" win={report.usage.five_hour} />
          <div className="divider" />
          <WindowSection label="Semana (7 d)" win={report.usage.seven_day} />
        </>
      ) : error ? (
        <p style={{ color: ALERT, fontSize: 13 }}>Erro: {error}</p>
      ) : (
        <p style={{ color: "var(--ink-2)", fontSize: 13 }}>carregando…</p>
      )}

      <div className="foot">
        <span>{updated ? `atualizado ${updated.toLocaleTimeString()}` : ""}</span>
        {error && report && (
          <span style={{ float: "right", color: ALERT }}>
            ⚠ {error.includes("limite") ? "limite — repetindo" : "erro — repetindo"}
          </span>
        )}
      </div>
    </div>
  );
}

export default App;
