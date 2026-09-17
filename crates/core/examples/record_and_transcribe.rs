use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;

use voice_to_text_core::audio::{AudioSource, CpalAudioSource, WavFileAudioSource};
use voice_to_text_core::engine::DictationEngine;
use voice_to_text_core::recognizer::{GroqConfig, GroqWhisperAdapter};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Voice-to-Text: Core Dictation Loop Tracer Bullet ===");

    // Check GROQ_API_KEY
    let api_key = match env::var("GROQ_API_KEY") {
        Ok(key) if !key.trim().is_empty() => key.trim().to_string(),
        _ => {
            eprintln!("GROQ_API_KEY environment variable is not set.");
            print!("Please enter your Groq API key: ");
            io::stdout().flush()?;
            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            let trimmed = input.trim().to_string();
            if trimmed.is_empty() {
                eprintln!("Error: Groq API key cannot be empty.");
                std::process::exit(1);
            }
            trimmed
        }
    };

    let config = GroqConfig::new(api_key)
        .with_prompt("Transcribe Vietnamese and English mixed speech with accurate diacritics and technical terms.");
    let recognizer = Arc::new(GroqWhisperAdapter::new(config));

    // Optional argument: path to WAV file to transcribe directly
    let args: Vec<String> = env::args().collect();
    let audio_source: Box<dyn AudioSource> = if args.len() > 1 {
        let file_path = PathBuf::from(&args[1]);
        println!(
            "Input mode: Replaying audio from file '{}'",
            file_path.display()
        );
        Box::new(WavFileAudioSource::from_file(&file_path)?)
    } else {
        println!("Input mode: Real microphone via CPAL");
        Box::new(CpalAudioSource::new())
    };

    let mut engine = DictationEngine::new(audio_source, recognizer);

    println!("\nPress [ENTER] to START recording...");
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    println!(">>> Recording... Speak into your microphone in Vietnamese or English. Press [ENTER] to STOP.");
    engine.start_recording()?;

    input.clear();
    io::stdin().read_line(&mut input)?;

    println!(
        ">>> Stopping recording and transcribing via Groq Whisper (whisper-large-v3-turbo)..."
    );
    let start_time = std::time::Instant::now();

    match engine.stop_and_transcribe().await {
        Ok(transcript) => {
            let elapsed = start_time.elapsed();
            println!("\n---------------- TRANSCRIPT ----------------");
            println!("{}", transcript);
            println!("--------------------------------------------");
            println!("Transcription Latency: {:.2?}", elapsed);

            if let Some(buf) = engine.last_audio() {
                println!(
                    "Audio Buffer preserved: {:.2}s duration, {} samples (16kHz mono)",
                    buf.duration_seconds(),
                    buf.len()
                );
            }

            println!("\nTest zero re-speaking resilience: press [ENTER] to retry last buffer without speaking, or 'q' to quit: ");
            input.clear();
            io::stdin().read_line(&mut input)?;
            if input.trim() != "q" {
                println!(">>> Retrying last audio buffer...");
                let retried = engine.retry_last().await?;
                println!("Retried Transcript: {}", retried);
            }
        }
        Err(e) => {
            eprintln!("\nError during transcription: {}", e);
            if let Some(buf) = engine.last_audio() {
                println!(
                    "Audio buffer preserved safely in memory: {:.2}s. No re-speaking needed.",
                    buf.duration_seconds()
                );
            }
        }
    }

    println!("Dictation loop finished successfully.");
    Ok(())
}
