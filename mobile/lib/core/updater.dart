import 'dart:io';

import 'package:flutter/foundation.dart';

import 'api.dart';
import 'bridge.dart';
import 'models.dart';
import 'sha256.dart';

/// Сравнение версий вида "1.2.0" (числовые части, игнорируем префикс).
bool isNewerVersion(String a, String b) {
  final pa = a.split('.').map(int.tryParse).whereType<int>().toList();
  final pb = b.split('.').map(int.tryParse).whereType<int>().toList();
  final n = pa.length > pb.length ? pa.length : pb.length;
  for (var i = 0; i < n; i++) {
    final x = i < pa.length ? pa[i] : 0;
    final y = i < pb.length ? pb[i] : 0;
    if (x != y) return x > y;
  }
  return false;
}

/// Возвращает доступную информацию об обновлении, если версия новее.
Future<UpdateInfo?> checkForUpdate(AtlasApi api, String currentVersion) async {
  try {
    final info = await api.version();
    if (info == null) return null;
    if (info.version.isEmpty) return null;
    if (!isNewerVersion(info.version, currentVersion)) return null;
    return info;
  } catch (_) {
    return null;
  }
}

/// Скачивает APK по ссылке из UpdateInfo, проверяет размер и sha256,
/// сохраняет во временный файл. Возвращает путь к APK или null.
Future<String?> downloadApk(UpdateInfo info) async {
  if (info.apkUrl.isEmpty || info.sha256.isEmpty) return null;
  debugPrint('ATLAS update: downloading ${info.apkUrl}');
  try {
    final client = HttpClient()
      ..connectionTimeout = const Duration(seconds: 30)
      ..idleTimeout = const Duration(seconds: 60)
      ..userAgent = 'AtlasAndroid/1.1';
    try {
      final uri = Uri.parse(info.apkUrl);
      final request = await client.getUrl(uri);
      final response = await request.close();
      if (response.statusCode < 200 || response.statusCode >= 300) return null;
      final body = await response.fold<List<int>>(<int>[], (prev, data) {
        prev.addAll(data);
        return prev;
      });
      debugPrint('ATLAS update: downloaded ${body.length} bytes, expected ${info.size}');
      if (body.length != info.size) return null;
      final hex = sha256Hex(body);
      debugPrint('ATLAS update: sha256=$hex expected=${info.sha256}');
      if (hex.toLowerCase() != info.sha256.toLowerCase()) return null;
      final dirPath = await Bridge.filesDirPath();
      if (dirPath.isEmpty) return null;
      final file = File('$dirPath/atlas-update.apk');
      await file.writeAsBytes(body);
      debugPrint('ATLAS update: saved to ${file.path}');
      return file.path;
    } finally {
      client.close(force: true);
    }
  } catch (error) {
    debugPrint('ATLAS update download failed: $error');
    return null;
  }
}

/// Устанавливает APK через PackageInstaller (MainActivity).
Future<void> installApk(String path) async {
  await Bridge.installApk(path);
}
