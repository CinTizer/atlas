import 'package:flutter/services.dart';

/// Мост к Android: хранение настроек и системное распознавание речи.
/// Плагинов нет — только MethodChannel, поэтому сборка остаётся лёгкой.
abstract final class Bridge {
  static const _channel = MethodChannel('dev.atlas/bridge');

  static Future<String?> loadSettings() async {
    return _channel.invokeMethod<String>('loadSettings');
  }

  static Future<void> saveSettings(String json) async {
    await _channel.invokeMethod<void>('saveSettings', {'json': json});
  }

  /// Открывает системный диалог распознавания речи.
  /// Возвращает распознанный текст или null, если пользователь отменил.
  static Future<String?> listen() async {
    return _channel.invokeMethod<String>('listen');
  }

  /// Устанавливает APK (автообновление).
  static Future<void> installApk(String path) async {
    await _channel.invokeMethod<void>('installApk', {'path': path});
  }

  /// Путь к каталогу файлов приложения (используется для APK обновления).
  static Future<String> filesDirPath() async {
    final path = await _channel.invokeMethod<String>('filesDirPath');
    return path ?? '';
  }
}
