package com.faketoys.photomosaic.ui.preview

import com.faketoys.photomosaic.contract.DrawOp
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.NormRect
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.RenderPlan
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Pure geometry behind the pinch/double-tap preview: intent is "what you pinch under your fingers stays under your fingers". */
class PreviewMathTest {
    private val vw = 800f
    private val vh = 600f
    private val aspect = 1f

    @Test
    fun fitSize_letterboxesWideContent_andPillarboxesTallContent() {
        val (wideW, wideH) = PreviewMath.fitSize(vw, vh, 2f)
        assertEquals(800f, wideW, 0.01f)
        assertEquals(400f, wideH, 0.01f)

        val (tallW, tallH) = PreviewMath.fitSize(vw, vh, 0.5f)
        assertEquals(300f, tallW, 0.01f)
        assertEquals(600f, tallH, 0.01f)
    }

    @Test
    fun clamp_locksZoomIntoRange_andKeepsContentCoveringViewport() {
        val tooFar = PreviewMath.clamp(ViewTransform(zoom = 2f, panX = 10_000f, panY = -10_000f), vw, vh, aspect)
        assertEquals(2f, tooFar.zoom, 0f)
        // fit size 600x600 at zoom 2 -> max pan is fit * (zoom - 1) / 2 = 300.
        assertEquals(300f, tooFar.panX, 0.01f)
        assertEquals(-300f, tooFar.panY, 0.01f)

        assertEquals(PreviewMath.MAX_ZOOM, PreviewMath.clamp(ViewTransform(zoom = 99f), vw, vh, aspect).zoom, 0f)
        assertEquals(PreviewMath.MIN_ZOOM, PreviewMath.clamp(ViewTransform(zoom = 0.1f), vw, vh, aspect).zoom, 0f)
        // At fit zoom there is no room to pan.
        val fit = PreviewMath.clamp(ViewTransform(zoom = 1f, panX = 50f, panY = -50f), vw, vh, aspect)
        assertEquals(0f, fit.panX, 0f)
        assertEquals(0f, fit.panY, 0f)
    }

    @Test
    fun zoomAround_keepsLogicalPointUnderFocus() {
        val focusX = 650f
        val focusY = 180f
        val before = ViewTransform()
        val after = PreviewMath.zoomAround(before, focusX, focusY, 2f, vw, vh, aspect)

        fun logicalX(t: ViewTransform) = (focusX - vw / 2f - t.panX) / t.zoom
        fun logicalY(t: ViewTransform) = (focusY - vh / 2f - t.panY) / t.zoom

        assertEquals(2f, after.zoom, 0f)
        assertEquals(logicalX(before), logicalX(after), 0.01f)
        assertEquals(logicalY(before), logicalY(after), 0.01f)
        // Zooming into a point right of centre moves the content left.
        assertTrue("expected pan left, got ${after.panX}", after.panX < 0f)
    }

    @Test
    fun applyGesture_zoomsThenPans_andNeverEscapesClamp() {
        val zoomed = PreviewMath.applyGesture(ViewTransform(), 400f, 300f, panX = 40f, panY = -20f, zoomChange = 1.5f, vw, vh, aspect)
        assertEquals(1.5f, zoomed.zoom, 0.001f)
        assertEquals(40f, zoomed.panX, 0.01f)
        assertEquals(-20f, zoomed.panY, 0.01f)

        val draggedAtFit = PreviewMath.applyGesture(ViewTransform(), 400f, 300f, 300f, 300f, 1f, vw, vh, aspect)
        assertEquals("fit view must not pan", 0f, draggedAtFit.panX, 0f)
        assertEquals(0f, draggedAtFit.panY, 0f)

        val runaway = PreviewMath.applyGesture(ViewTransform(zoom = 6f), 400f, 300f, 99_999f, 99_999f, 5f, vw, vh, aspect)
        assertEquals(PreviewMath.MAX_ZOOM, runaway.zoom, 0f)
        val maxPan = 600f * (PreviewMath.MAX_ZOOM - 1f) / 2f
        assertEquals(maxPan, runaway.panX, 0.01f)
    }

    @Test
    fun doubleTap_zoomsAtTap_andSecondDoubleTapResets() {
        val zoomed = PreviewMath.onDoubleTap(ViewTransform(), 480f, 300f, vw, vh, aspect)
        assertEquals(PreviewMath.DOUBLE_TAP_ZOOM, zoomed.zoom, 0.001f)
        assertTrue(zoomed.panX < 0f)

        val reset = PreviewMath.onDoubleTap(zoomed, 100f, 100f, vw, vh, aspect)
        assertEquals(ViewTransform(), reset)
    }

    @Test
    fun contentRect_isCentredAtFit_andGrowsAroundCentreWhenZoomed() {
        val fit = PreviewMath.contentRect(ViewTransform(), vw, vh, aspect)
        assertEquals(100f, fit[0], 0.01f)
        assertEquals(0f, fit[1], 0.01f)
        assertEquals(600f, fit[2], 0.01f)
        assertEquals(600f, fit[3], 0.01f)

        val zoomed = PreviewMath.contentRect(ViewTransform(zoom = 2f, panX = 100f, panY = 50f), vw, vh, aspect)
        assertEquals(1200f, zoomed[2], 0.01f)
        assertEquals(1200f, zoomed[3], 0.01f)
        // left = (800 - 1200) / 2 + 100 = -100; top = (600 - 1200) / 2 + 50 = -250.
        assertEquals(-100f, zoomed[0], 0.01f)
        assertEquals(-250f, zoomed[1], 0.01f)
    }

    @Test
    fun tileRequests_followLargestVisibleCell_andSnapUpToBuckets() {
        val plan = RenderPlan(
            projectId = "p",
            mode = ProjectMode.WALL,
            frame = FrameRatio.SQUARE,
            canvasAspect = 1f,
            gridCols = 1,
            gridRows = 2,
            ops = listOf(
                DrawOp(photoId = null, dst = NormRect(0f, 0f, 1f, 1f), srcCrop = null, fillArgb = 0xFF000000.toInt()),
                DrawOp(photoId = "a", dst = NormRect(0f, 0f, 1f, 0.5f), srcCrop = null),
                DrawOp(photoId = null, dst = NormRect(0f, 0.5f, 1f, 1f), srcCrop = null, fillArgb = 0xFFFFFFFF.toInt()),
            ),
            usedPhotoIds = listOf("a"),
            cellCount = 1,
            layoutHash = "h",
        )
        // fitW = 600, fitH = 600; zoom 1.5 -> widest photo op is 600 * 1f * 1.5 = 900, half-height is 450.
        val required = PreviewMath.requiredTilePx(plan, 600f, 600f, 1.5f)
        assertEquals(900f, required, 0.01f)

        assertEquals(96, PreviewMath.tileBucket(0f))
        assertEquals(96, PreviewMath.tileBucket(96f))
        assertEquals(192, PreviewMath.tileBucket(96.1f))
        assertEquals(192, PreviewMath.tileBucket(192f))
        assertEquals(384, PreviewMath.tileBucket(192.1f))
        assertEquals(384, PreviewMath.tileBucket(900f))
    }
}
