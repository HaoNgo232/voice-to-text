package com.voicetotext.android

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.util.AttributeSet
import android.view.View
import android.view.animation.LinearInterpolator
import kotlin.math.sin

/**
 * Minimalist waveform visualization view adhering to `minimalist-ui`.
 *
 * Displays a row of rounded audio bars that gently oscillate during recording,
 * providing clear visual feedback without flashy gradients or neon colors.
 */
class WaveformView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyleAttr: Int = 0
) : View(context, attrs, defStyleAttr) {

    private val barCount = 13
    private val barPaints = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val barRect = RectF()

    private var isDictating = false
    private var phase = 0f
    private var animator: ValueAnimator? = null
    private var currentAmplitude: Float = 0.5f

    companion object {
        private const val COLOR_IDLE = 0xFFEAEAEA.toInt() // Minimalist border/muted gray
        private const val COLOR_ACTIVE = 0xFF9F2F2D.toInt() // Minimalist pastel red accent
    }

    init {
        barPaints.color = COLOR_IDLE
    }

    /**
     * Activates or halts the waveform oscillation animation when a dictation session starts or ends.
     */
    fun setDictating(dictating: Boolean) {
        if (isDictating == dictating) return
        isDictating = dictating
        if (dictating) {
            barPaints.color = COLOR_ACTIVE
            startAnimation()
        } else {
            barPaints.color = COLOR_IDLE
            stopAnimation()
        }
        invalidate()
    }

    @Deprecated("Use setDictating instead", ReplaceWith("setDictating(recording)"))
    fun setRecording(recording: Boolean) = setDictating(recording)

    /**
     * Updates amplitude scale (0.0 to 1.0) when audio samples arrive.
     */
    fun updateAmplitude(amp: Float) {
        currentAmplitude = amp.coerceIn(0.1f, 1.0f)
        if (isDictating) {
            invalidate()
        }
    }

    private fun startAnimation() {
        stopAnimation()
        animator = ValueAnimator.ofFloat(0f, (2 * Math.PI).toFloat()).apply {
            duration = 1200L
            repeatCount = ValueAnimator.INFINITE
            interpolator = LinearInterpolator()
            addUpdateListener { anim ->
                phase = anim.animatedValue as Float
                invalidate()
            }
            start()
        }
    }

    private fun stopAnimation() {
        animator?.cancel()
        animator = null
        phase = 0f
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)

        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        val totalSpacingRatio = 0.4f
        val availableWidth = w * (1f - totalSpacingRatio)
        val barWidth = availableWidth / barCount
        val barSpacing = (w * totalSpacingRatio) / (barCount + 1)
        val centerY = h / 2f
        val maxHalfHeight = (h * 0.85f) / 2f
        val minHalfHeight = 4f * resources.displayMetrics.density

        for (i in 0 until barCount) {
            val left = barSpacing + i * (barWidth + barSpacing)
            val right = left + barWidth

            val halfHeight = if (isDictating) {
                // Bell curve envelope centered at middle bar
                val normX = (i - (barCount - 1) / 2f) / ((barCount - 1) / 2f)
                val envelope = (1f - normX * normX * 0.65f).coerceIn(0.2f, 1f)

                // Smooth sinusoidal wave with spatial and temporal phase offset
                val wave = (sin(phase + i * 0.6f) + 1f) / 2f
                val dynamicHeight = minHalfHeight + (maxHalfHeight - minHalfHeight) * (wave * envelope * currentAmplitude)
                dynamicHeight.coerceIn(minHalfHeight, maxHalfHeight)
            } else {
                minHalfHeight
            }

            barRect.set(left, centerY - halfHeight, right, centerY + halfHeight)
            val cornerRadius = barWidth / 2f
            canvas.drawRoundRect(barRect, cornerRadius, cornerRadius, barPaints)
        }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        stopAnimation()
    }
}
