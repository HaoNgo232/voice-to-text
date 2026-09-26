package com.voicetotext.android

import org.json.JSONArray
import org.json.JSONObject

/**
 * Status of a transcription session record.
 */
sealed class HistoryStatus {
    object Success : HistoryStatus() {
        override fun toString(): String = "Success"
    }

    data class Failed(val errorMessage: String) : HistoryStatus()
}

/**
 * Filter criteria for transcription history records.
 */
enum class HistoryFilter {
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
    val status: HistoryStatus
) {
    val isSuccess: Boolean get() = status is HistoryStatus.Success
    val isFailed: Boolean get() = status is HistoryStatus.Failed
    val hasAudio: Boolean get() = !audioFilePath.isNullOrBlank()

    companion object {
        /**
         * Parses a JSON string containing an array of transcript records serialized by Rust core.
         * Handles:
         * - Success status: {"status": "success", ...}
         * - Failed status: {"status": {"failed": {"error_message": "..."}}, ...}
         * - Legacy records without status field (defaults to HistoryStatus.Success).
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

        private fun parseStatus(obj: JSONObject): HistoryStatus {
            if (!obj.has("status") || obj.isNull("status")) {
                return HistoryStatus.Success
            }
            val statusVal = obj.opt("status")
            return when (statusVal) {
                is String -> {
                    if (statusVal.equals("success", ignoreCase = true)) {
                        HistoryStatus.Success
                    } else if (statusVal.equals("failed", ignoreCase = true)) {
                        HistoryStatus.Failed("Lỗi phiên âm")
                    } else {
                        HistoryStatus.Success
                    }
                }
                is JSONObject -> {
                    val failedObj = statusVal.optJSONObject("failed")
                    if (failedObj != null) {
                        val errMsg = failedObj.optString("error_message", "Lỗi phiên âm")
                        HistoryStatus.Failed(errMsg)
                    } else if (statusVal.has("error_message")) {
                        val errMsg = statusVal.optString("error_message", "Lỗi phiên âm")
                        HistoryStatus.Failed(errMsg)
                    } else {
                        HistoryStatus.Success
                    }
                }
                else -> HistoryStatus.Success
            }
        }

        /**
         * Filters a list of history items by optional text query and status filter.
         */
        fun filterHistory(
            items: List<TranscriptionHistoryItem>,
            query: String? = null,
            filter: HistoryFilter = HistoryFilter.ALL
        ): List<TranscriptionHistoryItem> = items.filterHistory(query, filter)
    }
}

/**
 * Extension function to filter a list of history items by search query and status.
 */
fun List<TranscriptionHistoryItem>.filterHistory(
    query: String? = null,
    filter: HistoryFilter = HistoryFilter.ALL
): List<TranscriptionHistoryItem> {
    return filter { item ->
        val matchesStatus = when (filter) {
            HistoryFilter.ALL -> true
            HistoryFilter.SUCCESS -> item.isSuccess
            HistoryFilter.FAILED -> item.isFailed
        }
        val matchesQuery = if (query.isNullOrBlank()) {
            true
        } else {
            val q = query.trim().lowercase()
            item.transcriptText.lowercase().contains(q) ||
                (item.status as? HistoryStatus.Failed)?.errorMessage?.lowercase()?.contains(q) == true
        }
        matchesStatus && matchesQuery
    }
}
