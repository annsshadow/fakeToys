package com.faketoys.photomosaic.data.local

import androidx.room.Embedded
import androidx.room.Entity
import androidx.room.ForeignKey
import androidx.room.Index
import androidx.room.PrimaryKey
import androidx.room.Relation

@Entity(tableName = "projects")
data class ProjectEntity(
    @PrimaryKey val id: String,
    val name: String,
    val mode: String,
    val frame: String,
    val density: String,
    val mosaicMainPhotoId: String?,
    val mainFocalX: Float,
    val mainFocalY: Float,
    val wallSpacing: String,
    val wallBackground: String,
    val wallShuffleSeed: Long?,
    val createdAtMillis: Long,
    val updatedAtMillis: Long,
)

@Entity(
    tableName = "photos",
    foreignKeys = [
        ForeignKey(
            entity = ProjectEntity::class,
            parentColumns = ["id"],
            childColumns = ["projectId"],
            onDelete = ForeignKey.CASCADE,
        ),
    ],
    indices = [
        Index(value = ["projectId"], name = "index_photos_projectId"),
        Index(
            value = ["projectId", "sourceUriHash"],
            name = "index_photos_projectId_sourceUriHash",
            unique = true,
        ),
    ],
)
data class PhotoEntity(
    @PrimaryKey val id: String,
    val projectId: String,
    val orderIndex: Int,
    val state: String,
    val width: Int?,
    val height: Int?,
    val sourceMime: String?,
    val sourceUriHash: String?,
    val failureReason: String?,
    val createdAtMillis: Long,
    val updatedAtMillis: Long,
)

data class ProjectWithPhotos(
    @Embedded val project: ProjectEntity,
    @Relation(parentColumn = "id", entityColumn = "projectId")
    val photos: List<PhotoEntity>,
)
