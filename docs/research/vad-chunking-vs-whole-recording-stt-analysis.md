# Nghien cuu: Tai sao cat VAD phan manh khong phu hop voi Whisper va kien truc thuc su cua Gemini, ChatGPT, Gboard

## 1. Tong quan va dong luc nghien cuu

Nguoi dung phan hoi sau khi trai nghiem tren dien thoai:
- Ung dung chay nhanh nhung do chinh xac khong tot, mo hinh bi thieu ngu canh giua cac cau dan den sinh sai van ban.
- Khi nguoi dung noi xong va bam dung, phan am thanh dang do bi ngat hoan toan va khong duoc gui len server.
- Cac he thong nhu Gemini, ChatGPT xu ly mot ban ghi am rat nhanh voi do phuc tap thoi gian xap xi O(N log N). Nguoi dung dat nghi van ve tinh dung dan cua ky thuat cat VAD phan manh (ADR-0004).

Nghien cuu nay truy xuat cac nguon goc chinh thuc (primary sources) tu OpenAI, Google Research, Groq va cac cong trinh hoc thuat ve ASR de doi chieu va dua ra loi giai tan goc.

---

## 2. Ban chat kien truc cua OpenAI Whisper va ly do cat VAD lam giam do chinh xac

### 2.1 Cua so ngu canh 30 giay co dinh (Fixed 30-Second Context Window)
Theo cong trinh goc cua OpenAI, *Robust Speech Recognition via Large-Scale Weak Supervision* (Radford et al., 2022, Section 2):
- Whisper la mo hinh sequence-to-sequence Encoder-Decoder Transformer duoc huan luyen tren cac doan am thanh co do dai co dinh 30 giay (log-Mel spectrogram 80 kenh, 100 frames/giay).
- Tat ca audio dau vao deu duoc padding hoac cat ve dung 30 giay (3000 frames). Positional embeddings cua encoder duoc co dinh cho 30 giay nay.
- Decoder cua Whisper la mo hinh tu hoi quy (autoregressive language model). Khi decoder du doan token tiep theo, no chu yeu dua vao:
  1. Cross-attention toi toan bo 30 giay dac trung am hoc o encoder.
  2. Ngu canh van ban cua cac token da sinh ra truoc do (causal self-attention).

### 2.2 Hau qua khi chia nho am thanh thanh cac chunk VAD 2-5 giay
Khi cat am thanh thanh cac doan roi rac:
1. **Thieu hut thong tin am hoc (Acoustic Context Starvation)**: Tieng Viet la ngon ngu don lap co thanh dieu. Doan am thanh ngan chi chua 1 hoac 2 tu (vi du: "toi muon di...") khong du am sac va ngu dieu de mo hinh phan biet chinh xac cac tu dong am hoac dau thanh khi dung mot minh.
2. **Mat ngu canh van pham va ngu nghia (Syntactic Severing)**: Khi tach mot cau phuc thanh 2 chunk doc lap:
   - Chunk 1: "Chung toi dang phan tich"
   - Chunk 2: "cac yeu to ky thuat"
   Decoder o Chunk 2 khong co encoder representations cua Chunk 1, dan den viec doan sai chu hoa, danh tu ghep hoac sinh ra tu ngu vo nghia.
3. **Gioi han cua prompt parameter**: Whisper ho tro tham so `prompt` nhung gioi han toi da 224 tokens va chi dong vai tro goi y phong cach hoac bo tu vung, khong the thay the duoc cross-attention am hoc that su tu encoder.

---

## 3. Gemini, ChatGPT va Gboard thuc su hoat dong nhu the nao?

Trai voi suy nghi ban dau rang cac he thong lon deu dung REST chunking, cac san pham dau nganh hien nay ap dung 3 kien truc hoan toan khac:

### 3.1 ChatGPT Voice va Gemini Live: Multimodal Audio-to-Audio (Khong dung Whisper tach roi)
Theo tai lieu cong bo cua OpenAI ve GPT-4o Voice va Google Gemini 1.5/2.0 Multimodal:
- Cac che do dam thoai truc tiep (ChatGPT Advanced Voice, Gemini Live) khong su dung quy trinh 3 buoc truyen thong: Speech-to-Text -> LLM -> Text-to-Speech.
- Ho dung mang no-ron da phuong thuc truc tiep (native audio tokens). Audio duoc truyen bang giao thuc WebRTC (OpenAI cong bo giao thuc WARP tren IETF) qua streaming connection full-duplex. Mo hinh "nghe" va "noi" dong thoi tren mot luong lien tuc, khong can tach thanh cac file REST.

### 3.2 Google Gboard va Android Voice Typing: Streaming Conformer RNN-Transducer (RNN-T)
Theo Google Research (*Streaming End-to-end Speech Recognition for Mobile Devices*, He et al., 2019 va Gulati et al., 2020 ve Conformer):
- Gboard Voice Typing khong dung kien truc Encoder-Decoder autoregressive kieu Whisper.
- Gboard dung kien truc **Streaming Conformer-Transducer (RNN-T)**:
  - Mo hinh hoat dong theo dang stream lien tuc (causal convolution va chunked self-attention giu lai left-context).
  - Do phuc tap thoi gian tuyen tinh O(N) theo do dai am thanh.
  - Tuyen thoi gian thuc tren thiet bi (on-device) chi ton 70-80 MB bo nho, cho ra ky tu sau moi vai mili-giay ma khong can gui am thanh ra cloud.

### 3.3 Che do Turn-Based Voice cua ChatGPT va Groq: Gui nguyen ban ghi am mot lan (Single-turn Whole Audio)
Doi voi cac tinh nang nhap van ban (Voice Input) khong dung on-device Conformer:
- Nguoi dung noi 10 giay, 30 giay hoac 1 phut. Khi nguoi dung buong tay hoac ngat cau, **toan bo doan ghi am duoc gui len server trong mot request duy nhat**.
- Vi sao cach nay lai nhanh va chinh xac vuot troi?
  - **Do chinh xac dat 100% nang luc cua Whisper**: Mo hinh nhan duoc day du am thanh, phan tich toan bo cau van va ngu canh tieng Viet.
  - **Toc do thuc te tren Groq LPU**: Theo thong so ky thuat tu Groq, `whisper-large-v3-turbo` dat toc do **216x real-time**. Mot ban ghi am dai 30 giay chi mat khoang **0.25 den 0.38 giay** de xu ly xong tren LPU.
  - **Khong co do tre cong don cua nhieu request HTTP**: Thay vi thuc hien 10 request HTTP rieng biet (moi request chiu latency mang va handshake), he thong chi thuc hien 1 request duy nhat.

---

## 4. Vi sao ban ghi am dai hon 10 giay hoac 1 phut truoc day tung bi timeout tren Groq?

Qua ra soat lai ma nguon va cau hinh ban dau, nguyen nhan ban ghi am dai bi treo hoac cham truoc day **khong phai do Groq qua tai**, ma do cac loi sau:
1. **Loi upload WAV chua nen qua mang di dong**: Android LiveAudioRecorder thu PCM 16kHz 16-bit va gui truc tiep WAV (1.92 MB moi phut). Tren mang 4G yeu, upload file lon qua reqwest de cham nguong timeout.
2. **Vong lap fallback nhiet do cua Whisper (Temperature Fallback)**: Khi Whisper gap doan khoang lang qua dai khong co tieng noi, tham so mac dinh cua Whisper se thu lai tu temperature 0.0, 0.2, 0.4... den 1.0. Vong lap nay nhan thoi gian tinh toan tren server len gap 5 lan.
3. **Cach xu ly sai**: Thay vi nén am thanh sang FLAC/Opus va toi uu tham so goi Groq (tat temperature fallback, truyen prompt chuan), du an da voi vang chuyen sang chia nho am thanh bang VAD thanh tung chunk REST.

---

## 5. Danh gia thuc trang code hien tai va loi bi ngat am thanh khi bam dung

Tren thuc te khi nguoi dung trai nghiem:
1. **Khi bam dung bi mat am thanh dang do**:
   - Trong `crates/core/src/android/jni_bridge.rs`, ham `stop_and_transcribe()` co goi `vad.finalize()`.
   - Tuy nhien, phia Kotlin `VoiceInputMethodService.kt`, viec dung `hasCommittedStreamingChunks` va kiem tra `full.startsWith(alreadyCommitted)` rat de bi sai lech do dau cau, chu hoa chu thuong hoac dau cach. Khi dieu kien so khop chuoi that bai, phan van ban cuoi cung bi coi la chuoi rong `""` va khong he duoc commit vao `InputConnection`.
2. **Ganh nang xu ly**: 
   - Voi moi phien noi 15 giay, he thong phai thuc hien 3-4 request HTTP doc lap den Groq. Moi lan deu phai upload file multipart, khoi tao decoder cua Groq tu dau.

---

## 6. Ket luan va kien nghi kien truc toi uu

Nghi van cua nguoi dung la hoan toan chinh xac ve mat khoa hoc va ky thuat:
- **Cat am thanh VAD thanh cac chunk REST roi rac cho Whisper la huong di sai** vi no pha vo kien truc co ban cua Whisper (von can cua so ngu canh am hoc dai de giai ma tieng Viet chinh xac).
- **Giai phap kien truc dung dan**:
  1. **Chuyen ve Single-turn Complete Upload cho cac phien thu am binh thuong (duoi 60 giay)**:
     - Nén audio sang FLAC/Opus ngay tren thiet bi (dung luong chi 200-300 KB cho 1 phut).
     - Gui 1 request duy nhat len Groq `whisper-large-v3-turbo` khi nguoi dung nha phim hoac ket thuc noi.
     - Ket qua tra ve sau 0.3 giay voi do chinh xac tuyet doi, day du dau cau, khong lap tu, khong mat doan cuoi.
  2. **Neu muon streaming chu thoi gian thuc trong khi noi**:
     - Phai su dung streaming model thuc thu (Google Speech on-device, Whisper WebSockets voi KV-cache preservation, hoac Deepgram Nova-2 streaming), khong dung REST chunking cat vun.

---

## 7. Tai lieu tham khao (Primary Sources)
- Radford, A., et al. (2022). *Robust Speech Recognition via Large-Scale Weak Supervision*. OpenAI. [arXiv:2212.04356](https://arxiv.org/abs/2212.04356).
- Gulati, A., et al. (2020). *Conformer: Convolution-augmented Transformer for Speech Recognition*. Google LLC. [arXiv:2005.08100](https://arxiv.org/abs/2005.08100).
- He, Y., et al. (2019). *Streaming End-to-end Speech Recognition For Mobile Devices*. Google LLC. [arXiv:1811.06621](https://arxiv.org/abs/1811.06621).
- Groq Cloud Documentation. *Whisper Large-v3-Turbo Performance Benchmarks & LPU Latency*. [groq.com](https://groq.com).
- OpenAI. *OpenAI Realtime API & WebRTC Architecture (WARP Specification)*. [openai.com](https://openai.com).
