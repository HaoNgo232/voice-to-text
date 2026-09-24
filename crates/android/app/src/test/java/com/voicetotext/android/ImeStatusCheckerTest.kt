package com.voicetotext.android

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Unit tests for IME activation detection logic.
 */
class ImeStatusCheckerTest {

    private val targetPackage = "com.voicetotext.android"

    @Test
    fun testNullPackageListReturnsFalse() {
        assertFalse(ImeStatusChecker.isPackageInList(null, targetPackage))
        assertFalse(ImeStatusChecker.isImeEnabled(null, targetPackage))
    }

    @Test
    fun testEmptyPackageListReturnsFalse() {
        val emptyList = emptyList<String>()
        assertFalse(ImeStatusChecker.isPackageInList(emptyList, targetPackage))
    }

    @Test
    fun testPackageFoundInListReturnsTrue() {
        val enabledList = listOf(
            "com.google.android.inputmethod.latin",
            "com.voicetotext.android",
            "com.vng.inputmethod.labankey"
        )
        assertTrue(ImeStatusChecker.isPackageInList(enabledList, targetPackage))
    }

    @Test
    fun testPackageNotFoundInListReturnsFalse() {
        val enabledList = listOf(
            "com.google.android.inputmethod.latin",
            "com.vng.inputmethod.labankey"
        )
        assertFalse(ImeStatusChecker.isPackageInList(enabledList, targetPackage))
    }
}
