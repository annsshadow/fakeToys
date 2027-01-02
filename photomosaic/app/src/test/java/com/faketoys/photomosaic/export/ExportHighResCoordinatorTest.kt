@file:OptIn(ExperimentalCoroutinesApi::class)

package com.faketoys.photomosaic.export

import android.graphics.Bitmap
import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.DeviceProfile
import com.faketoys.photomosaic.contract.DeviceProfileProvider
import com.faketoys.photomosaic.contract.EXPORT_JPEG_QUALITY
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportFormat
import com.faketoys.photomosaic.contract.ExportImageFormat
import com.faketoys.photomosaic.contract.ExportOptions
import com.faketoys.photomosaic.contract.ExportRequest
import com.faketoys.photomosaic.contract.ExportStage
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.ExportTarget
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectRepository
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.ProjectSummary
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.WallSpacing
import com.faketoys.photomosaic.contract.WorkingCopyStore
import com.faketoys.photomosaic.engine.PhotoRef
import com.faketoys.photomosaic.engine.RenderPlanBuilder
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.OutputStream
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Behavioural specs for the new high-resolution export options (PNG lossless, JPEG quality 97/100, 6K-12K long edges)
 * using pure-JVM fakes. Legacy 3-argument requests are verified to stay on the exact old pipeline.
 */
class ExportHighResCoordinatorTest {
    @get:Rule
    val temp = TemporaryFolder()

    private val gib = 1024L * 1024L * 1024L
    private val startedAt = 1_700_000_000_000L
    private val projectId = "p1"

    private inner class Fixture(
        dispatcher: CoroutineDispatcher,
        profile: DeviceProfile,
        totalMemBytes: Long?,
        frame: FrameRatio = FrameRatio.SQUARE,
    ) {
        val root: File = File(temp.root, UUID.randomUUID().toString()).apply { mkdirs() }
        val env = RecordingEnv(File(root, "cache"), totalMemBytes).also { it.now = startedAt }
        val projects = RecordingProjects()
        val copies = RecordingCopies()
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        val coordinator: DefaultExportCoordinator
        val plan: RenderPlan

        init {
            val refs = (1..3).map { PhotoRef("ph$it", 1000, 800) }
            for ((index, ref) in refs.withIndex()) {
                val file = File(root, "working/${ref.id}.jpg")
                file.parentFile.mkdirs()
                file.writeBytes(ByteArray(64) { index.toByte() })
                copies.files[ref.id] = file
                projects.photos += PhotoRecord(
                    id = ref.id,
                    projectId = projectId,
                    orderIndex = index,
                    state = PhotoState.READY,
                    width = ref.width,
                    height = ref.height,
                    sourceMime = "image/jpeg",
                    sourceUriHash = null,
                    failureReason = null,
                    createdAtMillis = 1L,
                    updatedAtMillis = 1L,
                )
            }
            plan = RenderPlanBuilder.wall(projectId, frame, WallSpacing.STANDARD, BackgroundPreset.PAPER_WHITE, refs, null)
            coordinator = DefaultExportCoordinator(
                projects = projects,
                workingCopies = copies,
                deviceProfile = object : DeviceProfileProvider {
                    override fun current(): DeviceProfile = profile
                },
                appScope = scope,
                env = env,
            )
            coordinator.stateObserver = { state -> env.stateHistory += state }
            env.stateHistory.clear()
            env.stateHistory += coordinator.state.value
        }

        fun request(
            tier: ExportTier = ExportTier.HIGH,
            options: ExportOptions = ExportOptions(),
            plan: RenderPlan = this.plan,
        ): ExportRequest = ExportRequest(projectId, plan, tier, options)

        fun journal(): ExportJournal? = ExportJournals.readLatest(env.workDir)
        fun tempNames(): List<String> = env.workDir.listFiles()?.map { it.name }?.sorted() ?: emptyList()
        fun close() {
            scope.cancel()
        }
    }

    private fun runningHistory(f: Fixture): List<ExportState.Running> =
        f.env.stateHistory.filterIsInstance<ExportState.Running>()

    private fun defaultRendererAction(): suspend (RenderParams, Map<String, RenderMaterial>, (Int) -> Unit) -> Unit =
        { params, _, onProgress ->
            var done = 0
            for (op in params.plan.ops) {
                if (op.photoId != null) onProgress(++done)
            }
        }

    // -------------------------------------------------------------------------------------------- format / quality

    @Test
    fun pngExport_at6k_usesPngEncoderAndPngPublisherMetadata() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 576, false), 4L * gib)
        try {
            val publisher = RecordingPublisher()
            f.env.publisherFactory = { publisher }
            var journalDuringRender: ExportJournal? = null
            f.env.rendererFactory = { params ->
                RecordingRenderer().also { renderer ->
                    renderer.onRender = { journalDuringRender = f.journal() }
                }
            }
            val options = ExportOptions(format = ExportImageFormat.PNG, jpegQuality = 100, longEdge = 6144)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))

            val state = f.coordinator.state.value
            assertTrue("expected Succeeded but was $state", state is ExportState.Succeeded)
            val result = (state as ExportState.Succeeded).result

            assertEquals(1, f.env.outputs.size)
            val output = f.env.outputs.single()
            assertEquals(6144, output.width)
            assertEquals(6144, output.height)
            assertEquals(1, output.pngCalls)
            assertEquals(emptyList<Int>(), output.jpegCalls)
            assertEquals(listOf(ExportImageFormat.PNG to 100), output.formatCalls)
            assertTrue(output.recycled >= 1)

            val renderParams = f.env.renderers.single().params.single()
            assertEquals(6144, renderParams.width)
            assertEquals(6144, renderParams.height)

            assertEquals(0, publisher.legacyPublishCalls)
            assertEquals(1, publisher.formatPublishCalls)
            assertEquals(listOf(ExportImageFormat.PNG), publisher.formats)
            assertEquals(6144, publisher.capturedWidth)
            assertEquals(6144, publisher.capturedHeight)
            assertTrue(
                "display name must use .png: ${publisher.capturedName}",
                publisher.capturedName.orEmpty().matches(Regex("PhotoMosaic_\\d{8}_\\d{6}_\\d{3}\\.png")),
            )
            assertEquals("ENC-PNG-100-6144x6144", String(publisher.capturedBytes!!))

            assertNotNull("journal should exist during render", journalDuringRender)
            assertEquals(publisher.capturedName, journalDuringRender?.displayName)
            assertEquals("RENDER", journalDuringRender?.phase)
            assertNull("journal removed after success", f.journal())
            assertEquals(emptyList<String>(), f.tempNames())

            assertEquals(ExportImageFormat.PNG, result.outputFormat)
            assertEquals(0, result.jpegQuality)
            assertEquals(6144, result.actualLongEdge)
            assertEquals(6144, result.requestedLongEdge)
            assertFalse(result.autoDowngraded)
            assertEquals(6144, result.width)
            assertEquals(6144, result.height)
            assertEquals(ExportTier.HIGH, result.tier)
            assertEquals(ExportTier.HIGH, result.requestedTier)
            assertEquals(ExportFormat.JPEG, result.format)
            assertEquals("Pictures/PhotoMosaic", result.relativeLocation)
            assertEquals(publisher.capturedBytes!!.size.toLong(), result.byteCount)
            assertEquals(0L, result.elapsedMillis)

            val running = runningHistory(f)
            assertTrue(running.isNotEmpty())
            assertTrue(running.all { it.requestedLongEdge == 6144 && it.activeLongEdge == 6144 })
            assertTrue(running.all { it.outputFormat == ExportImageFormat.PNG && it.jpegQuality == 100 })
            assertTrue(running.all { it.requestedTier == ExportTier.HIGH && it.activeTier == ExportTier.HIGH })
            assertEquals(listOf(0, 1, 2, 3), running.filter { it.stage == ExportStage.RENDERING }.map { it.completedCells })
            assertTrue(running.none { it.isRetryAfterOom })
        } finally {
            f.close()
        }
    }

    @Test
    fun jpegExport_at8k_usesSelectedQualityAndJpgExtension() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 512, false), 8L * gib)
        try {
            val publisher = RecordingPublisher()
            f.env.publisherFactory = { publisher }
            val options = ExportOptions(format = ExportImageFormat.JPEG, jpegQuality = 97, longEdge = 8192)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))

            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            val output = f.env.outputs.single()
            assertEquals(8192, output.width)
            assertEquals(8192, output.height)
            assertEquals(listOf(97), output.jpegCalls)
            assertEquals(0, output.pngCalls)
            assertEquals(listOf(ExportImageFormat.JPEG to 97), output.formatCalls)

            assertEquals(1, publisher.formatPublishCalls)
            assertEquals(0, publisher.legacyPublishCalls)
            assertEquals(listOf(ExportImageFormat.JPEG), publisher.formats)
            assertTrue(publisher.capturedName.orEmpty().matches(Regex("PhotoMosaic_\\d{8}_\\d{6}_\\d{3}\\.jpg")))
            assertEquals("ENC-JPEG-97-8192x8192", String(publisher.capturedBytes!!))

            assertEquals(ExportImageFormat.JPEG, result.outputFormat)
            assertEquals(97, result.jpegQuality)
            assertEquals(8192, result.actualLongEdge)
            assertEquals(8192, result.requestedLongEdge)
            assertFalse(result.autoDowngraded)
            assertEquals(8192, result.width)
            assertEquals(8192, result.height)
            assertEquals(emptyList<String>(), f.tempNames())
            assertNull(f.journal())
        } finally {
            f.close()
        }
    }

    @Test
    fun jpegQuality100_isPassedVerbatimToEncoder() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 512, false), 8L * gib)
        try {
            val options = ExportOptions(format = ExportImageFormat.JPEG, jpegQuality = 100, longEdge = 6144)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(listOf(100), f.env.outputs.single().jpegCalls)
            assertEquals(100, result.jpegQuality)
            assertEquals(6144, result.actualLongEdge)
            assertEquals("ENC-JPEG-100-6144x6144", String(f.env.publishers.single().capturedBytes!!))
        } finally {
            f.close()
        }
    }

    @Test
    fun pngWithNullLongEdge_fallsBackToRequestedTierEdge() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 512, false), 8L * gib)
        try {
            val publisher = RecordingPublisher()
            f.env.publisherFactory = { publisher }
            val options = ExportOptions(format = ExportImageFormat.PNG, jpegQuality = 92, longEdge = null)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.BALANCED, options), ExportTarget.Gallery))
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(3072, result.width)
            assertEquals(3072, result.height)
            assertEquals(3072, result.actualLongEdge)
            assertEquals(3072, result.requestedLongEdge)
            assertEquals(ExportTier.BALANCED, result.tier)
            assertEquals(ExportTier.BALANCED, result.requestedTier)
            assertFalse(result.autoDowngraded)
            assertEquals(ExportImageFormat.PNG, result.outputFormat)
            assertEquals(1, f.env.outputs.single().pngCalls)
            assertTrue(f.env.outputs.single().jpegCalls.isEmpty())
            assertEquals(listOf(ExportImageFormat.PNG), publisher.formats)
            assertEquals(1, f.env.outputs.size)
            assertEquals(3072, f.env.outputs.single().width)
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- downgrade chain

    @Test
    fun oomDuringRender_downgradesFrom6kTo4k_andReportsActualDimensions() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 576, false), 4L * gib)
        try {
            val publisher = RecordingPublisher()
            f.env.publisherFactory = { publisher }
            f.env.rendererFactory = { params ->
                RecordingRenderer().apply {
                    action = { p, _, onProgress ->
                        if (p.width > 4096) throw OutOfMemoryError("simulated render OOM")
                        var done = 0
                        for (op in p.plan.ops) if (op.photoId != null) onProgress(++done)
                    }
                }
            }
            val options = ExportOptions(format = ExportImageFormat.PNG, jpegQuality = 100, longEdge = 6144)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))

            val state = f.coordinator.state.value
            assertTrue("expected Succeeded but was $state", state is ExportState.Succeeded)
            val result = (state as ExportState.Succeeded).result
            assertEquals(listOf(6144, 4096), f.env.outputs.map { it.width })
            assertTrue(f.env.outputs[0].recycled >= 1)
            assertTrue(f.env.outputs[1].recycled >= 1)
            assertEquals(2, f.env.renderers.size)
            assertTrue(f.env.renderers.all { it.released == 1 })

            assertEquals(4096, result.width)
            assertEquals(4096, result.height)
            assertEquals(4096, result.actualLongEdge)
            assertEquals(6144, result.requestedLongEdge)
            assertTrue(result.autoDowngraded)
            assertEquals(ExportImageFormat.PNG, result.outputFormat)
            assertEquals(0, result.jpegQuality)
            assertEquals(ExportTier.HIGH, result.tier)
            assertEquals(ExportTier.HIGH, result.requestedTier)
            assertTrue(result.displayName.matches(Regex("PhotoMosaic_\\d{8}_\\d{6}_\\d{3}\\.png")))
            assertEquals(1, publisher.formatPublishCalls)
            assertEquals(listOf(ExportImageFormat.PNG), publisher.formats)
            assertEquals(4096, publisher.capturedWidth)
            assertEquals("ENC-PNG-100-4096x4096", String(publisher.capturedBytes!!))
            assertEquals(1, f.env.outputs.single { it.width == 4096 }.pngCalls)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())

            val running = runningHistory(f)
            val firstAttempt = running.filter { !it.isRetryAfterOom && it.activeLongEdge == 6144 }
            val secondAttempt = running.filter { it.isRetryAfterOom }
            assertTrue(firstAttempt.isNotEmpty())
            assertTrue(secondAttempt.isNotEmpty())
            assertTrue(secondAttempt.all { it.activeLongEdge == 4096 && it.requestedLongEdge == 6144 })
            assertEquals(listOf(0, 1, 2, 3), secondAttempt.filter { it.stage == ExportStage.RENDERING }.map { it.completedCells })
        } finally {
            f.close()
        }
    }

    @Test
    fun oomDuringEncode_keepsFormatAndQualityOnRetry() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 512, false), 8L * gib)
        try {
            val publisher = RecordingPublisher()
            f.env.publisherFactory = { publisher }
            f.env.outputFactory = { w, h ->
                RecordingOutput(w, h).also { output ->
                    if (w > 6144) {
                        output.encodeAction = { _, _, _ -> throw OutOfMemoryError("simulated encode OOM") }
                    }
                }
            }
            val options = ExportOptions(format = ExportImageFormat.JPEG, jpegQuality = 100, longEdge = 8192)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))

            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(listOf(8192, 6144), f.env.outputs.map { it.width })
            assertTrue(f.env.outputs[0].recycled >= 1)
            assertEquals(listOf(100), f.env.outputs[1].jpegCalls)
            assertEquals(6144, result.width)
            assertEquals(6144, result.actualLongEdge)
            assertEquals(8192, result.requestedLongEdge)
            assertTrue(result.autoDowngraded)
            assertEquals(ExportImageFormat.JPEG, result.outputFormat)
            assertEquals(100, result.jpegQuality)
            assertEquals(1, publisher.formatPublishCalls)
            assertEquals(listOf(ExportImageFormat.JPEG), publisher.formats)
            assertTrue(publisher.capturedName.orEmpty().endsWith(".jpg"))
            assertEquals("ENC-JPEG-100-6144x6144", String(publisher.capturedBytes!!))
            assertEquals(emptyList<String>(), f.tempNames())
            assertNull(f.journal())
        } finally {
            f.close()
        }
    }

    @Test
    fun oomOnEveryAttempt_failsAfterFullPresetChainAndCleansUp() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 576, false), 4L * gib)
        try {
            f.env.rendererFactory = {
                RecordingRenderer().apply { action = { _, _, _ -> throw OutOfMemoryError("always") } }
            }
            val options = ExportOptions(format = ExportImageFormat.PNG, jpegQuality = 100, longEdge = 6144)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))

            val state = f.coordinator.state.value
            assertTrue("expected Failed but was $state", state is ExportState.Failed)
            val failed = state as ExportState.Failed
            assertEquals(ExportErrorCode.OUT_OF_MEMORY, failed.failure.code)
            assertEquals("out_of_memory", failed.failure.detail)
            assertEquals(listOf(6144, 4096, 3072, 2048), f.env.outputs.map { it.width })
            assertTrue(f.env.outputs.all { it.recycled >= 1 })
            assertTrue(f.env.renderers.all { it.released == 1 })
            assertTrue(f.env.publishers.isEmpty())
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
            val running = runningHistory(f)
            assertTrue(running.any { it.activeLongEdge == 2048 && it.isRetryAfterOom && it.requestedLongEdge == 6144 })
        } finally {
            f.close()
        }
    }

    @Test
    fun requestedAboveDeviceMax_startsAtHighestSafePresetAndReportsDowngrade() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 512, false), 8L * gib)
        try {
            val options = ExportOptions(format = ExportImageFormat.PNG, jpegQuality = 92, longEdge = 10000)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))

            val running = runningHistory(f)
            assertTrue(running.isNotEmpty())
            assertTrue(running.all { it.requestedLongEdge == 10000 && it.activeLongEdge == 8192 })
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(8192, result.width)
            assertEquals(8192, result.height)
            assertEquals(8192, result.actualLongEdge)
            assertEquals(10000, result.requestedLongEdge)
            assertTrue(result.autoDowngraded)
            assertEquals(ExportImageFormat.PNG, result.outputFormat)
            assertEquals(1, f.env.outputs.size)
            assertEquals(8192, f.env.outputs.single().width)
        } finally {
            f.close()
        }
    }

    @Test
    fun nonSquareFrame_highResDimensionsFollowFrameAspect() = runTest {
        val f = Fixture(
            UnconfinedTestDispatcher(testScheduler),
            DeviceProfile(512, 576, false),
            4L * gib,
            frame = FrameRatio.PORTRAIT_4_5,
        )
        try {
            val options = ExportOptions(format = ExportImageFormat.JPEG, jpegQuality = 97, longEdge = 6144)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(4915, result.width)
            assertEquals(6144, result.height)
            assertEquals(6144, result.actualLongEdge)
            assertEquals(4915, f.env.outputs.single().width)
            assertEquals(6144, f.env.outputs.single().height)
            assertEquals(4915, f.env.renderers.single().params.single().width)
            assertEquals(6144, f.env.renderers.single().params.single().height)
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- validation / legacy

    @Test
    fun invalidOptions_areRejectedWithoutStartingWork() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 512, false), 8L * gib)
        try {
            val invalid = listOf(
                ExportOptions(ExportImageFormat.JPEG, 0, 4096),
                ExportOptions(ExportImageFormat.JPEG, 101, 4096),
                ExportOptions(ExportImageFormat.PNG, 92, 2047),
                ExportOptions(ExportImageFormat.PNG, 92, 12289),
                ExportOptions(ExportImageFormat.JPEG, 97, 2047),
            )
            for (options in invalid) {
                assertFalse("options $options must be rejected", f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))
                assertEquals(ExportState.Idle, f.coordinator.state.value)
            }
            assertTrue(f.env.outputs.isEmpty())
            assertTrue(f.env.renderers.isEmpty())
            assertTrue(f.env.publishers.isEmpty())
            assertTrue(f.env.stateHistory.none { it is ExportState.Running })
        } finally {
            f.close()
        }
    }

    @Test
    fun legacyThreeArgRequest_staysOnOldJpegPipeline() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 512, false), 8L * gib)
        try {
            val publisher = RecordingPublisher()
            f.env.publisherFactory = { publisher }
            val legacyRequest = ExportRequest(projectId, f.plan, ExportTier.HIGH)
            assertTrue(legacyRequest.options.isLegacy)
            assertTrue(f.coordinator.startExport(legacyRequest, ExportTarget.Gallery))

            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            val output = f.env.outputs.single()
            assertEquals(4096, output.width)
            assertEquals(listOf(EXPORT_JPEG_QUALITY), output.jpegCalls)
            assertEquals(0, output.pngCalls)
            assertEquals(1, publisher.legacyPublishCalls)
            assertEquals(0, publisher.formatPublishCalls)
            assertEquals(ExportFormat.JPEG, result.format)
            assertEquals(ExportImageFormat.JPEG, result.outputFormat)
            assertEquals(92, result.jpegQuality)
            assertEquals(0, result.actualLongEdge)
            assertEquals(0, result.requestedLongEdge)
            assertFalse(result.autoDowngraded)
            assertTrue(result.displayName.matches(Regex("PhotoMosaic_\\d{8}_\\d{6}_\\d{3}\\.jpg")))
            val running = runningHistory(f)
            assertTrue(running.isNotEmpty())
            assertTrue(running.all { it.activeLongEdge == 0 && it.requestedLongEdge == 0 && it.jpegQuality == 92 })
            assertEquals(ExportTier.HIGH, result.tier)
            assertEquals(ExportTier.HIGH, result.requestedTier)
        } finally {
            f.close()
        }
    }

    @Test
    fun cancelDuringPngRender_cleansTempAndJournalWithoutPublishing() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), DeviceProfile(512, 576, false), 4L * gib)
        try {
            val gate = CompletableDeferred<Unit>()
            val renderer = RecordingRenderer().apply {
                action = { _, _, onProgress ->
                    onProgress(1)
                    gate.await()
                }
            }
            f.env.rendererFactory = { renderer }
            val options = ExportOptions(format = ExportImageFormat.PNG, jpegQuality = 100, longEdge = 6144)
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, options), ExportTarget.Gallery))
            val running = f.coordinator.state.value as ExportState.Running
            assertEquals(ExportStage.RENDERING, running.stage)
            assertEquals(6144, running.activeLongEdge)
            assertEquals(ExportImageFormat.PNG, running.outputFormat)
            assertNotNull("journal exists while rendering", f.journal())

            f.coordinator.cancelExport()
            advanceUntilIdle()

            assertEquals(ExportState.Cancelled(projectId), f.coordinator.state.value)
            assertTrue(f.env.outputs.single().recycled >= 1)
            assertTrue(renderer.released == 1)
            assertTrue(f.env.publishers.isEmpty())
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun documentPublisher_formatAwareFallbackExtension() = runTest {
        val png = File(temp.root, "src.png").apply { writeBytes("PNG-BYTES".toByteArray()) }
        val access = SimpleSafAccess().apply { queryAction = { null } }
        val pngPub = DocumentPublisher(access, "chosen").publishWithFormat(
            sourceFile = png,
            displayName = "chosen.png",
            width = 64,
            height = 64,
            format = ExportImageFormat.PNG,
            onPendingUri = {},
            onCommit = { true },
            onCommitFailed = {},
        )
        assertEquals("export.png", pngPub.displayName)
        assertNull(pngPub.relativeLocation)
        assertArrayEquals("PNG-BYTES".toByteArray(), access.bytes)

        val jpg = File(temp.root, "src.jpg").apply { writeBytes("JPG-BYTES".toByteArray()) }
        val jpgPub = DocumentPublisher(SimpleSafAccess().apply { queryAction = { null } }, "chosen").publish(
            jpgFile = jpg,
            displayName = "chosen.jpg",
            width = 64,
            height = 64,
            onPendingUri = {},
            onCommit = { true },
            onCommitFailed = {},
        )
        assertEquals("export.jpg", jpgPub.displayName)
    }

    // -------------------------------------------------------------------------------------------- fakes

    private class RecordingOutput(override val width: Int, override val height: Int) : ExportOutput {
        override val bitmap: Bitmap? = null
        var recycled = 0
        val jpegCalls = mutableListOf<Int>()
        var pngCalls = 0
        val formatCalls = mutableListOf<Pair<ExportImageFormat, Int>>()
        var encodeAction: (ExportImageFormat, Int, OutputStream) -> Boolean = { format, quality, out ->
            out.write("ENC-${format.name}-$quality-${width}x$height".toByteArray())
            true
        }

        override fun encodeJpeg(quality: Int, out: OutputStream): Boolean {
            jpegCalls += quality
            formatCalls += ExportImageFormat.JPEG to quality
            return encodeAction(ExportImageFormat.JPEG, quality, out)
        }

        override fun encodePng(out: OutputStream): Boolean {
            pngCalls++
            formatCalls += ExportImageFormat.PNG to 100
            return encodeAction(ExportImageFormat.PNG, 100, out)
        }

        override fun recycle() {
            recycled++
        }
    }

    private class RecordingRenderer : ExportRenderer {
        val params = mutableListOf<RenderParams>()
        var released = 0
        var onRender: (RenderParams) -> Unit = {}
        var action: suspend (RenderParams, Map<String, RenderMaterial>, (Int) -> Unit) -> Unit =
            { p, _, onProgress ->
                var done = 0
                for (op in p.plan.ops) {
                    if (op.photoId != null) onProgress(++done)
                }
            }

        override suspend fun render(params: RenderParams, materials: Map<String, RenderMaterial>, onProgress: (Int) -> Unit) {
            this.params += params
            onRender(params)
            action(params, materials, onProgress)
        }

        override fun release() {
            released++
        }
    }

    private class RecordingPublisher : ExportPublisher {
        var legacyPublishCalls = 0
        var formatPublishCalls = 0
        val formats = mutableListOf<ExportImageFormat>()
        var capturedBytes: ByteArray? = null
        var capturedName: String? = null
        var capturedWidth = 0
        var capturedHeight = 0
        var cleanupCalls = 0
        var releaseCalls = 0

        private fun record(
            file: File,
            displayName: String,
            width: Int,
            height: Int,
            format: ExportImageFormat,
            onPendingUri: (String?) -> Unit,
            onCommit: () -> Boolean,
        ): Publication {
            if (!file.isFile) throw AssertionError("publisher expected finished temp file")
            capturedBytes = file.readBytes()
            capturedName = displayName
            capturedWidth = width
            capturedHeight = height
            onPendingUri("content://media/external/images/media/77")
            if (!onCommit()) throw CancellationException("commit_rejected")
            return Publication("content://media/external/images/media/77", displayName, GALLERY_RELATIVE_PATH)
        }

        override suspend fun publish(
            jpgFile: File,
            displayName: String,
            width: Int,
            height: Int,
            onPendingUri: (String?) -> Unit,
            onCommit: () -> Boolean,
            onCommitFailed: () -> Unit,
        ): Publication {
            legacyPublishCalls++
            return record(jpgFile, displayName, width, height, ExportImageFormat.JPEG, onPendingUri, onCommit)
        }

        override suspend fun publishWithFormat(
            sourceFile: File,
            displayName: String,
            width: Int,
            height: Int,
            format: ExportImageFormat,
            onPendingUri: (String?) -> Unit,
            onCommit: () -> Boolean,
            onCommitFailed: () -> Unit,
        ): Publication {
            formatPublishCalls++
            formats += format
            return record(sourceFile, displayName, width, height, format, onPendingUri, onCommit)
        }

        override fun cleanupPending() {
            cleanupCalls++
        }

        override fun release() {
            releaseCalls++
        }
    }

    private class RecordingEnv(private val cacheDir: File, private val totalMemBytes: Long?) : ExportEnvironment {
        override val workDir: File = File(cacheDir, "export-tmp")
        override val supportsGallery: Boolean = true
        var now = 0L
        override val clock: () -> Long = { now }
        override var newId: () -> String = { "run1" }
        val outputs = mutableListOf<RecordingOutput>()
        val renderers = mutableListOf<RecordingRenderer>()
        val publishers = mutableListOf<RecordingPublisher>()
        val stateHistory = mutableListOf<ExportState>()
        var outputFactory: (Int, Int) -> RecordingOutput = { w, h -> RecordingOutput(w, h) }
        var rendererFactory: (RenderParams) -> RecordingRenderer = { RecordingRenderer() }
        var publisherFactory: (ExportTarget) -> RecordingPublisher = { RecordingPublisher() }

        override fun createOutput(width: Int, height: Int): ExportOutput =
            outputFactory(width, height).also { outputs += it }

        override fun createRenderer(params: RenderParams): ExportRenderer =
            rendererFactory(params).also { renderers += it }

        override fun createPublisher(target: ExportTarget): ExportPublisher =
            publisherFactory(target).also { publishers += it }

        override fun deletePendingUri(uri: String) = Unit

        override fun deviceTotalMemBytes(): Long? = totalMemBytes
    }

    private class RecordingProjects : ProjectRepository {
        val photos = mutableListOf<PhotoRecord>()
        override fun observeProjects(): Flow<List<ProjectSummary>> = flowOf(emptyList())
        override fun observeProject(projectId: String): Flow<ProjectRecord?> = flowOf(null)
        override fun observePhotos(projectId: String): Flow<List<PhotoRecord>> = flowOf(photos.toList())
        override suspend fun getProject(projectId: String): ProjectRecord? = null
        override suspend fun getPhotos(projectId: String): List<PhotoRecord> = photos.toList()
        override suspend fun createProject(mode: ProjectMode): ProjectRecord = throw UnsupportedOperationException()
        override suspend fun renameProject(projectId: String, name: String) = Unit
        override suspend fun updateSettings(projectId: String, transform: (ProjectSettings) -> ProjectSettings): ProjectRecord? = null
        override suspend fun setMainPhoto(projectId: String, photoId: String?): Boolean = false
        override suspend fun markPhotoUnavailable(projectId: String, photoId: String, reason: PhotoFailureReason) = Unit
        override suspend fun deleteProject(projectId: String) = Unit
        override suspend fun deleteAllLocalData() = Unit
    }

    private class RecordingCopies : WorkingCopyStore {
        val files = HashMap<String, File>()
        override fun projectDir(projectId: String): File = File("unused-project-dir")
        override fun fileFor(projectId: String, photoId: String): File = files[photoId] ?: File("missing-$photoId")
        override suspend fun deletePhoto(projectId: String, photoId: String) = Unit
        override suspend fun deleteProject(projectId: String) = Unit
    }

    private class SimpleSafAccess : SafDocumentAccess {
        var bytes: ByteArray? = null
        var queryAction: suspend () -> String? = { null }

        override fun openOutputStream(): OutputStream = object : OutputStream() {
            private val buffer = ByteArrayOutputStream()
            override fun write(b: Int) {
                buffer.write(b)
            }

            override fun close() {
                bytes = buffer.toByteArray()
                super.close()
            }
        }

        override suspend fun queryDisplayName(): String? = queryAction()

        override fun deleteDocument(): Boolean = true
    }
}
