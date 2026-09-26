package com.voicetotext.android

import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * Terminal status of a transcription session record matching CONTEXT.md ubiquitous language.
 */
sealed class TranscriptionStatus {
    data object Success : TranscriptionStatus() {
        override fun toString(): String = "Success"
    }

    data class Failed(val errorMessage: String) : TranscriptionStatus()
}

/**
 * Filter criteria for transcription history records.
 */
enum class TranscriptionFilter {
    ALL,
    SUCCESS,
    FAILED
}

/**
 * Domain model representing a single transcription history record.
 */
data class TranscriptionHistoryItem(
    val id: String,
    val timestamp: String,
    val durationSec: Float,
    val transcriptText: String,
    val audioFilePath: String?,
    val status: TranscriptionStatus
) {
    val isSuccess: Boolean get() = status is TranscriptionStatus.Success
    val isFailed: Boolean get() = status is TranscriptionStatus.Failed
    val hasAudio: Boolean get() = !audioFilePath.isNullOrBlank()

    /**
     * Human-readable timestamp formatted for Vietnamese UI display (e.g., "14:30 26/09/2026").
     */
    val formattedTimestamp: String
        get() {
            return try {
                if (timestamp.contains("T")) {
                    val instant = Instant.parse(timestamp)
                    val zdt = instant.atZone(ZoneId.systemDefault())
                    val formatter = DateTimeFormatter.ofPattern("HH:mm dd/MM/yyyy", Locale.getDefault())
                    zdt.format(formatter)
                } else {
                    timestamp
                }
            } catch (_: Exception) {
                timestamp
            }
        }

    /**
     * Formatted recording duration (e.g., "00:05").
     */
    val formattedDuration: String
        get() {
            val totalSec = durationSec.toInt().coerceAtLeast(0)
            val minutes = totalSec / 60
            val seconds = totalSec % 60
            return String.format(Locale.US, "%02d:%02d", minutes, seconds)
        }

    companion object {
        private const val DEFAULT_ERROR_MESSAGE = "Lỗi phiên âm"

        /**
         * Parses a JSON string containing an array of transcript records serialized by Rust core.
         * Handles:
         * - Success status: {"status": "success", ...}
         * - Failed status: {"status": {"failed": {"error_message": "..."}}, ...}
         * - Legacy records without status field (defaults to TranscriptionStatus.Success).
         * - Null or empty audio file paths.
         * Returns an empty list if jsonStr is empty or malformed.
         */
        fun parseHistoryJson(jsonStr: String): List<TranscriptionHistoryItem> {
            if (jsonStr.isBlank()) return emptyList()
            return try {
                val array = JSONArray(jsonStr)
                val items = ArrayList<TranscriptionHistoryItem>(array.length())
                for (i in 0 until array.length()) {
                    val obj = array.optJSONObject(i) ?: continue
                    items.add(parseItem(obj))
                }
                items
            } catch (e: Exception) {
                emptyList()
            }
        }

        private fun parseItem(obj: JSONObject): TranscriptionHistoryItem {
            val id = obj.optString("id", "")
            val timestamp = obj.optString("timestamp", "")
            val durationSec = obj.optDouble("duration_sec", 0.0).toFloat()
            val transcriptText = obj.optString("transcript_text", "")
            val audioFilePath = if (obj.isNull("audio_file_path")) {
                null
            } else {
                obj.optString("audio_file_path").takeIf { it.isNotBlank() }
            }

            val status = parseStatus(obj)

            return TranscriptionHistoryItem(
                id = id,
                timestamp = timestamp,
                durationSec = durationSec,
                transcriptText = transcriptText,
                audioFilePath = audioFilePath,
                status = status
            )
        }

        private fun parseStatus(obj: JSONObject): TranscriptionStatus {
            // Per spec: only records lacking the status field default to Success for backwards compatibility.
            if (!obj.has("status") || obj.isNull("status")) {
                return TranscriptionStatus.Success
            }
            val statusVal = obj.opt("status")
            return when (statusVal) {
                is String -> {
                    if (statusVal.equals("success", ignoreCase = true)) {
                        TranscriptionStatus.Success
                    } else if (statusVal.equals("failed", ignoreCase = true)) {
                        TranscriptionStatus.Failed(DEFAULT_ERROR_MESSAGE)
                    } else {
                        TranscriptionStatus.Failed("Trạng thái không xác định: $statusVal")
                    }
                }
                is JSONObject -> {
                    val failedObj = statusVal.optJSONObject("failed")
                    if (failedObj != null) {
                        val errMsg = failedObj.optString("error_message", DEFAULT_ERROR_MESSAGE)
                        TranscriptionStatus.Failed(errMsg)
                    } else if (statusVal.has("error_message")) {
                        val errMsg = statusVal.optString("error_message", DEFAULT_ERROR_MESSAGE)
                        TranscriptionStatus.Failed(errMsg)
                    } else {
                        TranscriptionStatus.Failed("Dữ liệu lỗi không hợp lệ")
                    }
                }
                else -> TranscriptionStatus.Failed("Định dạng trạng thái không hợp lệ")
            }
        }
    }
}

/**
 * Extension function to filter a list of history items by search query and status.
 * Full-text search strictly tests transcripts per Spec line 16.
 */
fun List<TranscriptionHistoryItem>.filterHistory(
    query: String? = null,
    filter: TranscriptionFilter = TranscriptionFilter.ALL
): List<TranscriptionHistoryItem> {
    val cleanQuery = query?.trim()?.lowercase()
    val isQueryBlank = cleanQuery.isNullOrBlank()

    return filter { item ->
        val matchesStatus = when (filter) {
            TranscriptionFilter.ALL -> true
            TranscriptionFilter.SUCCESS -> item.isSuccess
            TranscriptionFilter.FAILED -> item.isFailed
        }
        val matchesQuery = if (isQueryBlank) {
            true
        } else {
            item.transcriptText.lowercase().contains(cleanQuery!!)
        }
        matchesStatus && matchesQuery
    }
}
