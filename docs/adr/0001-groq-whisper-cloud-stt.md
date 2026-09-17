# Groq Whisper Cloud STT

To achieve sub-second end-to-end dictation latency across Desktop and Android without exhausting device RAM and battery, speech recognition uses Groq Whisper Cloud API (`whisper-large-v3-turbo`) rather than on-device local models. Every dictation preserves an audio buffer locally so users never have to re-speak in case of network or API failure.
