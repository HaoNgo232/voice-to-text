# Android Accessibility Floating Bar

To provide voice dictation on Android without requiring users to switch away from their preferred soft keyboard (such as Gboard or Laban Key), the app renders a floating mic toolbar via system overlay and Android Accessibility Service. The service detects when the soft keyboard is presented, anchors the toolbar above it, and injects transcribed text directly into the focused input field.
