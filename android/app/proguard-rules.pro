# Keep native methods and classes for JNI binding
-keepclasseswithmembernames class * {
    native <methods>;
}

-keep class com.voicetotext.android.VoiceToTextBridge { *; }
-keep class com.voicetotext.android.VoiceToTextEngine { *; }
