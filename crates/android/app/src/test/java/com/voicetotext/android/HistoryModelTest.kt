package com.voicetotext.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Unit tests for [TranscriptionHistoryItem] JSON parsing,
 * status deserialization (Success, Failed, Legacy), formatting, and query/status filtering.
 */
class HistoryModelTest {

    @Test
    fun testParseSuccessRecord() {
        val json = """
            [
                {
                    "id": "session-success-1",
                    "timestamp": "2026-09-26T10:00:00Z",
                    "duration_sec": 3.75,
                    "transcript_text": "Xin chào thế giới",
                    "audio_file_path": "/data/user/0/com.voicetotext.android/cache/session-1.wav",
                    "status": "success"
                }
            ]
        """.trimIndent()

        val items = TranscriptionHistoryItem.parseHistoryJson(json)
        assertEquals(1, items.size)

        val item = items[0]
        assertEquals("session-success-1", item.id)
        assertEquals("2026-09-26T10:00:00Z", item.timestamp)
        assertEquals(3.75f, item.durationSec, 0.001f)
        assertEquals("Xin chào thế giới", item.transcriptText)
        assertEquals("/data/user/0/com.voicetotext.android/cache/session-1.wav", item.audioFilePath)
        assertTrue(item.isSuccess)
        assertFalse(item.isFailed)
        assertTrue(item.hasAudio)
        assertEquals(TranscriptionStatus.Success, item.status)
        assertEquals("00:03", item.formattedDuration)
        assertTrue(item.formattedTimestamp.isNotBlank())
    }

    @Test
    fun testParseFailedRecordWithErrorMessage() {
        val json = """
            [
                {
                    "id": "session-fail-1",
                    "timestamp": "2026-09-26T10:05:00Z",
                    "duration_sec": 65.2,
                    "transcript_text": "",
                    "audio_file_path": "/data/user/0/com.voicetotext.android/cache/session-fail.wav",
                    "status": {
                        "failed": {
                            "error_message": "Groq STT 503 Service Unavailable"
                        }
                    }
                }
            ]
        """.trimIndent()

        val items = TranscriptionHistoryItem.parseHistoryJson(json)
        assertEquals(1, items.size)

        val item = items[0]
        assertEquals("session-fail-1", item.id)
        assertEquals("2026-09-26T10:05:00Z", item.timestamp)
        assertEquals(65.2f, item.durationSec, 0.001f)
        assertEquals("", item.transcriptText)
        assertEquals("/data/user/0/com.voicetotext.android/cache/session-fail.wav", item.audioFilePath)
        assertFalse(item.isSuccess)
        assertTrue(item.isFailed)
        assertTrue(item.hasAudio)
        assertEquals("01:05", item.formattedDuration)

        val failedStatus = item.status as TranscriptionStatus.Failed
        assertEquals("Groq STT 503 Service Unavailable", failedStatus.errorMessage)
    }

    @Test
    fun testParseLegacyRecordWithoutStatusField() {
        val json = """
            [
                {
                    "id": "legacy-session-99",
                    "timestamp": "2026-09-25T08:00:00Z",
                    "duration_sec": 5.0,
                    "transcript_text": "Bản ghi âm cũ trước khi có tính năng status",
                    "audio_file_path": null
                }
            ]
        """.trimIndent()

        val items = TranscriptionHistoryItem.parseHistoryJson(json)
        assertEquals(1, items.size)

        val item = items[0]
        assertEquals("legacy-session-99", item.id)
        assertEquals("2026-09-25T08:00:00Z", item.timestamp)
        assertEquals(5.0f, item.durationSec, 0.001f)
        assertEquals("Bản ghi âm cũ trước khi có tính năng status", item.transcriptText)
        assertNull(item.audioFilePath)
        assertFalse(item.hasAudio)
        assertTrue(item.isSuccess)
        assertFalse(item.isFailed)
        assertEquals(TranscriptionStatus.Success, item.status)
    }

    @Test
    fun testParseInvalidStatusTreatedAsFailed() {
        val json = """
            [
                {
                    "id": "session-unknown-status",
                    "timestamp": "2026-09-26T11:00:00Z",
                    "duration_sec": 1.0,
                    "transcript_text": "",
                    "status": "unexpected_status_string"
                }
            ]
        """.trimIndent()

        val items = TranscriptionHistoryItem.parseHistoryJson(json)
        assertEquals(1, items.size)
        assertTrue(items[0].isFailed)
        val status = items[0].status as TranscriptionStatus.Failed
        assertTrue(status.errorMessage.contains("unexpected_status_string"))
    }

    @Test
    fun testParseEmptyAndInvalidJson() {
        assertEquals(0, TranscriptionHistoryItem.parseHistoryJson("").size)
        assertEquals(0, TranscriptionHistoryItem.parseHistoryJson("   ").size)
        assertEquals(0, TranscriptionHistoryItem.parseHistoryJson("[]").size)
        assertEquals(0, TranscriptionHistoryItem.parseHistoryJson("invalid json syntax").size)
        assertEquals(0, TranscriptionHistoryItem.parseHistoryJson("{}").size)
        assertEquals(0, TranscriptionHistoryItem.parseHistoryJson("123").size)
    }

    @Test
    fun testFilteringBySearchQueryAndStatus() {
        val item1 = TranscriptionHistoryItem(
            id = "1",
            timestamp = "2026-09-26T09:00:00Z",
            durationSec = 2.0f,
            transcriptText = "Họp nhóm dự án giọng nói tiếng Việt",
            audioFilePath = "/path/1.wav",
            status = TranscriptionStatus.Success
        )
        val item2 = TranscriptionHistoryItem(
            id = "2",
            timestamp = "2026-09-26T09:10:00Z",
            durationSec = 3.5f,
            transcriptText = "Ghi chú tài liệu kiến trúc hệ thống",
            audioFilePath = "/path/2.wav",
            status = TranscriptionStatus.Success
        )
        val item3 = TranscriptionHistoryItem(
            id = "3",
            timestamp = "2026-09-26T09:20:00Z",
            durationSec = 1.2f,
            transcriptText = "",
            audioFilePath = "/path/3.wav",
            status = TranscriptionStatus.Failed("Lỗi kết nối máy chủ Groq")
        )
        val item4 = TranscriptionHistoryItem(
            id = "4",
            timestamp = "2026-09-26T09:30:00Z",
            durationSec = 4.0f,
            transcriptText = "",
            audioFilePath = null,
            status = TranscriptionStatus.Failed("Quá hạn chờ mạng")
        )

        val allItems = listOf(item1, item2, item3, item4)

        // 1. Filter ALL with no query -> all items
        val allResult = allItems.filterHistory()
        assertEquals(4, allResult.size)

        // 2. Filter SUCCESS only
        val successOnly = allItems.filterHistory(filter = TranscriptionFilter.SUCCESS)
        assertEquals(2, successOnly.size)
        assertTrue(successOnly.all { it.isSuccess })

        // 3. Filter FAILED only
        val failedOnly = allItems.filterHistory(filter = TranscriptionFilter.FAILED)
        assertEquals(2, failedOnly.size)
        assertTrue(failedOnly.all { it.isFailed })

        // 4. Filter by text query in transcript text (case-insensitive)
        val queryResult1 = allItems.filterHistory(query = "GIỌNG NÓI")
        assertEquals(1, queryResult1.size)
        assertEquals("1", queryResult1[0].id)

        // 5. Query matching should NOT match failure message per Spec
        val queryResult2 = allItems.filterHistory(query = "máy chủ groq")
        assertEquals(0, queryResult2.size)

        // 6. Combined filter: SUCCESS + query matching item 2
        val combinedSuccess = allItems.filterHistory(query = "kiến trúc", filter = TranscriptionFilter.SUCCESS)
        assertEquals(1, combinedSuccess.size)
        assertEquals("2", combinedSuccess[0].id)
    }
}
