package com.faketoys.photomosaic.ui.preview

import com.faketoys.photomosaic.contract.RenderPlan

/** Immutable view transform for the preview canvas: zoom relative to fit, pan in pixels from the fit-centred position. */
data class ViewTransform(
    val zoom: Float = 1f,
    val panX: Float = 0f,
    val panY: Float = 0f,
)

/** Pure geometry for the zoomable / pannable preview. Kept free of Android types so it is JVM-testable. */
object PreviewMath {
    const val MIN_ZOOM = 1f
    const val MAX_ZOOM = 8f
    const val DOUBLE_TAP_ZOOM = 2.5f

    /** Size of the plan when fitted (contain) inside the viewport. */
    fun fitSize(viewportW: Float, viewportH: Float, aspect: Float): Pair<Float, Float> {
        if (viewportW <= 0f || viewportH <= 0f) return 0f to 0f
        val safeAspect = aspect.coerceAtLeast(0.01f)
        val byWidth = viewportW / viewportH > safeAspect
        return if (byWidth) (viewportH * safeAspect) to viewportH else viewportW to (viewportW / safeAspect)
    }

    fun clamp(transform: ViewTransform, viewportW: Float, viewportH: Float, aspect: Float): ViewTransform {
        val zoom = transform.zoom.coerceIn(MIN_ZOOM, MAX_ZOOM)
        val (fitW, fitH) = fitSize(viewportW, viewportH, aspect)
        if (fitW <= 0f || fitH <= 0f) return ViewTransform(zoom, 0f, 0f)
        val maxPanX = fitW * (zoom - 1f) / 2f
        val maxPanY = fitH * (zoom - 1f) / 2f
        return ViewTransform(
            zoom = zoom,
            panX = transform.panX.coerceIn(-maxPanX, maxPanX),
            panY = transform.panY.coerceIn(-maxPanY, maxPanY),
        )
    }

    /** Zooms to [newZoom] while keeping the content point under ([focusX], [focusY]) in place, then clamps. */
    fun zoomAround(
        current: ViewTransform,
        focusX: Float,
        focusY: Float,
        newZoom: Float,
        viewportW: Float,
        viewportH: Float,
        aspect: Float,
    ): ViewTransform {
        val (fitW, fitH) = fitSize(viewportW, viewportH, aspect)
        if (fitW <= 0f || fitH <= 0f) return ViewTransform(newZoom.coerceIn(MIN_ZOOM, MAX_ZOOM), 0f, 0f)
        val targetZoom = newZoom.coerceIn(MIN_ZOOM, MAX_ZOOM)
        val cx = viewportW / 2f
        val cy = viewportH / 2f
        // Logical position (in fit pixels, relative to content centre) under the focus point.
        val logicalX = (focusX - cx - current.panX) / current.zoom
        val logicalY = (focusY - cy - current.panY) / current.zoom
        val panX = focusX - cx - logicalX * targetZoom
        val panY = focusY - cy - logicalY * targetZoom
        return clamp(ViewTransform(targetZoom, panX, panY), viewportW, viewportH, aspect)
    }

    /** Applies a pinch / drag gesture sample. [panX]/[panY] are movements in pixels, [zoomChange] is a multiplier. */
    fun applyGesture(
        current: ViewTransform,
        centroidX: Float,
        centroidY: Float,
        panX: Float,
        panY: Float,
        zoomChange: Float,
        viewportW: Float,
        viewportH: Float,
        aspect: Float,
    ): ViewTransform {
        val newZoom = (current.zoom * zoomChange).coerceIn(MIN_ZOOM, MAX_ZOOM)
        val zoomed = zoomAround(current, centroidX, centroidY, newZoom, viewportW, viewportH, aspect)
        return clamp(zoomed.copy(panX = zoomed.panX + panX, panY = zoomed.panY + panY), viewportW, viewportH, aspect)
    }

    /** Double tap: from any zoomed state back to fit; from fit, zoom in around the tapped point. */
    fun onDoubleTap(current: ViewTransform, tapX: Float, tapY: Float, viewportW: Float, viewportH: Float, aspect: Float): ViewTransform =
        if (current.zoom > 1.05f) {
            ViewTransform()
        } else {
            zoomAround(current, tapX, tapY, DOUBLE_TAP_ZOOM, viewportW, viewportH, aspect)
        }

    /** Rect of the content in viewport pixels: [left, top, width, height]. */
    fun contentRect(transform: ViewTransform, viewportW: Float, viewportH: Float, aspect: Float): FloatArray {
        val (fitW, fitH) = fitSize(viewportW, viewportH, aspect)
        val width = fitW * transform.zoom
        val height = fitH * transform.zoom
        val left = (viewportW - width) / 2f + transform.panX
        val top = (viewportH - height) / 2f + transform.panY
        return floatArrayOf(left, top, width, height)
    }

    /** Required pixel size for tile bitmaps: largest on-screen tile edge, rounded up. */
    fun requiredTilePx(plan: RenderPlan, fitW: Float, fitH: Float, zoom: Float): Float {
        var required = 0f
        for (op in plan.ops) {
            if (op.photoId == null) continue
            val w = (op.dst.right - op.dst.left).coerceAtLeast(0f) * fitW * zoom
            val h = (op.dst.bottom - op.dst.top).coerceAtLeast(0f) * fitH * zoom
            if (w > required) required = w
            if (h > required) required = h
        }
        return required
    }

    /** Snaps a required pixel edge to the nearest provider bucket (96 / 192 / 384), rounding up. */
    fun tileBucket(requiredPx: Float): Int = when {
        requiredPx <= 96f -> 96
        requiredPx <= 192f -> 192
        else -> 384
    }
}
