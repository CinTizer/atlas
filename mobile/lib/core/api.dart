import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'models.dart';

class ApiException implements Exception {
  ApiException(this.message, {this.status, this.network = false});

  final String message;
  final int? status;

  /// true вЂ” РЅРµ СѓРґР°Р»РѕСЃСЊ СЃРІСЏР·Р°С‚СЊСЃСЏ СЃ СЃРµСЂРІРµСЂРѕРј (СЃРµС‚СЊ/С‚Р°Р№РјР°СѓС‚/TLS),
  /// false вЂ” СЃРµСЂРІРµСЂ РѕС‚РІРµС‚РёР» РѕС€РёР±РєРѕР№ (РјРѕРґРµР»СЊ, С‚РѕРєРµРЅ, 4xx/5xx).
  final bool network;

  @override
  String toString() => message;
}

class CancelledException implements Exception {
  const CancelledException();
}

class CancelToken {
  bool isCancelled = false;
  HttpClient? _client;

  void cancel() {
    isCancelled = true;
    _client?.close(force: true);
    _client = null;
  }
}

String normalizeServer(String value) {
  var server = value.trim();
  if (server.isEmpty) server = 'https://ctos-1.tail0b8358.ts.net';
  if (!server.startsWith('http://') && !server.startsWith('https://')) {
    server = 'https://$server';
  }
  while (server.endsWith('/')) {
    server = server.substring(0, server.length - 1);
  }
  return server;
}

String _detail(String body, int status) {
  var message = '';
  try {
    final decoded = jsonDecode(body);
    if (decoded is Map && decoded['detail'] is String) {
      message = decoded['detail'] as String;
    }
  } catch (_) {
    // С‚РµР»Рѕ РЅРµ JSON вЂ” РЅРµ СЃС‚СЂР°С€РЅРѕ
  }
  if (message.isEmpty) message = body.trim();
  if (message.length > 240) message = '${message.substring(0, 240)}вЂ¦';

  switch (status) {
    case 401:
      return message.isEmpty ? 'РќРµРІРµСЂРЅС‹Р№ API-С‚РѕРєРµРЅ' : 'РќРµРІРµСЂРЅС‹Р№ API-С‚РѕРєРµРЅ: $message';
    case 403:
      return 'Р”РѕСЃС‚СѓРї Р·Р°РїСЂРµС‰С‘РЅ. РџСЂРѕРІРµСЂСЊ С‚РѕРєРµРЅ.';
    case 404:
      return 'РќРµ РЅР°Р№РґРµРЅРѕ. РџСЂРѕРІРµСЂСЊ Р°РґСЂРµСЃ СЃРµСЂРІРµСЂР°.';
    case 422:
      return 'РЎРµСЂРІРµСЂ РѕС‚РєР»РѕРЅРёР» Р·Р°РїСЂРѕСЃ.';
  }
  if (status >= 500) {
    return message.isEmpty ? 'РћС€РёР±РєР° СЃРµСЂРІРµСЂР° ($status)' : 'РћС€РёР±РєР° СЃРµСЂРІРµСЂР°: $message';
  }
  return message.isEmpty ? 'РЎРµСЂРІРµСЂ РѕС‚РІРµС‚РёР» $status' : message;
}

/// РљР»РёРµРЅС‚ Atlas API. РСЃРїРѕР»СЊР·СѓРµС‚ dart:io, Р±РµР· СЃС‚РѕСЂРѕРЅРЅРёС… РїР°РєРµС‚РѕРІ.
class AtlasApi {
  AtlasApi({required String baseUrl, required this.token})
      : baseUrl = normalizeServer(baseUrl);

  final String baseUrl;
  final String token;

  HttpClient _client() => HttpClient()
    ..connectionTimeout = const Duration(seconds: 12)
    ..idleTimeout = const Duration(seconds: 60)
    ..userAgent = 'AtlasAndroid/1.1';

  Future<String> _requestText(
    String method,
    String path, {
    Map<String, dynamic>? body,
    Duration timeout = const Duration(seconds: 35),
  }) async {
    final client = _client();
    try {
      final request =
          await client.openUrl(method, Uri.parse('$baseUrl$path')).timeout(timeout);
      request.headers.set(HttpHeaders.acceptHeader, 'application/json');
      if (token.isNotEmpty) {
        request.headers.set(HttpHeaders.authorizationHeader, 'Bearer $token');
      }
      if (body != null) {
        request.headers.contentType = ContentType.json;
        request.add(utf8.encode(jsonEncode(body)));
      }
      final response = await request.close().timeout(timeout);
      final payload = await response.transform(utf8.decoder).join().timeout(timeout);
      if (response.statusCode < 200 || response.statusCode >= 300) {
        throw ApiException(_detail(payload, response.statusCode),
            status: response.statusCode);
      }
      return payload;
    } on SocketException {
      throw ApiException('РќРµС‚ СЃРІСЏР·Рё СЃ СЃРµСЂРІРµСЂРѕРј. РџСЂРѕРІРµСЂСЊ Р°РґСЂРµСЃ Рё РёРЅС‚РµСЂРЅРµС‚.',
          network: true);
    } on HandshakeException {
      throw ApiException('РќРµ СѓРґР°Р»РѕСЃСЊ СѓСЃС‚Р°РЅРѕРІРёС‚СЊ Р·Р°С‰РёС‰С‘РЅРЅРѕРµ СЃРѕРµРґРёРЅРµРЅРёРµ (TLS).',
          network: true);
    } on TimeoutException {
      throw ApiException('РЎРµСЂРІРµСЂ РЅРµ РѕС‚РІРµС‚РёР» РІРѕРІСЂРµРјСЏ.', network: true);
    } on HttpException catch (error) {
      throw ApiException('РЎРµС‚РµРІР°СЏ РѕС€РёР±РєР°: ${error.message}', network: true);
    } finally {
      client.close(force: true);
    }
  }

  Future<Map<String, dynamic>> _requestJson(
    String method,
    String path, {
    Map<String, dynamic>? body,
    Duration timeout = const Duration(seconds: 35),
  }) async {
    final text = await _requestText(method, path, body: body, timeout: timeout);
    if (text.trim().isEmpty) return const {};
    try {
      return jsonDecode(text) as Map<String, dynamic>;
    } on FormatException {
      throw ApiException('РЎРµСЂРІРµСЂ РІРµСЂРЅСѓР» РЅРµРѕР¶РёРґР°РЅРЅС‹Р№ РѕС‚РІРµС‚.');
    }
  }

  Future<HealthInfo> health({String? server}) async {
    final client = _client();
    final base = normalizeServer(server ?? baseUrl);
    try {
      final request = await client
          .getUrl(Uri.parse('$base/health'))
          .timeout(const Duration(seconds: 12));
      final response = await request.close().timeout(const Duration(seconds: 12));
      final payload = await response.transform(utf8.decoder).join();
      if (response.statusCode < 200 || response.statusCode >= 300) {
        throw ApiException(_detail(payload, response.statusCode),
            status: response.statusCode);
      }
      final data = jsonDecode(payload) as Map<String, dynamic>;
      final database = data['database'] as Map<String, dynamic>? ?? const {};
      final ollama = data['ollama'] as Map<String, dynamic>? ?? const {};
      return HealthInfo(
        databaseOk: database['ok'] == true,
        modelReady: ollama['model_ready'] == true,
        model: (ollama['model'] as String?) ?? '',
        error: (ollama['error'] as String?) ?? (database['error'] as String?),
      );
    } on SocketException {
      throw ApiException('РЎРµСЂРІРµСЂ РЅРµРґРѕСЃС‚СѓРїРµРЅ. РџСЂРѕРІРµСЂСЊ Р°РґСЂРµСЃ.', network: true);
    } on TimeoutException {
      throw ApiException('РЎРµСЂРІРµСЂ РЅРµ РѕС‚РІРµС‚РёР» РІРѕРІСЂРµРјСЏ.', network: true);
    } on HttpException catch (error) {
      throw ApiException('РЎРµС‚РµРІР°СЏ РѕС€РёР±РєР°: ${error.message}', network: true);
    } on FormatException {
      throw ApiException('Р­С‚Рѕ РЅРµ Atlas: СЃРµСЂРІРµСЂ РІРµСЂРЅСѓР» РЅРµ JSON.');
    } finally {
      client.close(force: true);
    }
  }

  /// РџСѓР±Р»РёС‡РЅР°СЏ РјРµС‚Р°РґР°РЅРЅС‹Рµ РѕР±РЅРѕРІР»РµРЅРёСЏ: РІРµСЂСЃРёСЏ, СЃСЃС‹Р»РєР° РЅР° APK, sha256, СЂР°Р·РјРµСЂ.
  Future<UpdateInfo?> version() async {
    try {
      final data = await _requestJson('GET', '/api/version');
      return UpdateInfo.fromJson(data);
    } on ApiException {
      return null;
    }
  }

  Future<List<ConversationSummary>> conversations() async {
    final text = await _requestText('GET', '/conversations');
    if (text.trim().isEmpty) return const [];
    try {
      final list = jsonDecode(text) as List<dynamic>;
      return list
          .whereType<Map<String, dynamic>>()
          .map((item) => ConversationSummary(
                id: item['id'] as String,
                title: (item['title'] as String?) ?? 'Р‘РµР· РЅР°Р·РІР°РЅРёСЏ',
                updatedAt: DateTime.tryParse((item['updated_at'] as String?) ?? '')
                        ?.toLocal() ??
                    DateTime.now(),
                messageCount: (item['message_count'] as num?)?.toInt() ?? 0,
              ))
          .toList();
    } on FormatException {
      throw ApiException('РЎРµСЂРІРµСЂ РІРµСЂРЅСѓР» РЅРµРѕР¶РёРґР°РЅРЅС‹Р№ СЃРїРёСЃРѕРє С‡Р°С‚РѕРІ.');
    }
  }

  Future<ConversationDetail> conversation(String id) async {
    final data = await _requestJson('GET', '/conversations/$id');
    final raw = (data['messages'] as List<dynamic>? ?? const []);
    return ConversationDetail(
      id: data['id'] as String,
      title: (data['title'] as String?) ?? '',
      updatedAt:
          DateTime.tryParse((data['updated_at'] as String?) ?? '')?.toLocal() ??
              DateTime.now(),
      messages: raw.whereType<Map<String, dynamic>>().map((item) {
        final role = item['role'] as String? ?? 'assistant';
        return ChatMessage(
          sender: role == 'user' ? Sender.user : Sender.assistant,
          text: (item['content'] as String?) ?? '',
          createdAt:
              DateTime.tryParse((item['created_at'] as String?) ?? '')?.toLocal(),
        );
      }).toList(),
    );
  }

  Future<void> deleteConversation(String id) async {
    await _requestText('DELETE', '/conversations/$id');
  }

  /// РџРѕС‚РѕРєРѕРІС‹Р№ С‡Р°С‚ С‡РµСЂРµР· SSE. Р’РѕР·РІСЂР°С‰Р°РµС‚ СѓРїСЂР°РІР»РµРЅРёРµ РїРѕСЃР»Рµ `done`.
  Future<void> chatStream({
    required String message,
    String? conversationId,
    String? model,
    String? system,
    List<String>? images,
    required void Function(String conversationId) onMeta,
    required void Function(String token) onToken,
    required void Function(int elapsedMs) onDone,
    CancelToken? cancel,
  }) async {
    final client = _client();
    cancel?._client = client;
    try {
      if (cancel?.isCancelled ?? false) throw const CancelledException();

      final request =
          await client.postUrl(Uri.parse('$baseUrl/chat/stream')).timeout(
                const Duration(seconds: 20),
              );
      request.headers.set(HttpHeaders.authorizationHeader, 'Bearer $token');
      request.headers.set(HttpHeaders.acceptHeader, 'text/event-stream');
      request.headers.contentType = ContentType.json;
      request.add(utf8.encode(jsonEncode({
        'message': message,
        if (conversationId != null && conversationId.isNotEmpty)
          'conversation_id': conversationId,
        if (model != null && model.trim().isNotEmpty) 'model': model.trim(),
        if (system != null && system.trim().isNotEmpty) 'system': system,
        if (images != null && images.isNotEmpty) 'images': images,
      })));

      final response = await request.close();
      if (cancel?.isCancelled ?? false) throw const CancelledException();
      if (response.statusCode < 200 || response.statusCode >= 300) {
        final body = await response.transform(utf8.decoder).join();
        throw ApiException(_detail(body, response.statusCode),
            status: response.statusCode);
      }

      var event = '';
      var data = '';

      void flush() {
        if (data.isEmpty) {
          event = '';
          return;
        }
        Map<String, dynamic>? payload;
        try {
          final decoded = jsonDecode(data);
          if (decoded is Map<String, dynamic>) payload = decoded;
        } on FormatException {
          payload = null;
        }
        final name = event;
        event = '';
        data = '';
        if (payload == null) return;

        switch (name) {
          case 'meta':
            final id = payload['conversation_id'] as String?;
            if (id != null && id.isNotEmpty) onMeta(id);
          case 'token':
            final piece = payload['token'] as String?;
            if (piece != null && piece.isNotEmpty) onToken(piece);
          case 'done':
            onDone((payload['elapsed_ms'] as num?)?.toInt() ?? 0);
          case 'error':
            throw ApiException(
                (payload['detail'] as String?) ?? 'РњРѕРґРµР»СЊ РІРµСЂРЅСѓР»Р° РѕС€РёР±РєСѓ.');
        }
      }

      await for (final line
          in response.transform(utf8.decoder).transform(const LineSplitter())) {
        if (cancel?.isCancelled ?? false) throw const CancelledException();
        if (line.startsWith(':')) continue;
        if (line.isEmpty) {
          flush();
          continue;
        }
        if (line.startsWith('event:')) {
          event = line.substring(6).trim();
        } else if (line.startsWith('data:')) {
          data += line.substring(5).trim();
        }
      }
      if (data.isNotEmpty) flush();
    } on SocketException {
      if (cancel?.isCancelled ?? false) throw const CancelledException();
      throw ApiException('РЎРѕРµРґРёРЅРµРЅРёРµ СЃ СЃРµСЂРІРµСЂРѕРј РїСЂРµСЂРІР°Р»РѕСЃСЊ.', network: true);
    } on TimeoutException {
      throw ApiException('РЎРµСЂРІРµСЂ РЅРµ РѕС‚РІРµС‚РёР» РІРѕРІСЂРµРјСЏ.', network: true);
    } on HttpException catch (error) {
      if (cancel?.isCancelled ?? false) throw const CancelledException();
      throw ApiException('РЎРµС‚РµРІР°СЏ РѕС€РёР±РєР°: ${error.message}', network: true);
    } finally {
      client.close(force: true);
      cancel?._client = null;
    }
  }

  Future<Map<String, dynamic>> pairingStart(String nickname) async {
    return _requestJson('POST', '/pairing/start', body: {'nickname': nickname});
  }

  Future<Map<String, dynamic>> pairingComplete(String code, {String? nickname}) async {
    return _requestJson('POST', '/pairing/complete', body: {
      'code': code,
      if (nickname != null && nickname.trim().isNotEmpty) 'nickname': nickname,
    });
  }

  Future<List<Map<String, dynamic>>> pairings() async {
    final text = await _requestText('GET', '/pairings');
    if (text.trim().isEmpty) return const [];
    final list = jsonDecode(text) as List<dynamic>;
    return list.whereType<Map<String, dynamic>>().toList();
  }

  Future<void> pairingDelete(String id) async {
    await _requestText('DELETE', '/pairing/' + id);
  }

  Future<String> getClipboard() async {
    final data = await _requestJson('GET', '/clipboard');
    return (data['text'] as String?) ?? '';
  }

  Future<void> setClipboard(String text) async {
    await _requestJson('PUT', '/clipboard', body: {'text': text});
  }

  Future<Map<String, dynamic>> remoteExec(String pairingId, String tool, [Map<String, dynamic> args = const {}]) async {
    return _requestJson('POST', '/remote/exec', body: {'pairing_id': pairingId, 'tool': tool, 'args': args});
  }

  Future<Map<String, dynamic>> remoteResult(String commandId) async {
    return _requestJson('GET', '/remote/result/' + commandId);
  }

  Future<List<Map<String, dynamic>>> remotePending() async {
    final text = await _requestText('GET', '/remote/pending');
    if (text.trim().isEmpty) return const [];
    final list = jsonDecode(text) as List<dynamic>;
    return list.whereType<Map<String, dynamic>>().toList();
  }

  Future<void> remotePostResult(String commandId, {String status='ok', String result=''}) async {
    await _requestJson('POST', '/remote/result', body: {'command_id': commandId, 'status': status, 'result': result});
  }
}