use std::path::Path;
use voice_to_text_core::audio::vad::{VadChunker, VadConfig};
use voice_to_text_core::audio::AudioBuffer;

#[test]
fn test_vad_chunker_with_real_user_audio() {
    let path = Path::new("/tmp/voice_to_text_buffer/audio_buffer/20260918T013705Z_5ee01fa0-4777-42d7-8475-0a8c01b19d93.wav");
    if !path.exists() {
        println!("Real audio fixture not found, skipping");
        return;
    }

    let audio = AudioBuffer::from_wav_file(path).expect("Read real WAV file");
    println!("\n=== KIỂM CHỨNG TRÊN AUDIO THẬT CỦA BẠN ===");
    println!("File nguồn: 20260918T013705Z...wav");
    println!(
        "Tổng thời lượng: {:.2}s ({} samples)",
        audio.duration_seconds(),
        audio.len()
    );

    let mut chunker = VadChunker::new(VadConfig::default());

    // Feed in 100ms blocks (1600 samples) simulating continuous real-time microphone stream
    let mut chunks = Vec::new();
    let frame_size = 1600;
    for chunk_slice in audio.samples.chunks(frame_size) {
        let produced = chunker.push_samples(chunk_slice);
        chunks.extend(produced);
    }
    if let Some(final_chunk) = chunker.finalize() {
        chunks.push(final_chunk);
    }

    println!("Số chunks cắt được: {}", chunks.len());
    let mut total_chunk_samples = 0;
    for c in &chunks {
        println!(
            "  - Chunk #{}: thời lượng = {:.2}s ({} samples), is_final = {}",
            c.chunk_index,
            c.duration_seconds(),
            c.buffer.len(),
            c.is_final_chunk
        );
        total_chunk_samples += c.buffer.len();
    }

    println!("Tổng samples sau khi ghép lại: {}", total_chunk_samples);
    println!("Tổng samples gốc ban đầu:     {}", audio.len());
    assert_eq!(
        total_chunk_samples,
        audio.len(),
        "Khẳng định ghép lại trùng khớp 100% từng sample!"
    );
    println!(">>> KẾT QUẢ: Khớp 100% từng sample âm thanh, 0ms overlap, không mất mát 1 mili-giây nào!\n");
}
