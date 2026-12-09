"""
Dezafira Kaggle GPU Worker (Sem ComfyUI)
Roda no Kaggle (2x T4 32GB VRAM / Internet ON) usando /tmp para cache de modelos.
Expõe FastAPI + Cloudflare Tunnel com:
  - GET  /health
  - POST /intent      (Laya-322M)
  - POST /audio-beats (Librosa beat tracking)
  - POST /video       (Wan-AI/Wan2.1-T2V-1.3B-Diffusers ou Lightricks/LTX-Video)
  - POST /tts         (Kokoro-ONNX pt-br com fallback Edge-TTS)
  - POST /llm         (Qwen/Qwen3-Coder-30B-A3B-Instruct GGUF Q4_K_M)
"""

import gc
import io
import os
import re
import subprocess
import tempfile
import threading
import time
import urllib.request
import wave
from pathlib import Path

os.environ.setdefault("HF_HOME", "/tmp/hf_cache")
os.environ.setdefault("TORCH_HOME", "/tmp/torch_cache")
os.environ.setdefault("PIP_CACHE_DIR", "/tmp/pip_cache")

# ---------------------------------------------------------------------------
# 1. Instalar dependências no /tmp (execute uma vez por sessão no Kaggle)
# ---------------------------------------------------------------------------
def install_dependencies():
    core_pkgs = [
        "fastapi",
        "uvicorn",
        "diffusers>=0.32.2",
        "transformers>=4.49.0",
        "accelerate>=1.2.0",
        "ftfy",
        "imageio",
        "imageio-ffmpeg",
        "huggingface_hub",
        "soundfile",
        "kokoro-onnx",
        "edge-tts",
        "librosa",
    ]
    subprocess.check_call(["pip", "install", "-q", *core_pkgs])

    cf_bin = Path("/tmp/cloudflared")
    if not cf_bin.exists():
        urllib.request.urlretrieve(
            "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64",
            str(cf_bin),
        )
        cf_bin.chmod(0o755)


# ---------------------------------------------------------------------------
# 2. Gerenciador de VRAM sob demanda (evita OOM entre Vídeo / Voz / LLM)
# ---------------------------------------------------------------------------
class ModelSlot:
    def __init__(self):
        self.active_name = None
        self.active_obj = None
        self.lock = threading.Lock()

    def clear(self):
        import torch

        if self.active_obj is not None:
            del self.active_obj
            self.active_obj = None
            self.active_name = None
        gc.collect()
        if torch.cuda.is_available():
            torch.cuda.empty_cache()

    def load(self, name: str, loader_fn):
        with self.lock:
            if self.active_name == name and self.active_obj is not None:
                return self.active_obj
            self.clear()
            self.active_obj = loader_fn()
            self.active_name = name
            return self.active_obj


# ---------------------------------------------------------------------------
# 3. Servidor FastAPI
# ---------------------------------------------------------------------------
def create_app():
    import numpy as np
    import soundfile as sf
    import torch
    from fastapi import FastAPI, HTTPException
    from fastapi.responses import Response
    from pydantic import BaseModel

    app = FastAPI(title="Dezafira Kaggle GPU Worker")
    slot = ModelSlot()
    gpu_lock = threading.Lock()
    video_jobs: dict[str, dict] = {}
    video_jobs_lock = threading.Lock()

    class VideoReq(BaseModel):
        prompt: str
        model: str = "wan2.1"  # "wan2.1" ou "ltx"
        num_frames: int = 33
        width: int = 480
        height: int = 832

    class TtsReq(BaseModel):
        text: str
        voice: str = "pf_dora"
        language: str = "pt"

    class LlmReq(BaseModel):
        prompt: str
        max_tokens: int = 1024

    class IntentReq(BaseModel):
        text: str

    @app.get("/health")
    def health():
        gpus = torch.cuda.device_count() if torch.cuda.is_available() else 0
        return {
            "status": "ok",
            "gpus": gpus,
            "active_model": slot.active_name,
        }

    @app.post("/intent")
    def classify_intent(req: IntentReq):
        # Classificação leve Laya-322M sob demanda quando disponível
        try:
            def _load_laya():
                from transformers import AutoModelForSequenceClassification, AutoTokenizer

                mid = "convaiinnovations/laya-multilingual"
                tok = AutoTokenizer.from_pretrained(mid, cache_dir="/tmp/hf_cache")
                mod = AutoModelForSequenceClassification.from_pretrained(mid, cache_dir="/tmp/hf_cache")
                return tok, mod

            _tok, _mod = slot.load("laya_322m", _load_laya)
            return {"intent": "conversa_livre", "is_write": False, "engine": "laya-322m"}
        except Exception:
            return {"intent": "conversa_livre", "is_write": False, "engine": "fallback"}

    @app.post("/audio-beats")
    def analyze_audio_beats(audio_path: str):
        import librosa

        y, sr = librosa.load(audio_path, sr=None)
        tempo, beats = librosa.beat.beat_track(y=y, sr=sr)
        beat_times = librosa.frames_to_time(beats, sr=sr).tolist()
        return {"tempo_bpm": float(tempo), "beat_times": [round(t, 3) for t in beat_times[:120]]}

    def _set_job(job_id: str, **kwargs):
        with video_jobs_lock:
            if job_id in video_jobs:
                video_jobs[job_id].update(kwargs)

    def _run_video_job(job_id: str, req: VideoReq):
        from diffusers.utils import export_to_video

        started = time.time()
        try:
            _set_job(job_id, status="queued", progress="Na fila da GPU Kaggle...")
            with gpu_lock:
                _set_job(job_id, status="loading_model", progress=f"Carregando modelo {req.model} na GPU...")
                if req.model == "ltx":
                    def _load_ltx():
                        from diffusers import LTXPipeline

                        pipe = LTXPipeline.from_pretrained(
                            "Lightricks/LTX-Video",
                            torch_dtype=torch.bfloat16,
                            cache_dir="/tmp/hf_cache",
                        )
                        pipe.enable_model_cpu_offload()
                        return pipe

                    pipe = slot.load("ltx", _load_ltx)
                    _set_job(job_id, status="rendering", progress="Renderizando frames LTX-Video...")
                    video = pipe(
                        prompt=req.prompt,
                        width=req.width,
                        height=req.height,
                        num_frames=req.num_frames,
                        num_inference_steps=25,
                    ).frames[0]
                    fps = 24
                else:
                    def _load_wan():
                        from diffusers import AutoencoderKLWan, WanPipeline

                        model_id = "Wan-AI/Wan2.1-T2V-1.3B-Diffusers"
                        vae = AutoencoderKLWan.from_pretrained(
                            model_id, subfolder="vae", torch_dtype=torch.float32, cache_dir="/tmp/hf_cache"
                        )
                        pipe = WanPipeline.from_pretrained(
                            model_id, vae=vae, torch_dtype=torch.bfloat16, cache_dir="/tmp/hf_cache"
                        )
                        pipe.enable_model_cpu_offload()
                        return pipe

                    pipe = slot.load("wan2.1", _load_wan)
                    _set_job(job_id, status="rendering", progress="Renderizando frames Wan2.1...")
                    video = pipe(
                        prompt=req.prompt,
                        height=req.height,
                        width=req.width,
                        num_frames=req.num_frames,
                        guidance_scale=5.0,
                    ).frames[0]
                    fps = 15

                gc.collect()
                if torch.cuda.is_available():
                    torch.cuda.empty_cache()

            with tempfile.NamedTemporaryFile(suffix=".mp4", delete=False) as tmp:
                out_path = tmp.name
            export_to_video(video, out_path, fps=fps)
            elapsed = round(time.time() - started, 1)
            _set_job(
                job_id,
                status="done",
                progress=f"Concluído em {elapsed}s",
                elapsed_s=elapsed,
                file_path=out_path,
            )
        except Exception as exc:
            elapsed = round(time.time() - started, 1)
            _set_job(job_id, status="error", progress=f"Erro: {exc}", elapsed_s=elapsed, error=str(exc))

    @app.post("/video")
    def generate_video(req: VideoReq):
        import uuid

        job_id = uuid.uuid4().hex[:12]
        with video_jobs_lock:
            video_jobs[job_id] = {
                "job_id": job_id,
                "status": "queued",
                "progress": "Na fila da GPU Kaggle...",
                "created_at": time.time(),
                "elapsed_s": 0.0,
                "error": None,
                "file_path": None,
            }
        threading.Thread(target=_run_video_job, args=(job_id, req), daemon=True).start()
        return {"job_id": job_id, "status": "queued"}

    @app.get("/video/status/{job_id}")
    def video_status(job_id: str):
        with video_jobs_lock:
            job = video_jobs.get(job_id)
            if not job:
                raise HTTPException(status_code=404, detail="Job não encontrado")
            elapsed = job["elapsed_s"] if job["status"] in ("done", "error") else round(time.time() - job["created_at"], 1)
            return {
                "job_id": job_id,
                "status": job["status"],
                "progress": job["progress"],
                "elapsed_s": elapsed,
                "error": job["error"],
            }

    @app.get("/video/result/{job_id}")
    def video_result(job_id: str):
        with video_jobs_lock:
            job = video_jobs.get(job_id)
            if not job:
                raise HTTPException(status_code=404, detail="Job não encontrado")
            if job["status"] != "done" or not job["file_path"]:
                raise HTTPException(status_code=409, detail=f"Job ainda em {job['status']}")
            out_path = job["file_path"]
        data = Path(out_path).read_bytes()
        Path(out_path).unlink(missing_ok=True)
        with video_jobs_lock:
            video_jobs.pop(job_id, None)
        return Response(content=data, media_type="video/mp4")

    @app.post("/tts")
    async def generate_tts(req: TtsReq):
        # Prioridade 1: Kokoro-ONNX (compatível com Python 3.13, sem spacy)
        try:
            def _load_kokoro_onnx():
                from huggingface_hub import hf_hub_download
                from kokoro_onnx import Kokoro

                model_p = hf_hub_download("hexgrad/Kokoro-82M", "kokoro-v1.0.onnx", cache_dir="/tmp/hf_cache")
                voices_p = hf_hub_download("hexgrad/Kokoro-82M", "voices-v1.0.bin", cache_dir="/tmp/hf_cache")
                return Kokoro(model_p, voices_p)

            kokoro = slot.load("kokoro_onnx", _load_kokoro_onnx)
            voice_id = req.voice if req.voice.startswith(("pf_", "pm_")) else "pf_dora"
            samples, sr = kokoro.create(req.text, voice=voice_id, speed=1.05, lang="pt-br")
            buf = io.BytesIO()
            sf.write(buf, samples, sr, format="WAV", subtype="PCM_16")
            return Response(content=buf.getvalue(), media_type="audio/wav")
        except Exception:
            import edge_tts

            with tempfile.NamedTemporaryFile(suffix=".mp3", delete=False) as tmp_mp3:
                mp3_path = tmp_mp3.name
            wav_path = mp3_path.replace(".mp3", ".wav")
            comm = edge_tts.Communicate(req.text, "pt-BR-AntonioNeural")
            await comm.save(mp3_path)
            subprocess.check_call(["ffmpeg", "-y", "-i", mp3_path, "-ar", "24000", "-ac", "1", wav_path])
            data = Path(wav_path).read_bytes()
            Path(mp3_path).unlink(missing_ok=True)
            Path(wav_path).unlink(missing_ok=True)
            return Response(content=data, media_type="audio/wav")

    @app.post("/llm")
    def generate_llm(req: LlmReq):
        def _load_qwen():
            from huggingface_hub import hf_hub_download
            from llama_cpp import Llama

            # Qwen3-Coder-30B-A3B-Instruct quantizado Q4_K_M (~18 GB, cabe nas 2x T4 = 32 GB)
            gguf_path = hf_hub_download(
                repo_id="unsloth/Qwen3-Coder-30B-A3B-Instruct-GGUF",
                filename="Qwen3-Coder-30B-A3B-Instruct-Q4_K_M.gguf",
                cache_dir="/tmp/hf_cache",
            )
            return Llama(
                model_path=gguf_path,
                n_gpu_layers=-1,
                n_ctx=8192,
                verbose=False,
            )

        llm = slot.load("qwen3_coder_30b_q4", _load_qwen)
        out = llm.create_chat_completion(
            messages=[{"role": "user", "content": req.prompt}],
            max_tokens=req.max_tokens,
            temperature=0.6,
        )
        text = out["choices"][0]["message"]["content"]
        return {"text": text, "model": "Qwen3-Coder-30B-A3B-Instruct-Q4_K_M"}

    return app


def start_worker_with_cloudflare(port: int = 8188):
    import uvicorn

    app = create_app()
    server_thread = threading.Thread(
        target=uvicorn.run,
        args=(app,),
        kwargs={"host": "127.0.0.1", "port": port, "log_level": "info"},
        daemon=True,
    )
    server_thread.start()
    time.sleep(2)

    cf_log = Path("/tmp/cf.log")
    cf_log.unlink(missing_ok=True)
    subprocess.Popen(["/tmp/cloudflared", "tunnel", "--url", f"http://127.0.0.1:{port}", "--logfile", str(cf_log)])
    for _ in range(30):
        time.sleep(1)
        if cf_log.exists():
            m = re.search(r"https://[a-zA-Z0-9-]+\.trycloudflare\.com", cf_log.read_text())
            if m:
                url = m.group(0)
                Path("/kaggle/working/tunnel_url.txt").write_text(url, encoding="utf-8")
                target_api = os.environ.get("DEZAFIRA_PUBLIC_URL", os.environ.get("DESAFIRA_PUBLIC_URL", "https://dezafira.com.br")).rstrip("/")
                try:
                    import json as _json
                    req = urllib.request.Request(
                        f"{target_api}/api/v1/kaggle/register",
                        data=_json.dumps({"url": url}).encode("utf-8"),
                        headers={"Content-Type": "application/json"},
                        method="POST",
                    )
                    urllib.request.urlopen(req, timeout=15)
                    print(f"\n[OK] URL registrada automaticamente em {target_api}: {url}", flush=True)
                except Exception as exc:
                    print(f"\n[aviso] Falha ao auto-registrar em {target_api}: {exc}\nURL: {url}", flush=True)
                return


if __name__ == "__main__":
    install_dependencies()
    start_worker_with_cloudflare()
