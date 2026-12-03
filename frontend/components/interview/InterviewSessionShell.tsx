"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import { env } from "@/lib/env";

interface TranscriptTurn {
  turn_index: number;
  question: string;
  answer?: string | null;
  score?: number | null;
  feedback?: string | null;
}

interface SessionSnapshot {
  id: string;
  status: string;
  remaining_seconds: number;
  current_question?: string | null;
  transcript: TranscriptTurn[];
}

interface SpeechRecognitionInstance {
  continuous: boolean;
  interimResults: boolean;
  lang: string;
  onresult: ((event: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null;
  onerror: ((event: { error: string }) => void) | null;
  start: () => void;
  stop: () => void;
}

export function InterviewSessionShell() {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const wsRef = useRef<WebSocket | null>(null);
  const pcRef = useRef<RTCPeerConnection | null>(null);
  const reconnectAttemptRef = useRef(0);
  const recognitionRef = useRef<SpeechRecognitionInstance | null>(null);

  const [sessionId, setSessionId] = useState("");
  const [wsStatus, setWsStatus] = useState<"disconnected" | "connecting" | "connected">("disconnected");
  const [micEnabled, setMicEnabled] = useState(true);
  const [camEnabled, setCamEnabled] = useState(true);
  const [recordingConsent, setRecordingConsent] = useState(false);
  const [voiceOutputEnabled, setVoiceOutputEnabled] = useState(true);
  const [isListening, setIsListening] = useState(false);

  const [session, setSession] = useState<SessionSnapshot | null>(null);
  const [draftAnswer, setDraftAnswer] = useState("");
  const [error, setError] = useState<string | null>(null);

  const speakText = useCallback(
    (text: string) => {
      if (!voiceOutputEnabled || typeof window === "undefined" || !("speechSynthesis" in window)) {
        return;
      }
      window.speechSynthesis.cancel();
      const utterance = new SpeechSynthesisUtterance(text);
      utterance.rate = 1.0;
      window.speechSynthesis.speak(utterance);
    },
    [voiceOutputEnabled]
  );

  // Initialize local camera + microphone preview
  const startMedia = async () => {
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ video: true, audio: true });
      streamRef.current = stream;
      if (videoRef.current) {
        videoRef.current.srcObject = stream;
      }
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unable to access camera or microphone");
    }
  };

  const toggleMic = () => {
    const next = !micEnabled;
    setMicEnabled(next);
    streamRef.current?.getAudioTracks().forEach((track) => {
      track.enabled = next;
    });
  };

  const toggleCam = () => {
    const next = !camEnabled;
    setCamEnabled(next);
    streamRef.current?.getVideoTracks().forEach((track) => {
      track.enabled = next;
    });
  };

  const handleConsentChange = (consented: boolean) => {
    setRecordingConsent(consented);
    if (wsRef.current?.readyState === WebSocket.OPEN) {
      wsRef.current.send(JSON.stringify({ type: "recording_consent", consented }));
    }
  };

  // Connect WebSocket with exponential backoff reconnection
  const connectWebSocket = useCallback(() => {
    if (!sessionId.trim()) {
      setError("Enter a valid mock interview session ID to connect.");
      return;
    }

    const token =
      typeof window !== "undefined" ? localStorage.getItem("interviewiq_token") ?? "" : "";
    const wsBase = env.apiUrl.replace(/^http/, "ws");
    const url = `${wsBase}/api/mock-interview/${encodeURIComponent(sessionId.trim())}/ws?token=${encodeURIComponent(token)}`;

    setWsStatus("connecting");
    const ws = new WebSocket(url);
    wsRef.current = ws;

    ws.onopen = () => {
      reconnectAttemptRef.current = 0;
      setWsStatus("connected");
      setError(null);
    };

    ws.onmessage = (event) => {
      try {
        const msg = JSON.parse(event.data);
        if (msg.type === "session_ready") {
          setSession(msg.session);
          if (msg.session?.current_question) {
            speakText(msg.session.current_question);
          }
          // Configure RTCPeerConnection with server-provided STUN/TURN ICE servers
          pcRef.current?.close();
          const pc = new RTCPeerConnection({ iceServers: msg.ice_servers ?? [] });
          streamRef.current?.getTracks().forEach((track) => {
            if (streamRef.current) pc.addTrack(track, streamRef.current);
          });
          pc.onicecandidate = (e) => {
            if (e.candidate && ws.readyState === WebSocket.OPEN) {
              ws.send(JSON.stringify({ type: "ice_candidate", candidate: e.candidate }));
            }
          };
          pcRef.current = pc;
        } else if (msg.type === "ai_response") {
          setSession(msg.session);
          if (msg.session?.current_question) {
            speakText(msg.session.current_question);
          }
        } else if (msg.type === "error") {
          setError(msg.message);
        }
      } catch {
        // Ignore malformed frames
      }
    };

    ws.onclose = () => {
      setWsStatus("disconnected");
      const attempt = reconnectAttemptRef.current;
      if (attempt < 4 && sessionId.trim()) {
        const delayMs = Math.min(1000 * 2 ** attempt, 16000);
        reconnectAttemptRef.current += 1;
        setTimeout(() => {
          connectWebSocket();
        }, delayMs);
      }
    };

    ws.onerror = () => {
      setError("WebSocket connection error. Retrying...");
    };
  }, [sessionId, speakText]);

  // Heartbeat ping every 25s
  useEffect(() => {
    const timer = setInterval(() => {
      if (wsRef.current?.readyState === WebSocket.OPEN) {
        wsRef.current.send(JSON.stringify({ type: "ping" }));
      }
    }, 25000);
    return () => clearInterval(timer);
  }, []);

  // Cleanup on unmount
  useEffect(() => {
    return () => {
      wsRef.current?.close();
      pcRef.current?.close();
      streamRef.current?.getTracks().forEach((t) => t.stop());
      recognitionRef.current?.stop();
    };
  }, []);

  const toggleSpeechToText = () => {
    if (isListening) {
      recognitionRef.current?.stop();
      setIsListening(false);
      return;
    }

    const SpeechRecognitionCtor =
      (window as unknown as Record<string, unknown>).SpeechRecognition ||
      (window as unknown as Record<string, unknown>).webkitSpeechRecognition;

    if (typeof SpeechRecognitionCtor !== "function") {
      setError("Browser SpeechRecognition is unavailable; use the text box below.");
      return;
    }

    const recognition = new (SpeechRecognitionCtor as new () => SpeechRecognitionInstance)();
    recognition.continuous = true;
    recognition.interimResults = false;
    recognition.lang = "en-US";
    recognition.onresult = (event) => {
      const last = event.results[event.results.length - 1];
      const text = last?.[0]?.transcript ?? "";
      if (text) {
        setDraftAnswer((prev) => `${prev} ${text}`.trim());
      }
    };
    recognition.onerror = (e) => {
      setError(`Speech recognition error: ${e.error}`);
      setIsListening(false);
    };
    recognition.start();
    recognitionRef.current = recognition;
    setIsListening(true);
  };

  const sendAnswer = () => {
    if (!draftAnswer.trim()) return;
    if (wsRef.current?.readyState !== WebSocket.OPEN) {
      setError("Connect to an active interview session first.");
      return;
    }
    wsRef.current.send(
      JSON.stringify({ type: "candidate_transcript", text: draftAnswer.trim() })
    );
    setDraftAnswer("");
  };

  return (
    <div className="space-y-6">
      {/* Privacy & Consent Notice */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 text-xs text-slate-300">
        <p>
          Audio/video streams stay peer-to-peer via WebRTC and are never sent to third parties or
          recorded without your explicit consent. Interview evaluation is based strictly on your
          spoken/written answers—never on facial expressions.
        </p>
      </div>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
        {/* Candidate Video & Media Controls */}
        <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-5 lg:col-span-5">
          <div className="overflow-hidden rounded-lg border border-slate-800 bg-black">
            <video
              ref={videoRef}
              autoPlay
              muted
              playsInline
              className="aspect-video w-full object-cover"
            />
          </div>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={startMedia}
              className="rounded-lg bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-indigo-500"
            >
              Enable Camera & Mic
            </button>
            <button
              type="button"
              onClick={toggleMic}
              className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs text-slate-200"
            >
              {micEnabled ? "Mute Mic" : "Unmute Mic"}
            </button>
            <button
              type="button"
              onClick={toggleCam}
              className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs text-slate-200"
            >
              {camEnabled ? "Turn Off Camera" : "Turn On Camera"}
            </button>
          </div>

          <div className="space-y-2 border-t border-slate-800 pt-3 text-xs text-slate-300">
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={recordingConsent}
                onChange={(e) => handleConsentChange(e.target.checked)}
              />
              I explicitly consent to session recording
            </label>
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={voiceOutputEnabled}
                onChange={(e) => setVoiceOutputEnabled(e.target.checked)}
              />
              Enable AI Interviewer Voice (Text-to-Speech)
            </label>
          </div>
        </div>

        {/* Signaling & Live Interview Conversation */}
        <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/60 p-5 lg:col-span-7">
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={sessionId}
              onChange={(e) => setSessionId(e.target.value)}
              placeholder="Mock Interview Session ID"
              className="flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm text-slate-100"
            />
            <button
              type="button"
              onClick={connectWebSocket}
              className="rounded-lg bg-emerald-600 px-4 py-1.5 text-sm font-medium text-white hover:bg-emerald-500"
            >
              {wsStatus === "connected" ? "Connected" : "Connect"}
            </button>
          </div>

          {error && (
            <div className="rounded-lg border border-rose-500/40 bg-rose-950/60 p-3 text-xs text-rose-200">
              {error}
            </div>
          )}

          {session?.current_question && (
            <div className="rounded-lg border border-indigo-500/30 bg-indigo-950/20 p-4">
              <div className="text-xs font-semibold uppercase tracking-wider text-indigo-300">
                Current AI Question
              </div>
              <p className="mt-1 text-sm text-white">{session.current_question}</p>
            </div>
          )}

          <div className="space-y-2">
            <textarea
              value={draftAnswer}
              onChange={(e) => setDraftAnswer(e.target.value)}
              rows={4}
              placeholder="Speak via Speech-to-Text or type your response..."
              className="w-full rounded-lg border border-slate-700 bg-slate-950 p-3 text-sm text-slate-100"
            />
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={toggleSpeechToText}
                className="rounded-lg border border-slate-700 bg-slate-800 px-3.5 py-1.5 text-xs font-medium text-slate-200"
              >
                {isListening ? "Stop Speech-to-Text" : "Start Speech-to-Text"}
              </button>
              <button
                type="button"
                onClick={sendAnswer}
                className="rounded-lg bg-indigo-600 px-4 py-1.5 text-xs font-medium text-white hover:bg-indigo-500"
              >
                Submit Response
              </button>
            </div>
          </div>

          {session?.transcript && session.transcript.length > 0 && (
            <div className="space-y-2 border-t border-slate-800 pt-3">
              <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                Conversation History
              </h3>
              <div className="max-h-48 space-y-2 overflow-y-auto text-xs">
                {session.transcript.map((t) => (
                  <div key={t.turn_index} className="rounded bg-slate-950 p-2.5 text-slate-300">
                    <div className="font-semibold text-white">Q: {t.question}</div>
                    {t.answer && <div className="mt-1 text-slate-300">A: {t.answer}</div>}
                    {t.feedback && (
                      <div className="mt-1 text-emerald-300">
                        Score: {t.score}/100 — {t.feedback}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
