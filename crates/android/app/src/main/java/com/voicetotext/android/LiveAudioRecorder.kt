package com.voicetotext.android

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.util.Log
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Real-time Android audio capture implementation using AudioRecord.
 *
 * Configured according to the domain specifications:
 * - Sample Rate: 16000 Hz
 * - Channel: AudioFormat.CHANNEL_IN_MONO
 * - Encoding: AudioFormat.ENCODING_PCM_16BIT
 * - Continuous buffer streaming into [AudioCaptureListener] on a background coroutine dispatcher.
 */
class LiveAudioRecorder(
    private val sampleRate: Int = SAMPLE_RATE_HZ,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO
) : AudioCaptureRecorder {

    companion object {
        private const val TAG = "LiveAudioRecorder"
        const val SAMPLE_RATE_HZ = 16000
        const val CHANNEL_CONFIG = AudioFormat.CHANNEL_IN_MONO
        const val AUDIO_FORMAT = AudioFormat.ENCODING_PCM_16BIT
    }

    private val isRunning = AtomicBoolean(false)
    private val isStopping = AtomicBoolean(false)
    private var recordingJob: Job? = null
    private var audioRecord: AudioRecord? = null
    private var activeListener: AudioCaptureListener? = null

    @SuppressLint("MissingPermission")
    override fun startCapture(listener: AudioCaptureListener): Boolean {
        if (isRunning.get()) {
            Log.w(TAG, "Audio capture is already active")
            return true
        }

        val minBufferSize = AudioRecord.getMinBufferSize(
            sampleRate,
            CHANNEL_CONFIG,
            AUDIO_FORMAT
        )

        if (minBufferSize == AudioRecord.ERROR || minBufferSize == AudioRecord.ERROR_BAD_VALUE) {
            val err = "Tham số ghi âm AudioRecord không được thiết bị hỗ trợ"
            Log.e(TAG, err)
            listener.onError(err)
            return false
        }

        // Buffer size holding at least ~100ms of audio (16000 samples/sec * 2 bytes = 32000 bytes/sec -> 100ms = 3200 bytes)
        val bufferSize = maxOf(minBufferSize * 2, 3200)

        val record = try {
            AudioRecord(
                MediaRecorder.AudioSource.MIC,
                sampleRate,
                CHANNEL_CONFIG,
                AUDIO_FORMAT,
                bufferSize
            )
        } catch (e: SecurityException) {
            val err = "Chưa được cấp quyền truy cập Micro (RECORD_AUDIO)"
            Log.e(TAG, err, e)
            listener.onError(err)
            return false
        } catch (e: Exception) {
            val err = "Không thể khởi tạo thiết bị thu âm"
            Log.e(TAG, err, e)
            listener.onError(err)
            return false
        }

        if (record.state != AudioRecord.STATE_INITIALIZED) {
            record.release()
            val err = "Không thể chuẩn bị thiết bị ghi âm (Micro đang bận hoặc không khả dụng)"
            Log.e(TAG, err)
            listener.onError(err)
            return false
        }

        try {
            record.startRecording()
        } catch (e: Exception) {
            record.release()
            val err = "Không thể khởi tạo thiết bị thu âm"
            Log.e(TAG, err, e)
            listener.onError(err)
            return false
        }

        audioRecord = record
        isRunning.set(true)
        isStopping.set(false)
        activeListener = listener

        recordingJob = CoroutineScope(ioDispatcher).launch {
            val buffer = ByteArray(1024) // ~32ms chunks at 16kHz mono 16-bit
            try {
                while (isActive && !isStopping.get()) {
                    val readBytes = record.read(buffer, 0, buffer.size)
                    if (readBytes > 0) {
                        val chunk = buffer.copyOf(readBytes)
                        listener.onPcmChunk(chunk)

                        val amplitude = AudioAmplitudeCalculator.calculateNormalizedRms(buffer, readBytes)
                        listener.onAmplitude(amplitude)
                    } else if (readBytes < 0) {
                        Log.w(TAG, "AudioRecord read error code: $readBytes")
                        if (readBytes == AudioRecord.ERROR_INVALID_OPERATION) {
                            listener.onError("Thao tác ghi âm không hợp lệ")
                            break
                        }
                    } else {
                        break
                    }
                }

                // Guaranteed trailing drain: capture any remaining trailing samples in AudioRecord's buffer
                // WHILE STILL IN RECORDSTATE_RECORDING before stopping the hardware device!
                val drainBuffer = ByteArray(1024)
                while (true) {
                    val readBytes = record.read(drainBuffer, 0, drainBuffer.size, AudioRecord.READ_NON_BLOCKING)
                    if (readBytes > 0) {
                        val chunk = drainBuffer.copyOf(readBytes)
                        listener.onPcmChunk(chunk)
                    } else {
                        break
                    }
                }
            } catch (e: Exception) {
                Log.e(TAG, "Lỗi trong luồng thu âm", e)
                listener.onError("Lỗi trong quá trình thu âm")
            } finally {
                cleanupInternal()
                isRunning.set(false)
                isStopping.set(false)
            }
        }

        Log.i(TAG, "Audio recording capture successfully started at ${sampleRate}Hz")
        return true
    }

    override suspend fun stopCapture() {
        if (!isRunning.get() || isStopping.getAndSet(true)) return

        // Asynchronously wait for the background recording job to drain all remaining trailing samples
        try {
            kotlinx.coroutines.withTimeoutOrNull(500L) {
                recordingJob?.join()
            }
        } catch (e: Exception) {
            Log.w(TAG, "Lỗi khi chờ luồng thu âm kết thúc", e)
        }

        recordingJob = null
        cleanupInternal()
        activeListener = null
        Log.i(TAG, "Audio capture stopped and trailing buffer drained")
    }

    override fun cancelCapture() {
        isStopping.set(true)
        isRunning.set(false)
        recordingJob?.cancel()
        cleanupInternal()
        activeListener = null
    }

    override fun isCapturing(): Boolean = isRunning.get()

    private fun cleanupInternal() {
        audioRecord?.let { record ->
            try {
                if (record.recordingState == AudioRecord.RECORDSTATE_RECORDING) {
                    record.stop()
                }
            } catch (e: Exception) {
                Log.w(TAG, "Lỗi khi dừng thiết bị thu âm", e)
            } finally {
                try {
                    record.release()
                } catch (e: Exception) {
                    Log.w(TAG, "Lỗi khi dừng thiết bị thu âm", e)
                }
            }
        }
        audioRecord = null
    }
}
