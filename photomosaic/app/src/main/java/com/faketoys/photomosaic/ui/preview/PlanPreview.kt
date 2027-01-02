package com.faketoys.photomosaic.ui.preview

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import com.faketoys.photomosaic.R
import com.faketoys.photomosaic.contract.PreviewTileProvider
import com.faketoys.photomosaic.contract.RenderPlan
import kotlin.math.ceil
import kotlin.math.floor

/** Fixed dark backdrop behind the artwork, independent of the artwork's own background colour. */
private val BACKDROP = Color(0xFF101012)
private val TILE_FALLBACK = Color(0xFF2A2C31)

/**
 * Draws a [RenderPlan] on a zoomable / pannable canvas.
 *
 * - Pixels come only from [PreviewTileProvider] (local working-copy tiles); a missing tile is drawn as a neutral
 *   placeholder and requested again on the next redraw after [PreviewTileProvider.version] changes.
 * - Tiles are requested at a device-pixel bucket derived from the largest on-screen tile edge, so zooming in
 *   progressively asks for sharper tiles without unbounded memory use.
 * - Gestures: pinch zoom (1x..8x), one-finger pan when zoomed, double tap toggles between fit and 2.5x.
 */
@Composable
fun PlanPreview(
    plan: RenderPlan,
    projectId: String,
    previewTiles: PreviewTileProvider?,
    transform: ViewTransform,
    onTransformChange: (ViewTransform) -> Unit,
    modifier: Modifier = Modifier,
    onViewportChanged: (IntSize) -> Unit = {},
) {
    val aspect = plan.canvasAspect.coerceAtLeast(0.01f)
    val description = stringResource(R.string.ui_preview_canvas_desc, plan.gridCols, plan.gridRows, plan.usedPhotoIds.size)
    var viewport by remember { mutableStateOf(IntSize.Zero) }
    // Observe tile completion as Compose snapshot state; reading a StateFlow directly inside Canvas
    // does not invalidate the draw phase when tiles finish decoding.
    val tileVersion by previewTiles?.version?.collectAsState(initial = 0) ?: remember { mutableStateOf(0) }

    val latestPlan by rememberUpdatedState(plan)
    val latestTransform by rememberUpdatedState(transform)
    val latestTiles by rememberUpdatedState(previewTiles)
    val latestOnChange by rememberUpdatedState(onTransformChange)
    val latestViewport by rememberUpdatedState(viewport)

    Box(
        modifier = modifier
            .background(BACKDROP)
            .testTag("preview_canvas")
            .onSizeChanged { viewport = it; onViewportChanged(it) }
            .semantics { contentDescription = description }
            .pointerInput(Unit) {
                detectTapGestures(
                    onDoubleTap = { offset ->
                        val vp = latestViewport
                        if (vp.width > 0 && vp.height > 0) {
                            latestOnChange(
                                PreviewMath.onDoubleTap(
                                    current = latestTransform,
                                    tapX = offset.x,
                                    tapY = offset.y,
                                    viewportW = vp.width.toFloat(),
                                    viewportH = vp.height.toFloat(),
                                    aspect = latestPlan.canvasAspect.coerceAtLeast(0.01f),
                                ),
                            )
                        }
                    },
                )
            }
            .pointerInput(Unit) {
                detectTransformGestures { centroid, pan, zoom, _ ->
                    val vp = latestViewport
                    if (vp.width > 0 && vp.height > 0) {
                        latestOnChange(
                            PreviewMath.applyGesture(
                                current = latestTransform,
                                centroidX = centroid.x,
                                centroidY = centroid.y,
                                panX = pan.x,
                                panY = pan.y,
                                zoomChange = zoom,
                                viewportW = vp.width.toFloat(),
                                viewportH = vp.height.toFloat(),
                                aspect = latestPlan.canvasAspect.coerceAtLeast(0.01f),
                            ),
                        )
                    }
                }
            },
    ) {
        Canvas(modifier = Modifier.matchParentSize()) {
            if (tileVersion < 0) return@Canvas
            val vpW = size.width
            val vpH = size.height
            if (vpW <= 0f || vpH <= 0f) return@Canvas

            val rect = PreviewMath.contentRect(transform, vpW, vpH, aspect)
            val left = rect[0]
            val top = rect[1]
            val width = rect[2]
            val height = rect[3]
            if (width <= 0f || height <= 0f) return@Canvas

            // Soft dark edge behind the artwork so light frames separate from the backdrop.
            drawRect(color = Color(0xFF000000), topLeft = Offset(left - 2f, top - 2f), size = Size(width + 4f, height + 4f))

            val safeZoom = transform.zoom.coerceAtLeast(PreviewMath.MIN_ZOOM)
            val bucket = PreviewMath.tileBucket(
                PreviewMath.requiredTilePx(plan, fitW = width / safeZoom, fitH = height / safeZoom, zoom = safeZoom),
            )
            val provider = previewTiles

            for (op in plan.ops) {
                val d = op.dst
                val dl = left + d.left * width
                val dt = top + d.top * height
                val dr = left + d.right * width
                val db = top + d.bottom * height
                val fill = op.fillArgb
                if (fill != null) {
                    drawRect(color = Color(fill), topLeft = Offset(dl, dt), size = Size(dr - dl, db - dt))
                    continue
                }
                val photoId = op.photoId ?: continue
                val bitmap = provider?.get(projectId, photoId, bucket)
                val crop = op.srcCrop
                if (bitmap != null && crop != null && bitmap.width > 0 && bitmap.height > 0) {
                    val bw = bitmap.width
                    val bh = bitmap.height
                    val sl = floor(crop.left * bw).toInt().coerceIn(0, bw - 1)
                    val st = floor(crop.top * bh).toInt().coerceIn(0, bh - 1)
                    val sr = ceil(crop.right * bw).toInt().coerceIn(sl + 1, bw)
                    val sb = ceil(crop.bottom * bh).toInt().coerceIn(st + 1, bh)
                    // Round outwards so adjacent cells overlap by at most a pixel instead of leaving hairline gaps.
                    val x = floor(dl).toInt()
                    val y = floor(dt).toInt()
                    val w = (ceil(dr).toInt() - x).coerceAtLeast(1)
                    val h = (ceil(db).toInt() - y).coerceAtLeast(1)
                    val grade = op.colorGrade
                    val colorFilter = if (grade == null) {
                        null
                    } else {
                        ColorFilter.colorMatrix(
                            ColorMatrix(
                                floatArrayOf(
                                    grade.redGain, 0f, 0f, 0f, grade.redOffset * 255f,
                                    0f, grade.greenGain, 0f, 0f, grade.greenOffset * 255f,
                                    0f, 0f, grade.blueGain, 0f, grade.blueOffset * 255f,
                                    0f, 0f, 0f, 1f, 0f,
                                ),
                            ),
                        )
                    }
                    drawImage(
                        image = bitmap,
                        srcOffset = IntOffset(sl, st),
                        srcSize = IntSize(sr - sl, sb - st),
                        dstOffset = IntOffset(x, y),
                        dstSize = IntSize(w, h),
                        filterQuality = FilterQuality.Low,
                        colorFilter = colorFilter,
                    )
                } else {
                    drawRect(color = TILE_FALLBACK, topLeft = Offset(dl, dt), size = Size(dr - dl, db - dt))
                }
            }
        }
    }
}
