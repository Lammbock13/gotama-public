package app.personalgoogledashboard.desktop

import android.content.ContentValues
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.util.Base64
import androidx.activity.enableEdgeToEdge
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    handleOAuthRedirect(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    handleOAuthRedirect(intent)
  }

  private fun handleOAuthRedirect(intent: Intent?) {
    val data = intent?.data ?: return
    if (data.scheme == BuildConfig.OAUTH_REDIRECT_SCHEME && data.path == "/oauth2redirect") {
      onOAuthRedirect(data.toString())
    }
  }

  /**
   * Rendert die ersten Seiten eines PDFs als JPEG (Base64) für die Vorschau.
   * Der Aufruf kommt aus der nativen Schicht; Fehler liefern eine leere Liste,
   * damit die Oberfläche auf den Download verweisen kann.
   */
  fun renderPdfPages(data: ByteArray, maxPages: Int): Array<String> {
    val pages = ArrayList<String>()
    val file = File(cacheDir, "gotama-preview.pdf")
    var descriptor: ParcelFileDescriptor? = null
    var renderer: PdfRenderer? = null
    try {
      file.writeBytes(data)
      descriptor = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
      renderer = PdfRenderer(descriptor)
      val limit = minOf(renderer.pageCount, maxOf(1, maxPages))
      for (index in 0 until limit) {
        val page = renderer.openPage(index)
        try {
          val scale = minOf(1600f / page.width, 2200f / page.height).coerceIn(0.5f, 3f)
          val width = maxOf(1, (page.width * scale).toInt())
          val height = maxOf(1, (page.height * scale).toInt())
          val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
          bitmap.eraseColor(Color.WHITE)
          page.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
          val stream = ByteArrayOutputStream()
          bitmap.compress(Bitmap.CompressFormat.JPEG, 82, stream)
          bitmap.recycle()
          pages.add(Base64.encodeToString(stream.toByteArray(), Base64.NO_WRAP))
        } finally {
          page.close()
        }
      }
    } catch (_: Exception) {
      // Vorschau nicht möglich; die Oberfläche bietet den Download an.
    } finally {
      try {
        renderer?.close()
      } catch (_: Exception) {
      }
      try {
        descriptor?.close()
      } catch (_: Exception) {
      }
      file.delete()
    }
    return pages.toTypedArray()
  }

  /**
   * Speichert eine heruntergeladene Datei. Ab Android 10 landet sie über
   * MediaStore im öffentlichen Ordner „Downloads“; ältere Geräte nutzen den
   * app-eigenen Download-Ordner. Der Rückgabewert ist der Anzeigepfad.
   */
  fun saveDownload(filename: String, mimeType: String, data: ByteArray): String {
    val safeName = filename
      .replace('/', '_')
      .replace('\\', '_')
      .filter { !it.isISOControl() }
      .trim()
      .ifEmpty { "download" }
      .take(120)
    val type = mimeType.trim().ifEmpty { "application/octet-stream" }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      val values = ContentValues().apply {
        put(MediaStore.MediaColumns.DISPLAY_NAME, safeName)
        put(MediaStore.MediaColumns.MIME_TYPE, type)
        put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
        put(MediaStore.MediaColumns.IS_PENDING, 1)
      }
      val resolver = contentResolver
      val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
        ?: throw IOException("Download konnte nicht angelegt werden")
      try {
        resolver.openOutputStream(uri)?.use { it.write(data) }
          ?: throw IOException("Download konnte nicht geschrieben werden")
        val done = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
        resolver.update(uri, done, null, null)
      } catch (error: Exception) {
        try {
          resolver.delete(uri, null, null)
        } catch (_: Exception) {
        }
        throw error
      }
      return "Downloads/$safeName"
    }
    val dir = getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: File(filesDir, "downloads")
    if (!dir.exists()) dir.mkdirs()
    val file = File(dir, safeName)
    file.writeBytes(data)
    return file.absolutePath
  }

  companion object {
    init {
      System.loadLibrary("personal_google_dashboard_lib")
    }

    @JvmStatic external fun onOAuthRedirect(url: String)
  }
}
