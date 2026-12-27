package dev.atlas.assistant

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.speech.RecognizerIntent
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.util.Locale

/**
 * Нативная оболочка Atlas. Плагинов нет: настройки хранятся в filesDir,
 * распознавание речи запускается системным диалогом.
 */
class MainActivity : FlutterActivity() {

    private val channelName = "dev.atlas/bridge"
    private val speechRequestCode = 4107
    private var pendingSpeech: MethodChannel.Result? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, channelName)
            .setMethodCallHandler { call, result -> handle(call, result) }
    }

    private fun handle(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "loadSettings" -> {
                try {
                    val file = settingsFile()
                    result.success(if (file.exists()) file.readText() else null)
                } catch (error: Exception) {
                    result.error("storage", error.message, null)
                }
            }

            "saveSettings" -> {
                val json = call.argument<String>("json") ?: "{}"
                try {
                    settingsFile().writeText(json)
                    result.success(true)
                } catch (error: Exception) {
                    result.error("storage", error.message, null)
                }
            }

            "listen" -> startSpeech(result)

            "installApk" -> installApk(call, result)

            "filesDirPath" -> {
                result.success(filesDir.absolutePath)
            }

            else -> result.notImplemented()
        }
    }

    private fun settingsFile() = File(filesDir, "atlas_settings.json")

    private fun installApk(call: MethodCall, result: MethodChannel.Result) {
        val path = call.argument<String>("path")
        if (path == null) {
            result.error("bad", "Путь к APK не передан", null)
            return
        }
        try {
            val file = File(path)
            if (!file.exists()) {
                result.error("missing", "APK не найден: $path", null)
                return
            }
            // Открываем APK как файл — система предложит установить его.
            val intent = Intent(Intent.ACTION_VIEW).apply {
                data = Uri.parse("file://" + path)
                type = "application/vnd.android.package-archive"
            }
            startActivity(intent)
            result.success(true)
        } catch (error: Exception) {
            result.error("failed", error.message, null)
        }
    }

    private fun startSpeech(result: MethodChannel.Result) {
        if (pendingSpeech != null) {
            result.error("busy", "Распознавание уже запущено", null)
            return
        }
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(
                RecognizerIntent.EXTRA_LANGUAGE_MODEL,
                RecognizerIntent.LANGUAGE_MODEL_FREE_FORM,
            )
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, Locale.getDefault().toLanguageTag())
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_PREFERENCE, "ru-RU")
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, false)
            putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
            putExtra(RecognizerIntent.EXTRA_PROMPT, "Говори…")
        }
        if (intent.resolveActivity(packageManager) == null) {
            result.error(
                "unavailable",
                "На телефоне нет распознавания речи. Установи Google.",
                null,
            )
            return
        }
        pendingSpeech = result
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, speechRequestCode)
        } catch (error: ActivityNotFoundException) {
            pendingSpeech = null
            result.error("unavailable", "Распознавание речи недоступно", null)
        }
    }

    @Deprecated("Deprecated in Android API, but works on all versions we support")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == speechRequestCode) {
            val pending = pendingSpeech ?: return
            pendingSpeech = null
            if (resultCode == Activity.RESULT_OK && data != null) {
                val results =
                    data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)
                pending.success(results?.firstOrNull { it.isNotBlank() })
            } else {
                pending.success(null)
            }
            return
        }
        super.onActivityResult(requestCode, resultCode, data)
    }

    override fun onDestroy() {
        pendingSpeech?.success(null)
        pendingSpeech = null
        super.onDestroy()
    }
}
