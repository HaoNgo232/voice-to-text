package com.voicetotext.android

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.provider.Settings
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat

/**
 * Onboarding and Settings Activity for Voice To Text Android IME.
 *
 * Directs users to:
 * 1. Grant RECORD_AUDIO microphone permission.
 * 2. Enable Voice IME in Android Language & Input settings.
 * 3. Select Voice IME as an input method.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var statusLabel: TextView
    private lateinit var permissionBtn: Button
    private lateinit var enableImeBtn: Button

    companion object {
        private const val REQUEST_RECORD_AUDIO = 101
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 64, 48, 64)
        }

        val title = TextView(this).apply {
            text = "Voice To Text - Bàn phím giọng nói"
            textSize = 20f
            setPadding(0, 0, 0, 24)
        }
        layout.addView(title)

        statusLabel = TextView(this).apply {
            text = "Kiểm tra quyền và cài đặt..."
            textSize = 14f
            setPadding(0, 0, 0, 32)
        }
        layout.addView(statusLabel)

        permissionBtn = Button(this).apply {
            text = "1. Cấp quyền Micro (RECORD_AUDIO)"
            setOnClickListener {
                ActivityCompat.requestPermissions(
                    this@MainActivity,
                    arrayOf(Manifest.permission.RECORD_AUDIO),
                    REQUEST_RECORD_AUDIO
                )
            }
        }
        layout.addView(permissionBtn)

        enableImeBtn = Button(this).apply {
            text = "2. Bật Bàn phím Giọng nói trong Cài đặt"
            setOnClickListener {
                val intent = Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)
                startActivity(intent)
            }
        }
        layout.addView(enableImeBtn)

        setContentView(layout)
        updateStatus()
    }

    override fun onResume() {
        super.onResume()
        updateStatus()
    }

    private fun updateStatus() {
        val hasMic = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED

        if (hasMic) {
            statusLabel.text = "Quyền Micro: Đã cấp ✅\nBấm bước 2 để kích hoạt Bàn phím Giọng nói."
            permissionBtn.isEnabled = false
        } else {
            statusLabel.text = "Quyền Micro: Chưa cấp ⚠️\nVui lòng cấp quyền micro để nhận diện giọng nói."
            permissionBtn.isEnabled = true
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQUEST_RECORD_AUDIO) {
            updateStatus()
        }
    }
}
