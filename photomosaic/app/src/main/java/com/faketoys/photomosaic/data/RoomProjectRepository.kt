package com.faketoys.photomosaic.data

import android.content.Context
import androidx.room.withTransaction
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectRepository
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.ProjectSummary
import com.faketoys.photomosaic.contract.WorkingCopyStore
import com.faketoys.photomosaic.data.local.PhotoMosaicDatabase
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext

/**
 * Room-backed project repository (`photomosaic.db` v1) with the frozen public constructor.
 * Also implements the internal ImportStore used by the coordinator for transactional row updates.
 */
class RoomProjectRepository(
    context: Context,
    private val workingCopies: WorkingCopyStore,
    appScope: CoroutineScope,
) : ProjectRepository, ImportStore {
    private val appContext = context.applicationContext
    private val database = PhotoMosaicDatabase.create(appContext)
    private val dao = database.photoMosaicDao()

    override fun observeProjects(): Flow<List<ProjectSummary>> =
        dao.observeProjectsWithPhotos().map { rows ->
            rows.map { summarizeProject(it.project, it.photos) }
        }

    override fun observeProject(projectId: String): Flow<ProjectRecord?> =
        dao.observeProject(projectId).map { entity -> entity?.toRecord() }

    override fun observePhotos(projectId: String): Flow<List<PhotoRecord>> =
        dao.observePhotos(projectId).map { entities -> entities.map { it.toRecord() } }

    override suspend fun getProject(projectId: String): ProjectRecord? =
        dao.getProject(projectId)?.toRecord()

    override suspend fun getPhotos(projectId: String): List<PhotoRecord> =
        dao.getPhotos(projectId).map { it.toRecord() }

    override suspend fun getAllProjects(): List<ProjectRecord> =
        dao.getProjects().map { it.toRecord() }

    override suspend fun createProject(mode: ProjectMode): ProjectRecord {
        val record = newProjectRecord(UUID.randomUUID().toString(), mode, System.currentTimeMillis())
        dao.insertProject(record.toEntity())
        return record
    }

    override suspend fun renameProject(projectId: String, name: String) {
        dao.renameProject(projectId, name, System.currentTimeMillis())
    }

    override suspend fun updateSettings(
        projectId: String,
        transform: (ProjectSettings) -> ProjectSettings,
    ): ProjectRecord? = database.withTransaction {
        val entity = dao.getProject(projectId) ?: return@withTransaction null
        val updatedSettings = transform(entity.toRecord().settings)
        val updatedEntity = entity.withSettings(updatedSettings, System.currentTimeMillis())
        dao.updateProject(updatedEntity)
        updatedEntity.toRecord()
    }

    override suspend fun setMainPhoto(projectId: String, photoId: String?): Boolean =
        database.withTransaction {
            val project = dao.getProject(projectId) ?: return@withTransaction false
            if (photoId == null) {
                dao.updateProject(
                    project.copy(mosaicMainPhotoId = null, updatedAtMillis = System.currentTimeMillis()),
                )
                return@withTransaction true
            }
            val photo = dao.getPhotos(projectId).firstOrNull { it.id == photoId }
                ?: return@withTransaction false
            if (photo.state != "READY") return@withTransaction false
            dao.updateProject(
                project.copy(mosaicMainPhotoId = photoId, updatedAtMillis = System.currentTimeMillis()),
            ) > 0
        }

    override suspend fun markPhotoUnavailable(
        projectId: String,
        photoId: String,
        reason: PhotoFailureReason,
    ) {
        database.withTransaction {
            val photo = dao.getPhotos(projectId).firstOrNull { it.id == photoId } ?: return@withTransaction
            dao.updatePhoto(photo.markedUnavailable(reason, System.currentTimeMillis()))
        }
    }

    override suspend fun deleteProject(projectId: String) {
        database.withTransaction {
            dao.deletePhotosByProject(projectId)
            dao.deleteProject(projectId)
        }
        withContext(NonCancellable + Dispatchers.IO) {
            try {
                workingCopies.deleteProject(projectId)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                // Leftover files are removed by the next startup orphan scan.
            }
            WorkingCopyReconciler.deleteAll(File(appContext.cacheDir, "image_cache"))
        }
    }

    override suspend fun deleteAllLocalData() {
        withContext(NonCancellable + Dispatchers.IO) {
            database.clearAllTables()
            WorkingCopyReconciler.deleteAll(WorkingCopyPaths.workingRoot(appContext.noBackupFilesDir))
            WorkingCopyReconciler.deleteAll(File(appContext.cacheDir, "image_cache"))
            WorkingCopyReconciler.deleteAll(File(appContext.cacheDir, "export-tmp"))
            SettingsDataStore.clearIfInitialized(appContext)
        }
    }

    override suspend fun insertImportingPhoto(photo: PhotoRecord) {
        dao.insertPhoto(photo.toEntity())
    }

    override suspend fun markPhotoReady(
        projectId: String,
        photoId: String,
        width: Int,
        height: Int,
        updatedAtMillis: Long,
    ): Boolean = dao.markImportingPhotoReady(
        projectId = projectId,
        photoId = photoId,
        width = width,
        height = height,
        updatedAtMillis = updatedAtMillis,
    ) > 0

    override suspend fun deletePhotoRow(projectId: String, photoId: String): Boolean =
        dao.deletePhotoRow(projectId, photoId) > 0

    override suspend fun deleteImportingPhotos(projectId: String, photoIds: Set<String>): List<String> =
        database.withTransaction {
            val deleted = ArrayList<String>()
            for (photoId in photoIds) {
                if (dao.deleteImportingPhotoRow(projectId, photoId) > 0) deleted += photoId
            }
            deleted
        }

    override suspend fun removePhotos(projectId: String, photoIds: List<String>): List<PhotoRecord> {
        if (photoIds.isEmpty()) return emptyList()
        val idSet = photoIds.toSet()
        return database.withTransaction {
            val project = dao.getProject(projectId) ?: return@withTransaction emptyList()
            val targets = dao.getPhotos(projectId).filter { it.id in idSet }
            for (photo in targets) dao.deletePhotoRow(projectId, photo.id)
            if (shouldClearMainPhoto(project.mosaicMainPhotoId, idSet)) {
                dao.updateProject(
                    project.copy(mosaicMainPhotoId = null, updatedAtMillis = System.currentTimeMillis()),
                )
            }
            targets.map { it.toRecord() }
        }
    }

    override suspend fun clearPhotos(projectId: String): List<PhotoRecord> =
        database.withTransaction {
            val project = dao.getProject(projectId) ?: return@withTransaction emptyList()
            val existing = dao.getPhotos(projectId)
            for (photo in existing) dao.deletePhotoRow(projectId, photo.id)
            if (project.mosaicMainPhotoId != null) {
                dao.updateProject(
                    project.copy(mosaicMainPhotoId = null, updatedAtMillis = System.currentTimeMillis()),
                )
            }
            existing.map { it.toRecord() }
        }

    override suspend fun retryMarkPhotoReady(
        projectId: String,
        photoId: String,
        width: Int,
        height: Int,
        updatedAtMillis: Long,
    ): Boolean = dao.retryMarkPhotoReady(
        projectId = projectId,
        photoId = photoId,
        width = width,
        height = height,
        updatedAtMillis = updatedAtMillis,
    ) > 0
}
