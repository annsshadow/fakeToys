package com.faketoys.photomosaic.data

import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.ProjectRecord

/**
 * Low-level persistence operations needed by the import coordinator/recovery. Implemented by the
 * Room repository; JVM tests supply an in-memory fake of this same contract.
 */
internal interface ImportStore {
    suspend fun getAllProjects(): List<ProjectRecord>
    suspend fun getProject(projectId: String): ProjectRecord?
    suspend fun getPhotos(projectId: String): List<PhotoRecord>
    suspend fun insertImportingPhoto(photo: PhotoRecord)
    suspend fun markPhotoReady(
        projectId: String,
        photoId: String,
        width: Int,
        height: Int,
        updatedAtMillis: Long,
    ): Boolean

    suspend fun deletePhotoRow(projectId: String, photoId: String): Boolean
    suspend fun deleteImportingPhotos(projectId: String, photoIds: Set<String>): List<String>
    suspend fun removePhotos(projectId: String, photoIds: List<String>): List<PhotoRecord>
    suspend fun clearPhotos(projectId: String): List<PhotoRecord>
    suspend fun retryMarkPhotoReady(
        projectId: String,
        photoId: String,
        width: Int,
        height: Int,
        updatedAtMillis: Long,
    ): Boolean
}
