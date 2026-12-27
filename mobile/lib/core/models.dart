enum Sender { user, assistant }

/// Сообщение в ленте чата. Поля изменяемые: ответ дописывается по мере
/// генерации, поэтому один и тот же объект живёт от первого токена до конца.
class ChatMessage {
  ChatMessage({
    required this.sender,
    required this.text,
    this.images = const [],
    this.streaming = false,
    this.failed = false,
    this.elapsedMs,
    this.createdAt,
  });

  factory ChatMessage.user(String text, {List<String> images = const []}) =>
      ChatMessage(sender: Sender.user, text: text, images: images);

  factory ChatMessage.assistant(String text, {bool streaming = false}) =>
      ChatMessage(sender: Sender.assistant, text: text, streaming: streaming);

  final Sender sender;
  String text;

  /// Прикреплённые фото пользователя (base64 JPEG/PNG) — для превью в пузыре.
  final List<String> images;
  bool streaming;
  bool failed;
  int? elapsedMs;
  DateTime? createdAt;
}

class ConversationSummary {
  ConversationSummary({
    required this.id,
    required this.title,
    required this.updatedAt,
    required this.messageCount,
  });

  final String id;
  final String title;
  final DateTime updatedAt;
  final int messageCount;
}

class ConversationDetail {
  ConversationDetail({
    required this.id,
    required this.title,
    required this.updatedAt,
    required this.messages,
  });

  final String id;
  final String title;
  final DateTime updatedAt;
  final List<ChatMessage> messages;
}

class HealthInfo {
  HealthInfo({
    required this.databaseOk,
    required this.modelReady,
    required this.model,
    this.error,
  });

  final bool databaseOk;
  final bool modelReady;
  final String model;
  final String? error;

  bool get healthy => databaseOk && modelReady;
}

/// Информация об обновлении APK (ответ /api/version).
class UpdateInfo {
  UpdateInfo({
    required this.version,
    required this.apkUrl,
    required this.sha256,
    required this.size,
  });

  factory UpdateInfo.fromJson(Map<String, dynamic> json) => UpdateInfo(
        version: (json['version'] as String?) ?? '',
        apkUrl: (json['apk_url'] as String?) ?? '',
        sha256: (json['sha256'] as String?) ?? '',
        size: (json['size'] as num?)?.toInt() ?? 0,
      );

  final String version;
  final String apkUrl;
  final String sha256;
  final int size;
}
