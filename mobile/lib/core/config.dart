import 'dart:convert';

import 'package:flutter/foundation.dart';

import '../secrets.dart';
import 'bridge.dart';

/// Настройки приложения. Значения по умолчанию вшиты в сборку из `.env`,
/// поэтому после установки ничего вводить не нужно.
class Config extends ChangeNotifier {
  Config({
    required this.server,
    required this.token,
    required this.model,
    this.conversationId,
    this.version = kAppVersion,
  });

  static const defaultServer = kApiBase;
  static const defaultModel = kModel;

  String server;
  String token;
  String model;
  String? conversationId;
  final String version;

  bool get isEmbeddedToken => token.isNotEmpty;

  String get baseUrl {
    var value = server.trim();
    if (value.isEmpty) value = defaultServer;
    if (!value.startsWith('http://') && !value.startsWith('https://')) {
      value = 'https://$value';
    }
    while (value.endsWith('/')) {
      value = value.substring(0, value.length - 1);
    }
    return value;
  }

  String get displayModel => model.trim().isEmpty ? 'модель сервера' : model.trim();

  static Future<Config> load() async {
    Map<String, dynamic> saved = const {};
    try {
      final raw = await Bridge.loadSettings();
      if (raw != null && raw.isNotEmpty) {
        saved = jsonDecode(raw) as Map<String, dynamic>;
      }
    } catch (error) {
      debugPrint('Не удалось прочитать настройки: $error');
    }

    return Config(
      server: (saved['server'] as String?)?.trim().isNotEmpty == true
          ? saved['server'] as String
          : defaultServer,
      token: (saved['token'] as String?) ?? kApiToken,
      model: (saved['model'] as String?) ?? defaultModel,
      conversationId: saved['conversation'] as String?,
      version: kAppVersion,
    );
  }

  Future<void> save() async {
    notifyListeners();
    try {
      await Bridge.saveSettings(jsonEncode({
        'server': server,
        'token': token,
        'model': model,
        'conversation': conversationId,
      }));
    } catch (error) {
      debugPrint('Не удалось сохранить настройки: $error');
    }
  }

  Future<void> setConversation(String? id) async {
    conversationId = id;
    try {
      await Bridge.saveSettings(jsonEncode({
        'server': server,
        'token': token,
        'model': model,
        'conversation': conversationId,
      }));
    } catch (error) {
      debugPrint('Не удалось сохранить чат: $error');
    }
  }

  void resetToEmbedded() {
    server = defaultServer;
    token = kApiToken;
    model = defaultModel;
  }
}
