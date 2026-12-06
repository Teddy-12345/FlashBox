// 只读文档提供器交由 Android 系统文件选择器浏览两个固定存储目录。
package org.flashbox.desktop

import android.app.Activity
import android.content.Intent
import android.database.Cursor
import android.database.MatrixCursor
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.provider.DocumentsContract.Root
import android.provider.DocumentsProvider
import android.webkit.MimeTypeMap
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File
import java.io.FileNotFoundException

@InvokeArg
class FlashBoxStorageArgs { var directory: String = "" }

@InvokeArg
class FlashBoxOrientationArgs { var landscape: Boolean = false }

@TauriPlugin
class FlashBoxStoragePlugin(private val activity: Activity) : Plugin(activity) {
    private var previousOrientation: Int? = null

    @Command
    fun gameOrientation(invoke: Invoke) {
        val landscape = invoke.parseArgs(FlashBoxOrientationArgs::class.java).landscape
        activity.runOnUiThread {
            if (landscape) {
                if (previousOrientation == null) previousOrientation = activity.requestedOrientation
                activity.requestedOrientation = android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            } else {
                previousOrientation?.let { activity.requestedOrientation = it }
                previousOrientation = null
            }
            invoke.resolve()
        }
    }

    @Command
    fun open(invoke: Invoke) {
        val directory = invoke.parseArgs(FlashBoxStorageArgs::class.java).directory
        if (directory != "data" && directory != "downloads") {
            invoke.reject("无效的存储目录")
            return
        }
        val initial = DocumentsContract.buildDocumentUri(
            activity.packageName + ".storage", directory)
        val picker = Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType("*/*")
            .putExtra(DocumentsContract.EXTRA_INITIAL_URI, initial)
        activity.runOnUiThread {
            try {
                activity.startActivity(Intent.createChooser(picker, "打开 FlashBox 存储"))
                invoke.resolve()
            } catch (_: android.content.ActivityNotFoundException) {
                invoke.reject("没有可用的系统文件选择器")
            }
        }
    }
}

class FlashBoxDocumentsProvider : DocumentsProvider() {
    private val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME,
        Document.COLUMN_MIME_TYPE, Document.COLUMN_FLAGS, Document.COLUMN_SIZE,
        Document.COLUMN_LAST_MODIFIED)
    private val rootColumns = arrayOf(Root.COLUMN_ROOT_ID, Root.COLUMN_DOCUMENT_ID,
        Root.COLUMN_TITLE, Root.COLUMN_FLAGS, Root.COLUMN_ICON)
    private val storage get() = context!!.dataDir.canonicalFile
    override fun onCreate() = true

    private fun file(id: String): File {
        if (id == "flashbox") return storage
        val segments = id.split('/')
        if (segments.first() !in listOf("data", "downloads") ||
            segments.any { it.isEmpty() || it == "." || it == ".." }) throw FileNotFoundException()
        val boundary = File(storage, segments.first()).absolutePath
        val candidate = File(storage, id).canonicalFile
        if (!(candidate.path == boundary || candidate.path.startsWith(boundary + File.separator))
            || !candidate.exists()) throw FileNotFoundException()
        return candidate
    }

    override fun queryRoots(projection: Array<out String>?): Cursor =
        MatrixCursor(projection ?: rootColumns).apply {
            newRow().add(Root.COLUMN_ROOT_ID, "flashbox").add(Root.COLUMN_DOCUMENT_ID, "flashbox")
                .add(Root.COLUMN_TITLE, "FlashBox").add(Root.COLUMN_FLAGS, Root.FLAG_LOCAL_ONLY)
                .add(Root.COLUMN_ICON, R.mipmap.ic_launcher)
        }

    private fun MatrixCursor.addDocument(id: String, item: File) {
        val mime = if (item.isDirectory) Document.MIME_TYPE_DIR else
            MimeTypeMap.getSingleton().getMimeTypeFromExtension(item.extension.lowercase()) ?: "application/octet-stream"
        newRow().add(Document.COLUMN_DOCUMENT_ID, id)
            .add(Document.COLUMN_DISPLAY_NAME, if (id == "flashbox") "FlashBox" else item.name)
            .add(Document.COLUMN_MIME_TYPE, mime).add(Document.COLUMN_FLAGS, 0)
            .add(Document.COLUMN_SIZE, if (item.isFile) item.length() else null)
            .add(Document.COLUMN_LAST_MODIFIED, item.lastModified())
    }

    override fun queryDocument(id: String, projection: Array<out String>?): Cursor =
        MatrixCursor(projection ?: columns).apply { addDocument(id, file(id)) }

    override fun queryChildDocuments(id: String, projection: Array<out String>?, sortOrder: String?): Cursor =
        MatrixCursor(projection ?: columns).apply {
            val entries = if (id == "flashbox") listOf("data", "downloads")
                else file(id).list()?.filterNot { it.startsWith('.') }?.map { id + "/" + it } ?: emptyList()
            for (child in entries) {
                try { addDocument(child, file(child)) } catch (_: FileNotFoundException) {}
            }
        }

    override fun isChildDocument(parent: String, child: String): Boolean =
        try {
            file(child).path.startsWith(file(parent).path + File.separator)
        } catch (_: FileNotFoundException) { false }

    override fun openDocument(id: String, mode: String, signal: CancellationSignal?): ParcelFileDescriptor {
        val item = file(id)
        if (mode != "r" || !item.isFile) throw FileNotFoundException()
        return ParcelFileDescriptor.open(item, ParcelFileDescriptor.MODE_READ_ONLY)
    }
}


