@file:OptIn(ExperimentalCoroutinesApi::class)

package com.faketoys.photomosaic.data

import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.ext.SdkExtensions
import android.provider.MediaStore
import androidx.annotation.RequiresExtension
import com.faketoys.photomosaic.contract.ImportBatchResult
import com.faketoys.photomosaic.contract.ImportCoordinator
import com.faketoys.photomosaic.contract.ImportFailure
import com.faketoys.photomosaic.contract.ImportState
import com.faketoys.photomosaic.contract.FALLBACK_PICKER_BATCH_LIMIT
import com.faketoys.photomosaic.contract.MAX_PHOTOS
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectRepository
import com.faketoys.photomosaic.contract.WorkingCopyStore
import java.io.File
import java.util.ArrayDeque
import java.util.UUID
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Application-scoped import coordinator implementing contract section 7 with the frozen public
 * constructor. The internal constructor allows pure JVM specs to inject a fake store, processor,
 * inspector, clock and temporary working root.
 *
 * Cancellation is cooperative: each run has a cancelled flag. Workers claim a task and mark it
 * in-flight under the run lock, process it to a committed/failed terminal outcome in
 * NonCancellable, then stop claiming new tasks. The final pass deletes all still-IMPORTING rows of
 * this batch (and their files) and reports them as cancelledCount.
 */
class DefaultImportCoordinator internal constructor(
    private val store: ImportStore,
    private val workingCopies: WorkingCopyStore,
    private val appScope: CoroutineScope,
    private val workingRoot: File,
    private val processor: PhotoWorkCopyWriter,
    private val mimeResolver: SourceMimeResolver,
    private val inspector: WorkingCopyInspector,
    private val batchLimitProvider: () -> Int,
    private val uriHasher: (String) -> String = ::sha256Hex,
    private val idGenerator: () -> String = { UUID.randomUUID().toString() },
    private val clock: () -> Long = { System.currentTimeMillis() },
    private val registrationDispatcher: CoroutineDispatcher = Dispatchers.IO,
    private val processingDispatcher: CoroutineDispatcher = Dispatchers.IO.limitedParallelism(2),
) : ImportCoordinator {

    constructor(
        context: Context,
        projects: ProjectRepository,
        workingCopies: WorkingCopyStore,
        appScope: CoroutineScope,
    ) : this(
        store = projects as? ImportStore
            ?: throw IllegalArgumentException("projects must be the Room-backed ImportStore"),
        workingCopies = workingCopies,
        appScope = appScope,
        workingRoot = WorkingCopyPaths.workingRoot(context.applicationContext.noBackupFilesDir),
        processor = AndroidPhotoWorkCopyWriter(context.applicationContext),
        mimeResolver = SourceMimeResolver { uri ->
            try {
                context.applicationContext.contentResolver.getType(Uri.parse(uri))
            } catch (_: Exception) {
                null
            }
        },
        inspector = AndroidWorkingCopyInspector(),
        batchLimitProvider = { queryPlatformMaxBatch() },
    )

    private val stateLock = Any()
    private val mutableState = MutableStateFlow<ImportState>(ImportState.Idle)
    override val state: StateFlow<ImportState> = mutableState.asStateFlow()
    private var activeRun: ImportRun? = null

    override fun nextBatchLimit(remaining: Int): Int =
        ImportPlanner.nextBatchLimit(remaining, batchLimitProvider())

    override fun startImport(projectId: String, sourceUris: List<String>): Boolean {
        if (sourceUris.isEmpty()) return false
        val uris = sourceUris.toList()
        synchronized(stateLock) {
            if (mutableState.value is ImportState.Running) return false
            val run = ImportRun(projectId, uris)
            activeRun = run
            mutableState.value = ImportState.Running(
                projectId = projectId,
                total = uris.size,
                processed = 0,
                currentPhotoId = null,
            )
            return try {
                appScope.launch(registrationDispatcher) { execute(run) }
                true
            } catch (_: Exception) {
                activeRun = null
                mutableState.value = ImportState.Idle
                false
            }
        }
    }

    override fun cancelImport() {
        val run = synchronized(stateLock) { activeRun } ?: return
        run.markCancelled()
    }

    override fun clearTerminalState() {
        synchronized(stateLock) {
            if (mutableState.value is ImportState.Finished) mutableState.value = ImportState.Idle
        }
    }

    override suspend fun retryUnavailable(projectId: String, photoId: String): Boolean {
        return try {
            val photo = store.getPhotos(projectId).firstOrNull { it.id == photoId } ?: return false
            if (photo.state != PhotoState.UNAVAILABLE) return false
            val file = try {
                workingCopies.fileFor(projectId, photoId)
            } catch (_: Exception) {
                return false
            }
            val size = try {
                inspector.inspect(file)
            } catch (_: Exception) {
                null
            } ?: return false
            if (size.width <= 0 || size.height <= 0) return false
            store.retryMarkPhotoReady(projectId, photoId, size.width, size.height, clock())
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            false
        }
    }

    override suspend fun removePhotos(projectId: String, photoIds: List<String>) {
        if (photoIds.isEmpty()) return
        val removed = store.removePhotos(projectId, photoIds.distinct())
        deleteFilesFor(removed)
    }

    override suspend fun removeUnavailable(projectId: String) {
        val unavailable = store.getPhotos(projectId)
            .filter { it.state == PhotoState.UNAVAILABLE }
            .map { it.id }
        if (unavailable.isEmpty()) return
        val removed = store.removePhotos(projectId, unavailable)
        deleteFilesFor(removed)
    }

    override suspend fun clearPhotos(projectId: String) {
        val removed = store.clearPhotos(projectId)
        deleteFilesFor(removed)
    }

    override suspend fun recoverOnStartup() {
        val projects = try {
            store.getAllProjects()
        } catch (_: Exception) {
            return
        }
        var rowReadFailed = false
        for (project in projects) {
            val photos = try {
                store.getPhotos(project.id)
            } catch (_: Exception) {
                rowReadFailed = true
                continue
            }
            val importingIds = photos.filter { it.state == PhotoState.IMPORTING }.map { it.id }.toSet()
            if (importingIds.isEmpty()) continue
            val deleted = try {
                store.deleteImportingPhotos(project.id, importingIds)
            } catch (_: Exception) {
                emptyList()
            }
            for (photoId in deleted) {
                try {
                    workingCopies.deletePhoto(project.id, photoId)
                } catch (_: Exception) {
                    // The reconciliation scan below removes the file if it is still an orphan.
                }
            }
        }
        val survivors = HashMap<String, Set<String>>()
        for (project in projects) {
            val remaining = try {
                store.getPhotos(project.id)
            } catch (_: Exception) {
                rowReadFailed = true
                continue
            }
            survivors[project.id] = remaining
                .filter { it.state != PhotoState.IMPORTING }
                .map { it.id }
                .toSet()
        }
        // Never treat a transient DB read failure as "zero valid photos" and delete user data.
        if (rowReadFailed) return
        WorkingCopyReconciler.reconcile(workingRoot, survivors)
    }

    private suspend fun deleteFilesFor(removed: List<PhotoRecord>) {
        if (removed.isEmpty()) return
        withContext(NonCancellable) {
            for (photo in removed) {
                try {
                    workingCopies.deletePhoto(photo.projectId, photo.id)
                } catch (_: Exception) {
                    // Row is already gone; startup reconciliation treats a leftover file as an orphan.
                }
            }
        }
    }

    private suspend fun execute(run: ImportRun) {
        var accepted = 0
        var duplicate = 0
        var overQuota = 0
        var registrationFinished = false
        val failures = ConcurrentLinkedQueue<ImportFailure>()
        val batchPhotoIds = LinkedHashSet<String>()
        try {
            withContext(NonCancellable + registrationDispatcher) {
                val existing = store.getPhotos(run.projectId)
                val plan = ImportPlanner.planRegistration(
                    projectId = run.projectId,
                    existingPhotos = existing,
                    sourceUris = run.sourceUris,
                    maxPhotos = MAX_PHOTOS,
                    resolveMime = { uri -> mimeResolver.getType(uri) },
                    hash = uriHasher,
                    newId = idGenerator,
                    now = clock,
                )
                duplicate = plan.duplicateCount
                overQuota = plan.overQuotaCount
                for (planned in plan.accepted) {
                    try {
                        store.insertImportingPhoto(planned.record)
                        accepted++
                        batchPhotoIds += planned.record.id
                        run.enqueue(
                            ImportTask(
                                photoId = planned.record.id,
                                sourceUri = planned.sourceUri,
                                sourceMime = planned.record.sourceMime,
                            ),
                        )
                    } catch (_: Exception) {
                        accepted++
                        failures += ImportFailure(planned.sourceUri, PhotoFailureReason.WRITE_FAILED)
                        run.failed.incrementAndGet()
                        run.processed.incrementAndGet()
                    }
                }
                registrationFinished = true
            }
            if (!run.isCancelled()) {
                coroutineScope {
                    val workerCount = minOf(2, run.pendingCount())
                    repeat(workerCount) {
                        launch(processingDispatcher) { workerLoop(run, failures) }
                    }
                }
            }
        } catch (_: CancellationException) {
            // Parent scope teardown: finalization below still runs in NonCancellable.
        } catch (_: Throwable) {
            // Infrastructure failure: finalize honestly with the counters already accounted.
        } finally {
            if (!registrationFinished) {
                // The batch was received even if planning or the persistence read failed before
                // every URI was classified. Account for the remainder as item-level write
                // failures so received = accepted + duplicate + overQuota still holds.
                for (uri in run.sourceUris.drop(accepted + duplicate + overQuota)) {
                    accepted++
                    failures += ImportFailure(uri, PhotoFailureReason.WRITE_FAILED)
                    run.failed.incrementAndGet()
                    run.processed.incrementAndGet()
                }
            }
            finalizeRun(run, accepted, duplicate, overQuota, failures, batchPhotoIds)
        }
    }

    private suspend fun workerLoop(run: ImportRun, failures: ConcurrentLinkedQueue<ImportFailure>) {
        while (true) {
            val task = run.pollTask() ?: break
            publishRunning(run)
            val success = withContext(NonCancellable) {
                processTask(run, task, failures)
            }
            if (success) run.ready.incrementAndGet() else run.failed.incrementAndGet()
            run.processed.incrementAndGet()
            run.finishTask(task.photoId)
            publishRunning(run)
        }
    }

    private suspend fun processTask(
        run: ImportRun,
        task: ImportTask,
        failures: ConcurrentLinkedQueue<ImportFailure>,
    ): Boolean {
        val projectId = run.projectId
        val size = try {
            val target = workingCopies.fileFor(projectId, task.photoId)
            processor.write(target, task.sourceUri, task.sourceMime)
        } catch (failure: ImportItemFailure) {
            return failItem(projectId, task, failure.reason, failures)
        } catch (_: OutOfMemoryError) {
            return failItem(projectId, task, PhotoFailureReason.DECODE_FAILED, failures)
        } catch (_: Throwable) {
            return failItem(projectId, task, PhotoFailureReason.DECODE_FAILED, failures)
        }
        return try {
            val committed = store.markPhotoReady(
                projectId = projectId,
                photoId = task.photoId,
                width = size.width,
                height = size.height,
                updatedAtMillis = clock(),
            )
            if (committed) {
                true
            } else {
                failItem(projectId, task, PhotoFailureReason.WRITE_FAILED, failures)
            }
        } catch (_: Exception) {
            failItem(projectId, task, PhotoFailureReason.WRITE_FAILED, failures)
        } catch (_: OutOfMemoryError) {
            failItem(projectId, task, PhotoFailureReason.WRITE_FAILED, failures)
        }
    }

    private suspend fun failItem(
        projectId: String,
        task: ImportTask,
        reason: PhotoFailureReason,
        failures: ConcurrentLinkedQueue<ImportFailure>,
    ): Boolean {
        try {
            workingCopies.deletePhoto(projectId, task.photoId)
        } catch (_: Exception) {
            // Best effort; startup reconciliation removes leftovers without a row.
        }
        try {
            store.deletePhotoRow(projectId, task.photoId)
        } catch (_: Exception) {
            // The final pass deletes any still-IMPORTING placeholder and reports it as cancelled.
        }
        failures += ImportFailure(task.sourceUri, reason)
        return false
    }

    private suspend fun finalizeRun(
        run: ImportRun,
        accepted: Int,
        duplicate: Int,
        overQuota: Int,
        failures: ConcurrentLinkedQueue<ImportFailure>,
        batchPhotoIds: Set<String>,
    ) {
        withContext(NonCancellable) {
            val deletedIds = try {
                store.deleteImportingPhotos(run.projectId, batchPhotoIds)
            } catch (_: Exception) {
                emptyList()
            }
            for (photoId in deletedIds) {
                try {
                    workingCopies.deletePhoto(run.projectId, photoId)
                } catch (_: Exception) {
                    // Orphan files are removed by recoverOnStartup().
                }
            }
            val ready = run.ready.get()
            val failed = run.failed.get()
            val result = ImportBatchResult(
                projectId = run.projectId,
                receivedCount = run.total,
                acceptedCount = accepted,
                readyCount = ready,
                failedCount = failed,
                duplicateCount = duplicate,
                overQuotaCount = overQuota,
                // Cancelled = accepted items that neither became READY nor failed. Deriving it
                // from task outcomes keeps the result invariant even when a row cleanup fails.
                cancelledCount = (accepted - ready - failed).coerceAtLeast(0),
                failures = failures.toList(),
                busyRejected = false,
            )
            synchronized(stateLock) {
                if (activeRun === run) {
                    activeRun = null
                    mutableState.value = ImportState.Finished(result)
                }
            }
        }
    }

    private fun publishRunning(run: ImportRun) {
        val processed = run.processed.get()
        val current = run.currentPhotoId()
        synchronized(stateLock) {
            if (activeRun === run) {
                mutableState.value = ImportState.Running(
                    projectId = run.projectId,
                    total = run.total,
                    processed = processed,
                    currentPhotoId = current,
                )
            }
        }
    }

    private class ImportRun(val projectId: String, val sourceUris: List<String>) {
        val total: Int = sourceUris.size
        val processed = AtomicInteger(0)
        val ready = AtomicInteger(0)
        val failed = AtomicInteger(0)
        private val lock = Any()
        private val queue = ArrayDeque<ImportTask>()
        private val activePhotoIds = LinkedHashSet<String>()
        private var cancelled = false

        fun enqueue(task: ImportTask) {
            synchronized(lock) { queue.addLast(task) }
        }

        fun pendingCount(): Int = synchronized(lock) { queue.size }

        fun isCancelled(): Boolean = synchronized(lock) { cancelled }

        fun markCancelled() {
            synchronized(lock) { cancelled = true }
        }

        fun pollTask(): ImportTask? = synchronized(lock) {
            if (cancelled) return@synchronized null
            val task = queue.pollFirst() ?: return@synchronized null
            activePhotoIds.add(task.photoId)
            task
        }

        fun finishTask(photoId: String) {
            synchronized(lock) { activePhotoIds.remove(photoId) }
        }

        fun currentPhotoId(): String? = synchronized(lock) { activePhotoIds.firstOrNull() }
    }

    private data class ImportTask(
        val photoId: String,
        val sourceUri: String,
        val sourceMime: String?,
    )
}

private fun queryPlatformMaxBatch(): Int {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        return FALLBACK_PICKER_BATCH_LIMIT
    }
    if (SdkExtensions.getExtensionVersion(Build.VERSION_CODES.R) < PLATFORM_PICKER_EXTENSION_VERSION) {
        return FALLBACK_PICKER_BATCH_LIMIT
    }
    return queryPlatformMaxBatchFromMediaStore()
}

/**
 * MediaStore exposes the picker batch limit through R Extensions v2. Callers must be on API 33+
 * (the picker contract) with that extension present; otherwise [queryPlatformMaxBatch] falls back
 * to [FALLBACK_PICKER_BATCH_LIMIT] without querying the newer API.
 */
@RequiresExtension(extension = Build.VERSION_CODES.R, version = PLATFORM_PICKER_EXTENSION_VERSION)
private fun queryPlatformMaxBatchFromMediaStore(): Int =
    ImportPlanner.platformMaxBatch(Build.VERSION.SDK_INT) {
        MediaStore.getPickImagesMaxLimit()
    }

private const val PLATFORM_PICKER_EXTENSION_VERSION = 2
