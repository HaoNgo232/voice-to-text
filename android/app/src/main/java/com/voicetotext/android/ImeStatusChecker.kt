package com.voicetotext.android

import android.view.inputmethod.InputMethodInfo

/**
 * Utility for verifying whether the Voice IME is active and enabled in Android settings.
 */
object ImeStatusChecker {
    /**
     * Checks if the target package name is present among enabled system InputMethodInfo entries.
     */
    fun isImeEnabled(enabledImeList: List<InputMethodInfo>?, targetPackageName: String): Boolean {
        if (enabledImeList == null) return false
        return enabledImeList.any { it.packageName == targetPackageName }
    }

    /**
     * Pure testable overload comparing package name strings directly.
     */
    fun isPackageInList(packageNames: List<String>?, targetPackageName: String): Boolean {
        if (packageNames == null) return false
        return packageNames.contains(targetPackageName)
    }
}
