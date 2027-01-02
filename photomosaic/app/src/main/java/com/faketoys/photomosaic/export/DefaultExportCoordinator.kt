package com.faketoys.photomosaic.export

import android.content.Context
import com.faketoys.photomosaic.contract.DeviceProfileProvider
import com.faketoys.photomosaic.contract.ExportCoordinator
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportFailure
import com.faketoys.photomosaic.contract.ExportFormat
import com.faketoys.photomosaic.contract.ExportRequest
import com.faketoys.photomosaic.contract.ExportStage
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.ExportSuccess
import com.faketoys.photomosaic.contract.ExportTarget
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.ExportTierPolicy
import com.faketoys.photomosaic.contract.EXPORT_JPEG_QUALITY
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectRepository
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.WorkingCopyStore
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Single owner of the export state machine (engineering contract section 10).
 *
 * Pipeline: preflight -> per-tier { draw ARGB_8888 bitmap with bounded L3 decode cache -> JPEG q=92 into
 * `<id>.part` -> rename `<id>.jpg` -> publish to Gallery/SAF }. The bitmap is recycled before saving and no full
 * resolution source is ever decoded. A run-scoped `active-<runId>.json` journal makes every stage crash-recoverable;
 * a single OutOfMemoryError restarts the attempt chain from a fresh output at the next lower tier, keeping the journal.
 */
class DefaultExportCoordinator internal constructor(
    private val projects: ProjectRepository,
    private val workingCopies: WorkingCopyStore,
    private val deviceProfile: DeviceProfileProvider,
    private val appScope: CoroutineScope,
    private val env: ExportEnvironment,
) : ExportCoordinator {

    constructor(
        context: Context,
        projects: ProjectRepository,
        workingCopies: WorkingCopyStore,
        deviceProfile: DeviceProfileProvider,
        appScope: CoroutineScope,
    ) : this(projects, workingCopies, deviceProfile, appScope, AndroidExportEnvironment(context))

    private val lock = Any()

    /**
     * Test-only observer invoked synchronously (under [lock]) for every accepted state transition,
     * including intermediate progress values that [kotlinx.coroutines.flow.StateFlow] conflation drops.
     * Never invoked for stale attempts rejected by the token guard.
     */
    internal var stateObserver: ((ExportState) -> Unit)? = null
    private val mutableState = MutableStateFlow<ExportState>(ExportState.Idle)
    override val state: StateFlow<ExportState> = mutableState.asStateFlow()

    private var job: Job? = null
    private var runToken: Long = 0L
    private var committedRunToken: Long? = null

    init {
        recoverOnStartup()
    }

    // ---------------------------------------------------------------------------------------------- recovery

    private fun recoverOnStartup() {
        val dir = env.workDir
        if (!dir.isDirectory) return
        val entries = ExportJournals.scan(dir)
        // Delete pending destinations before removing the journals/temp files that describe them.
        for (entry in entries) {
            val pending = entry.journal?.pendingUri ?: continue
            try {
                env.deletePendingUri(pending)
            } catch (_: Throwable) {
                // Best effort: a stale pending row/document must never crash startup recovery.
            }
        }
        val hadLeftovers = dir.listFiles()?.isNotEmpty() == true
        deleteChildren(dir)
        val latest = entries.lastOrNull { it.journal != null }
        when {
            latest != null -> mutableState.value = ExportState.Interrupted(latest.journal?.projectId)
            hadLeftovers -> mutableState.value = ExportState.Interrupted(null)
        }
    }

    private fun deleteChildren(dir: File) {
        val children = dir.listFiles() ?: return
        for (child in children) {
            try {
                child.deleteRecursively()
            } catch (_: Throwable) {
                // best effort: leftover temp files are harmless and retried on the next startup
            }
        }
    }

    // ------------------------------------------------------------------------------------------ public control

    override fun startExport(request: ExportRequest, target: ExportTarget): Boolean {
        val profile = deviceProfile.current()
        val attempts = ExportTierPolicy.attemptTiers(profile, request.tier)
        val plan = request.plan
        synchronized(lock) {
            if (mutableState.value is ExportState.Running) return false
            if (plan.projectId != request.projectId) return false
            if (attempts.isEmpty()) return false
            if (target is ExportTarget.Gallery && !env.supportsGallery) {
                mutableState.value = ExportState.Failed(
                    request.projectId,
                    ExportFailure(ExportErrorCode.INVALID_REQUEST, "gallery_requires_api29"),
                )
                return true
            }
            runToken++
            val token = runToken
            mutableState.value = ExportState.Running(
                projectId = request.projectId,
                requestedTier = request.tier,
                activeTier = attempts.first(),
                stage = ExportStage.PREPARING,
                completedCells = 0,
                totalCells = plan.cellCount,
                isRetryAfterOom = false,
            )
            job = appScope.launch { runExport(token, request, target, attempts) }
            return true
        }
    }

    override fun cancelExport() {
        val toCancel: Job?
        synchronized(lock) {
            val current = mutableState.value
            if (current !is ExportState.Running) return
            // Once the destination became visible, cancelling cannot un-publish it; report Succeeded honestly.
            if (committedRunToken == runToken) return
            runToken++
            toCancel = job
            job = null
            val cancelled = ExportState.Cancelled(current.projectId)
            mutableState.value = cancelled
            stateObserver?.invoke(cancelled)
        }
        toCancel?.cancel()
    }

    override fun acknowledgeTerminal() {
        synchronized(lock) {
            when (mutableState.value) {
                is ExportState.Succeeded,
                is ExportState.Failed,
                is ExportState.Cancelled,
                is ExportState.Interrupted,
                -> mutableState.value = ExportState.Idle
                else -> Unit
            }
        }
    }

    private fun emitIfCurrent(token: Long, newState: ExportState): Boolean = synchronized(lock) {
        val isOwner = token == runToken ||
            (token == committedRunToken && newState is ExportState.Succeeded)
        if (!isOwner) return false
        mutableState.value = newState
        stateObserver?.invoke(newState)
        true
    }

    /** Atomic commit point immediately before the destination is finalized/visible. */
    private fun claimPublication(token: Long): Boolean = synchronized(lock) {
        if (token != runToken || committedRunToken != null) return false
        committedRunToken = token
        true
    }

    private fun rollbackPublication(token: Long) {
        synchronized(lock) {
            if (committedRunToken == token) committedRunToken = null
        }
    }

    // ---------------------------------------------------------------------------------------------- pipeline

    private suspend fun runExport(
        token: Long,
        request: ExportRequest,
        target: ExportTarget,
        attempts: List<ExportTier>,
    ) {
        val projectId = request.projectId
        val plan = request.plan
        val total = plan.cellCount
        val startedAt = env.clock()
        val dir = env.workDir
        val runId = env.newId()
        if (runId.isBlank()) {
            emitIfCurrent(
                token,
                ExportState.Failed(request.projectId, ExportFailure(ExportErrorCode.ENCODE_FAILED, "temp_id_unavailable")),
            )
            return
        }
        val journal = ExportJournalFile(dir, ExportJournals.fileNameFor(runId))

        var output: ExportOutput? = null
        var renderer: ExportRenderer? = null
        var publisher: ExportPublisher? = null
        var partFile: File? = null
        var jpgFile: File? = null
        var tempBase: String? = runId
        var displayName: String? = null
        var pendingUri: String? = null
        var journalOnDisk = false
        var stage = ExportStage.PREPARING

        fun releaseOutput() {
            val o = output ?: return
            output = null
            try {
                o.recycle()
            } catch (_: Throwable) {
            }
        }

        fun releaseRenderer() {
            val r = renderer ?: return
            renderer = null
            try {
                r.release()
            } catch (_: Throwable) {
            }
        }

        fun releasePublisherCleanly() {
            val p = publisher ?: return
            try {
                p.cleanupPending()
            } catch (_: Throwable) {
            }
            publisher = null
            try {
                p.release()
            } catch (_: Throwable) {
            }
        }

        fun releasePublisherHandle() {
            val p = publisher ?: return
            publisher = null
            try {
                p.release()
            } catch (_: Throwable) {
            }
        }

        fun deleteTempFiles() {
            try {
                partFile?.delete()
            } catch (_: Throwable) {
            }
            try {
                jpgFile?.delete()
            } catch (_: Throwable) {
            }
            partFile = null
            jpgFile = null
        }

        /** OOM between attempts: free everything, keep the journal (RENDER, pendingUri=null) for the next tier. */
        fun cleanupAttemptForOom() {
            releaseOutput()
            releaseRenderer()
            releasePublisherCleanly()
            deleteTempFiles()
            val base = tempBase
            if (base != null) {
                val name = displayName
                try {
                    journal.write(
                        ExportJournal(
                            version = 1,
                            runId = runId,
                            projectId = projectId,
                            phase = PHASE_RENDER,
                            tempBase = base,
                            pendingUri = null,
                            displayName = name,
                            startedAtMillis = startedAt,
                        ),
                    )
                    journalOnDisk = true
                } catch (_: Throwable) {
                    // The previous journal record stays valid: it still points at the same tempBase.
                }
            }
        }

        fun cleanupAfterAbort() {
            releaseOutput()
            releaseRenderer()
            releasePublisherCleanly()
            deleteTempFiles()
            if (journalOnDisk) {
                try {
                    journal.delete()
                } catch (_: Throwable) {
                }
                journalOnDisk = false
            }
        }

        fun cleanupAfterSuccess() {
            releaseOutput()
            releaseRenderer()
            releasePublisherHandle()
            try {
                journal.delete()
            } catch (_: Throwable) {
            }
            journalOnDisk = false
        }

        fun emitFailure(code: ExportErrorCode, detail: String, affected: List<String> = emptyList()): Boolean =
            emitIfCurrent(token, ExportState.Failed(projectId, ExportFailure(code, detail, affected)))

        try {
            // ------------------------------------------------------------------------------------ preflight
            currentCoroutineContext().ensureActive()
            val photos = projects.getPhotos(projectId).associateBy { it.id }
            val missing = LinkedHashSet<String>()
            val toMarkUnavailable = LinkedHashSet<String>()
            val validatedFiles = HashMap<String, File>()
            for (photoId in plan.usedPhotoIds) {
                val record = photos[photoId]
                val file = try {
                    workingCopies.fileFor(projectId, photoId)
                } catch (_: Throwable) {
                    null
                }
                val fileOk = file != null && file.isFile && file.length() > 0L
                val recordOk = record != null &&
                    record.state == PhotoState.READY &&
                    (record.width ?: 0) > 0 &&
                    (record.height ?: 0) > 0
                if (recordOk && fileOk) {
                    validatedFiles[photoId] = file!!
                } else {
                    missing.add(photoId)
                    if (record != null && record.state == PhotoState.READY && !fileOk) toMarkUnavailable.add(photoId)
                }
            }
            if (missing.isNotEmpty()) {
                for (id in toMarkUnavailable) {
                    try {
                        projects.markPhotoUnavailable(projectId, id, PhotoFailureReason.INTERNAL_COPY_MISSING)
                    } catch (ce: CancellationException) {
                        throw ce
                    } catch (_: Throwable) {
                    }
                }
                cleanupAfterAbort()
                emitFailure(ExportErrorCode.MATERIAL_UNAVAILABLE, "preflight_missing", missing.toList())
                return
            }
            val usedSet = plan.usedPhotoIds.toSet()
            val photoOps = plan.ops.filter { it.photoId != null }
            val opsValid = photoOps.size == plan.cellCount &&
                photoOps.all { op -> op.srcCrop != null && op.photoId in usedSet } &&
                plan.ops.all { it.photoId != null || it.fillArgb != null }
            if (!opsValid) {
                cleanupAfterAbort()
                emitFailure(ExportErrorCode.INVALID_REQUEST, "invalid_plan")
                return
            }

            val materials = HashMap<String, RenderMaterial>(plan.usedPhotoIds.size * 2)
            for (id in plan.usedPhotoIds) {
                val record = photos.getValue(id)
                materials[id] = RenderMaterial(id, validatedFiles.getValue(id), record.width ?: 0, record.height ?: 0)
            }

            // ------------------------------------------------------------------------------------ tier chain
            var success: ExportSuccess? = null
            var failure: ExportFailure? = null

            for ((index, tier) in attempts.withIndex()) {
                val retryAfterOom = index > 0
                val dims = ExportTierPolicy.dimensions(plan.frame, tier)
                stage = ExportStage.PREPARING
                if (!emitIfCurrent(
                        token,
                        ExportState.Running(projectId, request.tier, tier, ExportStage.PREPARING, 0, total, retryAfterOom),
                    )
                ) {
                    throw CancellationException("superseded")
                }
                try {
                    currentCoroutineContext().ensureActive()
                    if (!dir.isDirectory && !dir.mkdirs() && !dir.isDirectory) {
                        throw ExportFailureException(ExportErrorCode.ENCODE_FAILED, "temp_dir_unavailable")
                    }
                    val name = displayName ?: "PhotoMosaic_${formatExportTimestamp(startedAt)}.jpg"
                    try {
                        journal.write(
                            ExportJournal(
                                version = 1,
                                runId = runId,
                                projectId = projectId,
                                phase = PHASE_RENDER,
                                tempBase = runId,
                                pendingUri = null,
                                displayName = name,
                                startedAtMillis = startedAt,
                            ),
                        )
                    } catch (io: IOException) {
                        throw IoFailures.classify(io, ExportErrorCode.ENCODE_FAILED, "journal_failed")
                    }
                    displayName = name
                    journalOnDisk = true

                    val newOutput = env.createOutput(dims.width, dims.height)
                    output = newOutput
                    val newRenderer = env.createRenderer(
                        RenderParams(
                            plan = plan,
                            tier = tier,
                            width = dims.width,
                            height = dims.height,
                            output = newOutput,
                        ),
                    )
                    renderer = newRenderer

                    stage = ExportStage.RENDERING
                    if (!emitIfCurrent(
                            token,
                            ExportState.Running(projectId, request.tier, tier, ExportStage.RENDERING, 0, total, retryAfterOom),
                        )
                    ) {
                        throw CancellationException("superseded")
                    }
                    newRenderer.render(
                        RenderParams(
                            plan = plan,
                            tier = tier,
                            width = dims.width,
                            height = dims.height,
                            output = newOutput,
                        ),
                        materials,
                    ) { completed ->
                        emitIfCurrent(
                            token,
                            ExportState.Running(
                                projectId,
                                request.tier,
                                tier,
                                ExportStage.RENDERING,
                                completed.coerceIn(0, total),
                                total,
                                retryAfterOom,
                            ),
                        )
                    }
                    currentCoroutineContext().ensureActive()
                    if (!emitIfCurrent(
                            token,
                            ExportState.Running(projectId, request.tier, tier, ExportStage.ENCODING, total, total, retryAfterOom),
                        )
                    ) {
                        throw CancellationException("superseded")
                    }

                    stage = ExportStage.ENCODING
                    val base = tempBase!!
                    val part = File(dir, "$base.part")
                    partFile = part
                    val ok: Boolean = try {
                        FileOutputStream(part).use { fos ->
                            BufferedOutputStream(fos, 64 * 1024).use { buffered ->
                                val encoded = newOutput.encodeJpeg(EXPORT_JPEG_QUALITY, buffered)
                                buffered.flush()
                                encoded
                            }
                        }
                    } catch (ce: CancellationException) {
                        throw ce
                    } catch (oom: OutOfMemoryError) {
                        throw oom
                    } catch (io: IOException) {
                        throw IoFailures.classify(io, ExportErrorCode.ENCODE_FAILED, "encode_io")
                    } catch (t: Throwable) {
                        throw ExportFailureException(ExportErrorCode.ENCODE_FAILED, "encode_failed", cause = t)
                    }
                    if (!ok) {
                        try {
                            part.delete()
                        } catch (_: Throwable) {
                        }
                        partFile = null
                        throw ExportFailureException(ExportErrorCode.ENCODE_FAILED, "encode_false")
                    }
                    // The bitmap is no longer needed: recycle before touching the destination.
                    try {
                        newOutput.recycle()
                    } catch (_: Throwable) {
                    }
                    output = null
                    currentCoroutineContext().ensureActive()
                    val jpg = File(dir, "$base.jpg")
                    if (!part.renameTo(jpg)) {
                        try {
                            part.delete()
                        } catch (_: Throwable) {
                        }
                        partFile = null
                        throw ExportFailureException(ExportErrorCode.ENCODE_FAILED, "rename_failed")
                    }
                    partFile = null
                    jpgFile = jpg

                    stage = ExportStage.SAVING
                    if (!emitIfCurrent(
                            token,
                            ExportState.Running(projectId, request.tier, tier, ExportStage.SAVING, total, total, retryAfterOom),
                        )
                    ) {
                        throw CancellationException("superseded")
                    }
                    val journalName = displayName!!
                    try {
                        journal.write(
                            ExportJournal(
                                version = 1,
                                runId = runId,
                                projectId = projectId,
                                phase = PHASE_SAVING,
                                tempBase = base,
                                pendingUri = null,
                                displayName = journalName,
                                startedAtMillis = startedAt,
                            ),
                        )
                    } catch (io: IOException) {
                        throw IoFailures.classify(io, ExportErrorCode.SAVE_FAILED, "journal_failed")
                    }
                    journalOnDisk = true

                    val pub = env.createPublisher(target)
                    publisher = pub
                    val publication = pub.publish(
                        jpgFile = jpg,
                        displayName = journalName,
                        width = dims.width,
                        height = dims.height,
                        onPendingUri = { uri ->
                            pendingUri = uri
                            try {
                                journal.write(
                                    ExportJournal(
                                        version = 1,
                                        runId = runId,
                                        projectId = projectId,
                                        phase = PHASE_SAVING,
                                        tempBase = base,
                                        pendingUri = uri,
                                        displayName = journalName,
                                        startedAtMillis = startedAt,
                                    ),
                                )
                            } catch (io: IOException) {
                                throw io
                            }
                        },
                        onCommit = { claimPublication(token) },
                        onCommitFailed = { rollbackPublication(token) },
                    )
                    val byteCount = jpg.length()
                    try {
                        jpg.delete()
                    } catch (_: Throwable) {
                    }
                    jpgFile = null
                    try {
                        journal.delete()
                    } catch (_: Throwable) {
                    }
                    journalOnDisk = false
                    pendingUri = null
                    val result = ExportSuccess(
                        projectId = projectId,
                        outputUri = publication.outputUri,
                        displayName = publication.displayName,
                        relativeLocation = publication.relativeLocation,
                        width = dims.width,
                        height = dims.height,
                        tier = tier,
                        requestedTier = request.tier,
                        autoDowngraded = tier != attempts.first(),
                        format = ExportFormat.JPEG,
                        byteCount = byteCount,
                        elapsedMillis = (env.clock() - startedAt).coerceAtLeast(0L),
                    )
                    success = result
                    break
                } catch (oom: OutOfMemoryError) {
                    cleanupAttemptForOom()
                    if (index + 1 < attempts.size) {
                        continue
                    }
                    failure = ExportFailure(ExportErrorCode.OUT_OF_MEMORY, "out_of_memory")
                    break
                } catch (ce: CancellationException) {
                    throw ce
                } catch (fe: ExportFailureException) {
                    failure = ExportFailure(fe.code, fe.detail, fe.affectedPhotoIds)
                    break
                } catch (t: Throwable) {
                    failure = when (stage) {
                        ExportStage.SAVING -> ExportFailure(ExportErrorCode.SAVE_FAILED, "save_failed")
                        ExportStage.RENDERING -> ExportFailure(ExportErrorCode.ENCODE_FAILED, "render_failed")
                        ExportStage.ENCODING -> ExportFailure(ExportErrorCode.ENCODE_FAILED, "encode_failed")
                        ExportStage.PREPARING -> ExportFailure(ExportErrorCode.ENCODE_FAILED, "preparing_failed")
                    }
                    break
                }
            }

            if (success != null) {
                cleanupAfterSuccess()
                emitIfCurrent(token, ExportState.Succeeded(success))
            } else {
                cleanupAfterAbort()
                emitIfCurrent(
                    token,
                    ExportState.Failed(projectId, failure ?: ExportFailure(ExportErrorCode.ENCODE_FAILED, "unknown")),
                )
            }
        } catch (ce: CancellationException) {
            withContext(NonCancellable) { cleanupAfterAbort() }
            // User cancellations already publish Cancelled in cancelExport() and bump runToken,
            // so reaching here means an internal cancellation (superseded / publish gate).
            // Reporting it as "已取消导出" hides real failures from the user.
            emitIfCurrent(
                token,
                ExportState.Failed(projectId, ExportFailure(ExportErrorCode.ENCODE_FAILED, "export_aborted")),
            )
        } catch (oom: OutOfMemoryError) {
            withContext(NonCancellable) { cleanupAfterAbort() }
            emitFailure(ExportErrorCode.OUT_OF_MEMORY, "out_of_memory")
        } catch (t: Throwable) {
            cleanupAfterAbort()
            emitFailure(ExportErrorCode.ENCODE_FAILED, "unexpected")
        }
    }
}

private const val PHASE_RENDER = "RENDER"
private const val PHASE_SAVING = "SAVING"

/** `PhotoMosaic_<yyyyMMdd_HHmmss_SSS>.jpg` (the extension is appended by the caller). */
internal fun formatExportTimestamp(millis: Long): String =
    SimpleDateFormat("yyyyMMdd_HHmmss_SSS", Locale.US).format(Date(millis))
