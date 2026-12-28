import 'dart:async';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:image_picker/image_picker.dart';

import '../core/api.dart';
import '../core/bridge.dart';
import '../core/config.dart';
import '../core/format.dart';
import '../core/models.dart';
import '../core/updater.dart';
import '../theme.dart';
import 'aurora.dart';
import 'composer.dart';
import 'glass.dart';
import 'history_sheet.dart';
import 'message_bubble.dart';
import 'orbit_logo.dart';
import 'settings_screen.dart';
import 'status_pill.dart';

class ChatScreen extends StatefulWidget {
  const ChatScreen({super.key, required this.config});

  final Config config;

  @override
  State<ChatScreen> createState() => _ChatScreenState();
}

class _ChatScreenState extends State<ChatScreen> with WidgetsBindingObserver {
  final _messages = <ChatMessage>[];
  final _input = TextEditingController();
  final _inputFocus = FocusNode();
  final _scroll = ScrollController();

  late AtlasApi _api;
  CancelToken? _cancel;
  String? _conversationId;
  bool _busy = false;
  bool _picking = false;
  bool _loadingHistory = false;
  bool _scrollScheduled = false;
  UpdateInfo? _pendingUpdate;
  final List<String> _pendingImages = [];

  Timer? _ticker;
  Stopwatch? _stopwatch;

  Color _statusColor = AtlasColors.muted;
  String _statusText = 'подключаюсь';
  bool _pulsing = true;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _api = AtlasApi(
      baseUrl: widget.config.baseUrl,
      token: widget.config.token,
    );
    _conversationId = widget.config.conversationId;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _ping();
      _checkForUpdate();
      final saved = _conversationId;
      if (saved != null && saved.isNotEmpty) {
        _loadConversation(saved, silent: true);
      }
    });
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _ticker?.cancel();
    _cancel?.cancel();
    _input.dispose();
    _inputFocus.dispose();
    _scroll.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed && !_busy) _ping(silent: true);
  }

  Future<void> _ping({bool silent = false}) async {
    if (!silent) {
      setState(() {
        _statusText = 'подключаюсь';
        _statusColor = AtlasColors.muted;
        _pulsing = true;
      });
    }
    try {
      final health = await _api.health();
      if (!mounted || _busy) return;
      setState(() {
        if (health.modelReady) {
          _statusText = health.model.isEmpty
              ? 'online'
              : 'online · ${health.model}';
          _statusColor = AtlasColors.mint;
        } else {
          _statusText = health.model.isEmpty
              ? 'сервер онлайн · модель не готова'
              : '${health.model} · не готова';
          _statusColor = AtlasColors.warn;
        }
        _pulsing = true;
      });
    } on ApiException {
      if (!mounted || _busy) return;
      setState(() {
        _statusText = 'offline · проверь настройки';
        _statusColor = AtlasColors.danger;
        _pulsing = false;
      });
    }
  }

  Future<void> _send([String? preset]) async {
    if (_busy) return;
    if (widget.config.token.trim().isEmpty) {
      _snack('Нужен API-токен — открой настройки');
      await _openSettings();
      return;
    }
    final text = (preset ?? _input.text).trim();
    final images = List<String>.from(_pendingImages);
    _pendingImages.clear();
    if (text.isEmpty && images.isEmpty) return;

    _input.clear();
    _inputFocus.unfocus();
    HapticFeedback.lightImpact();

    final answer = ChatMessage.assistant('', streaming: true);
    setState(() {
      _messages.add(ChatMessage.user(
        text.isEmpty ? 'Фото' : text,
        images: images,
      ));
      _messages.add(answer);
      _busy = true;
      _statusText = 'генерация';
      _statusColor = AtlasColors.cyan;
      _pulsing = true;
    });
    _jumpToLatest();

    final stopwatch = Stopwatch()..start();
    _stopwatch = stopwatch;
    final ticker = Timer.periodic(const Duration(milliseconds: 300), (_) {
      if (!mounted || !_busy || !identical(_stopwatch, stopwatch)) return;
      setState(() {
        _statusText =
            'печатает · ${(stopwatch.elapsedMilliseconds / 1000).toStringAsFixed(0)} с';
      });
    });
    _ticker = ticker;

    final cancel = _cancel = CancelToken();
    var cancelled = false;
    String? failure;
    var failedStatus = 404;
    var networkFailure = false;

    try {
      await _api.chatStream(
        message: text,
        conversationId: _conversationId,
        model: widget.config.model,
        images: images,
        cancel: cancel,
        onMeta: (id) {
          if (!mounted || !_messages.contains(answer)) return;
          if (_conversationId == id) return;
          _conversationId = id;
          widget.config.setConversation(id);
        },
        onToken: (piece) {
          if (!mounted || !_messages.contains(answer)) return;
          setState(() => answer.text += piece);
          _scheduleScroll();
        },
        onDone: (_) {},
      );
    } on CancelledException {
      cancelled = true;
    } on ApiException catch (error) {
      failure = error.message;
      failedStatus = error.status ?? 0;
      networkFailure = error.network;
    } catch (error) {
      failure = 'Не удалось получить ответ: $error';
      networkFailure = true;
    } finally {
      ticker.cancel();
      if (identical(_ticker, ticker)) _ticker = null;
      stopwatch.stop();
      if (identical(_stopwatch, stopwatch)) _stopwatch = null;
      if (identical(_cancel, cancel)) _cancel = null;
    }

    if (!mounted) return;
    final elapsed = stopwatch.elapsedMilliseconds;
    final alive = _messages.contains(answer);

    setState(() {
      _busy = false;
      _pulsing = true;
      answer.streaming = false;

      if (!alive) {
        // Пользователь начал новый чат, пока шёл ответ.
        return;
      }

      if (cancelled) {
        if (answer.text.trim().isEmpty) {
          _messages.remove(answer);
        }
        _statusText = 'остановлено';
        _statusColor = AtlasColors.warn;
        return;
      }

      if (failure != null) {
        answer.failed = true;
        answer.text = answer.text.trim().isEmpty
            ? failure
            : '${answer.text}\n\n⚠ $failure';
        _statusText =
            networkFailure ? 'нет связи с сервером' : 'ошибка модели';
        _statusColor = networkFailure ? AtlasColors.danger : AtlasColors.warn;
        if (failedStatus == 404) {
          _conversationId = null;
          widget.config.setConversation(null);
        }
        return;
      }

      answer.elapsedMs = elapsed;
      _statusText = 'готово · ${durationLabel(elapsed)}';
      _statusColor = AtlasColors.mint;
    });
  }

  Future<void> _pickImage() async {
    if (_busy || _picking) return;
    final remaining = kMaxPendingPhotos - _pendingImages.length;
    if (remaining <= 0) {
      _snack('Можно прикрепить не больше $kMaxPendingPhotos фото');
      return;
    }
    HapticFeedback.selectionClick();
    final source = await showModalBottomSheet<ImageSource>(
      context: context,
      backgroundColor: Colors.transparent,
      builder: (context) => _PhotoSourceSheet(remaining: remaining),
    );
    if (source == null || !mounted) return;
    await _pickFrom(source, remaining);
  }

  Future<void> _pickFrom(ImageSource source, int remaining) async {
    setState(() => _picking = true);
    try {
      final picker = ImagePicker();
      final List<XFile> picked;
      if (source == ImageSource.camera) {
        final shot = await picker.pickImage(
          source: ImageSource.camera,
          maxWidth: 1024,
          maxHeight: 1024,
          imageQuality: 72,
        );
        picked = shot == null ? const [] : [shot];
      } else {
        picked = await picker.pickMultiImage(
          maxWidth: 1024,
          maxHeight: 1024,
          imageQuality: 72,
        );
      }
      if (picked.isEmpty) return;
      var skippedBig = 0;
      final added = <String>[];
      for (final image in picked.take(remaining)) {
        final bytes = await image.readAsBytes();
        if (bytes.isEmpty) continue;
        final b64 = base64Encode(bytes);
        // Защита от гигантских снимков: ~2.5 МБ base64 ≈ 7.5 МБ в JSON.
        if (b64.length > 2500000) {
          skippedBig++;
          continue;
        }
        added.add(b64);
      }
      if (!mounted) return;
      if (added.isNotEmpty) {
        setState(() => _pendingImages.addAll(added));
        HapticFeedback.lightImpact();
      }
      if (picked.length > remaining) {
        _snack('Можно прикрепить не больше $kMaxPendingPhotos фото — лишние не добавлены');
      } else if (skippedBig > 0) {
        _snack('Слишком большое фото — выбери изображение поменьше');
      }
    } on PlatformException catch (error) {
      if (mounted) _snack(error.message ?? 'Не удалось открыть фото');
    } catch (_) {
      if (mounted) _snack('Не удалось добавить фото');
    } finally {
      if (mounted) setState(() => _picking = false);
    }
  }

  void _removePendingImage(int index) {
    if (index < 0 || index >= _pendingImages.length) return;
    HapticFeedback.selectionClick();
    setState(() => _pendingImages.removeAt(index));
  }

  Future<void> _checkForUpdate() async {
    if (_busy || _pendingUpdate != null) return;
    final info = await checkForUpdate(_api, widget.config.version);
    if (!mounted || info == null) return;
    setState(() => _pendingUpdate = info);
    final result = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        backgroundColor: AtlasColors.surface,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(26),
          side: BorderSide(color: AtlasColors.line),
        ),
        title: Text('Новая версия ${info.version}', style: AtlasText.title),
        content: Text(
          'Приложение обновлено до версии ${info.version}.',
          style: AtlasText.bodySoft,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text(
              'Позже',
              style: TextStyle(
                fontFamily: 'JetBrainsMono',
                fontSize: 10,
                letterSpacing: 1.6,
                color: AtlasColors.muted,
              ),
            ),
          ),
          TextButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text(
              'Обновить',
              style: TextStyle(
                fontFamily: 'JetBrainsMono',
                fontSize: 10,
                letterSpacing: 1.6,
                color: AtlasColors.cyan,
              ),
            ),
          ),
        ],
      ),
    );
    if (result != true || !mounted) return;
    final progress = ValueNotifier<double>(0);
    final progressText = ValueNotifier<String>('Подготовка...');
    showDialog<void>(
      context: context,
      barrierDismissible: false,
      builder: (context) => PopScope(
        canPop: false,
        child: AlertDialog(
          backgroundColor: AtlasColors.surface,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(26),
            side: BorderSide(color: AtlasColors.line),
          ),
          title: Text('Обновление', style: AtlasText.title),
          content: ValueListenableBuilder<String>(
            valueListenable: progressText,
            builder: (context, text, _) => Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(text, style: AtlasText.bodySoft),
                const SizedBox(height: 14),
                ValueListenableBuilder<double>(
                  valueListenable: progress,
                  builder: (context, v, _) => LinearProgressIndicator(
                    value: v > 0 && v <= 1 ? v : null,
                    backgroundColor: AtlasColors.line,
                    color: AtlasColors.cyan,
                    minHeight: 6,
                    borderRadius: BorderRadius.circular(6),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    String? path;
    try {
      path = await downloadApk(info, onProgress: (received, total) {
        if (total > 0) {
          progress.value = received / total;
          final mbR = (received / 1048576).toStringAsFixed(1);
          final mbT = (total / 1048576).toStringAsFixed(1);
          progressText.value = 'Скачивание $mbR / $mbT МБ';
        } else {
          progressText.value = 'Скачивание ${(received / 1048576).toStringAsFixed(1)} МБ';
        }
      });
    } finally {
      if (mounted) Navigator.of(context, rootNavigator: true).pop();
    }
    if (!mounted) return;
    if (path == null) {
      _snack('Не удалось скачать или проверить APK');
      return;
    }
    try {
      await installApk(path);
    } catch (e) {
      _snack('Установка не удалась: $e');
      return;
    }
  }

  void _stop() {
    final cancel = _cancel;
    if (!_busy || cancel == null) return;
    HapticFeedback.selectionClick();
    setState(() {
      _statusText = 'останавливаю…';
      _statusColor = AtlasColors.warn;
    });
    // close() может синхронно завершить поток, поэтому статус ставим до него:
    // финальный setState в _send должен выполниться последним.
    cancel.cancel();
  }

  void _newChat() {
    HapticFeedback.selectionClick();
    if (_busy) {
      _cancel?.cancel();
      _ticker?.cancel();
      _ticker = null;
    }
    setState(() {
      _messages.clear();
      _pendingImages.clear();
      _busy = false;
      _conversationId = null;
      _input.clear();
      _statusText = 'готово к работе';
      _statusColor = AtlasColors.muted;
      _pulsing = false;
    });
    widget.config.setConversation(null);
    _ping(silent: true);
  }

  Future<void> _openSettings() async {
    final changed = await Navigator.of(context).push<bool>(
      PageRouteBuilder(
        transitionDuration: const Duration(milliseconds: 320),
        reverseTransitionDuration: const Duration(milliseconds: 240),
        pageBuilder: (_, animation, __) => FadeTransition(
          opacity: animation,
          child: SettingsScreen(config: widget.config),
        ),
      ),
    );
    if (!mounted) return;
    _api = AtlasApi(
      baseUrl: widget.config.baseUrl,
      token: widget.config.token,
    );
    if (changed == true) _snack('Настройки сохранены');
    _ping();
  }

  Future<void> _openHistory() async {
    HapticFeedback.selectionClick();
    final picked = await showHistorySheet(
      context,
      api: _api,
      currentId: _conversationId,
      onDeleted: (id) {
        if (id != _conversationId) return;
        widget.config.setConversation(null);
        if (!mounted) return;
        setState(() {
          _conversationId = null;
          _messages.clear();
          _statusText = 'чат удалён';
          _statusColor = AtlasColors.muted;
          _pulsing = false;
        });
      },
    );
    if (picked == null || !mounted) return;
    await _loadConversation(picked.id);
  }

  Future<void> _loadConversation(String id, {bool silent = false}) async {
    if (_busy) {
      _cancel?.cancel();
      _ticker?.cancel();
      _ticker = null;
    }
    if (!silent) {
      setState(() {
        _loadingHistory = true;
        _statusText = 'загружаю чат';
        _statusColor = AtlasColors.violet;
        _pulsing = true;
      });
    }
    try {
      final detail = await _api.conversation(id);
      if (!mounted) return;
      setState(() {
        _messages
          ..clear()
          ..addAll(detail.messages);
        _conversationId = detail.id;
        _busy = false;
        _loadingHistory = false;
        _statusText = 'загружено · ${detail.messages.length}';
        _statusColor = AtlasColors.violet;
        _pulsing = false;
      });
      widget.config.setConversation(detail.id);
      _jumpToLatest();
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() {
        _loadingHistory = false;
        _statusText =
            error.status == 404 ? 'чат не найден' : 'не удалось загрузить';
        _statusColor = AtlasColors.danger;
        _pulsing = false;
      });
      if (error.status == 404) {
        _conversationId = null;
        widget.config.setConversation(null);
      }
      _snack(error.message);
    }
  }

  Future<void> _mic() async {
    try {
      final text = await Bridge.listen();
      if (!mounted) return;
      if (text == null || text.trim().isEmpty) {
        _snack('Речь не распознана');
        return;
      }
      _input.text = text.trim();
      _input.selection =
          TextSelection.collapsed(offset: _input.text.length);
      _inputFocus.requestFocus();
    } on PlatformException catch (error) {
      _snack(error.message ?? 'Распознавание недоступно');
    } on MissingPluginException {
      _snack('Распознавание недоступно на этом устройстве');
    }
  }

  void _snack(String text) {
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(text, style: AtlasText.bodySoft.copyWith(fontSize: 13.5)),
          duration: const Duration(milliseconds: 2400),
        ),
      );
  }

  void _jumpToLatest() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!_scroll.hasClients) return;
      _scroll.animateTo(
        0,
        duration: const Duration(milliseconds: 260),
        curve: Curves.easeOutCubic,
      );
    });
  }

  void _scheduleScroll() {
    if (_scrollScheduled) return;
    _scrollScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _scrollScheduled = false;
      if (!_scroll.hasClients) return;
      if (_scroll.offset > 160) return; // пользователь читает выше — не дёргаем
      if (_scroll.offset > 0.5) {
        _scroll.jumpTo(0);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AtlasColors.bg,
      resizeToAvoidBottomInset: true,
      body: AuroraBackground(
        child: SafeArea(
          bottom: false,
          child: Column(
            children: [
              _Header(
                statusText: _statusText,
                statusColor: _statusColor,
                pulsing: _pulsing,
                onStatusTap: _ping,
                onHistory: _openHistory,
                onNewChat: _newChat,
                onSettings: _openSettings,
              ),
              if (_loadingHistory)
                const Padding(
                  padding: EdgeInsets.symmetric(horizontal: 20),
                  child: LinearProgressIndicator(
                    minHeight: 1.6,
                    backgroundColor: Colors.transparent,
                    color: AtlasColors.violet,
                  ),
                ),
              Expanded(
                child: _messages.isEmpty
                    ? _EmptyState(onSuggestion: _send, onPickImage: _pickImage)
                    : ListView.builder(
                        controller: _scroll,
                        reverse: true,
                        padding: const EdgeInsets.fromLTRB(20, 18, 20, 14),
                        physics: const BouncingScrollPhysics(
                          parent: AlwaysScrollableScrollPhysics(),
                        ),
                        keyboardDismissBehavior:
                            ScrollViewKeyboardDismissBehavior.onDrag,
                        itemCount: _messages.length,
                        itemBuilder: (context, index) {
                          final message =
                              _messages[_messages.length - 1 - index];
                          return MessageBubble(
                            key: ObjectKey(message),
                            message: message,
                          );
                        },
                      ),
              ),
              Padding(
                padding: EdgeInsets.fromLTRB(
                  16,
                  6,
                  16,
                  MediaQuery.paddingOf(context).bottom + 12,
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (widget.config.token.trim().isEmpty)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 8),
                        child: GestureDetector(
                          onTap: _openSettings,
                          child: Text(
                            'ТОКЕН НЕ ЗАДАН · ОТКРОЙ НАСТРОЙКИ',
                            style: AtlasText.monoSmall.copyWith(
                              color: AtlasColors.warn,
                              letterSpacing: 1.4,
                            ),
                          ),
                        ),
                      ),
                    Composer(
                      controller: _input,
                      focusNode: _inputFocus,
                      onSend: _send,
                      onStop: _stop,
                      onMic: _mic,
                      onPickImage: _pickImage,
                      onRemoveImage: _removePendingImage,
                      busy: _busy,
                      pendingImages: _pendingImages,
                      picking: _picking,
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Header extends StatelessWidget {
  const _Header({
    required this.statusText,
    required this.statusColor,
    required this.pulsing,
    required this.onStatusTap,
    required this.onHistory,
    required this.onNewChat,
    required this.onSettings,
  });

  final String statusText;
  final Color statusColor;
  final bool pulsing;
  final VoidCallback onStatusTap;
  final VoidCallback onHistory;
  final VoidCallback onNewChat;
  final VoidCallback onSettings;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 8, 14, 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text('ATLAS', style: AtlasText.wordmark),
                  const SizedBox(height: 3),
                  Text(
                    'ЛОКАЛЬНЫЙ ИНТЕЛЛЕКТ',
                    style: AtlasText.monoSmall.copyWith(
                      letterSpacing: 2.6,
                      color: AtlasColors.cyan.withValues(alpha: 0.55),
                    ),
                  ),
                ],
              ),
              const Spacer(),
              GlassIconButton(
                icon: Icons.history_rounded,
                label: 'История',
                size: 40,
                onTap: onHistory,
              ),
              const SizedBox(width: 7),
              GlassIconButton(
                icon: Icons.add_comment_outlined,
                label: 'Новый чат',
                size: 40,
                onTap: onNewChat,
              ),
              const SizedBox(width: 7),
              GlassIconButton(
                icon: Icons.tune_rounded,
                label: 'Настройки',
                size: 40,
                onTap: onSettings,
              ),
            ],
          ),
          const SizedBox(height: 14),
          GestureDetector(
            onTap: onStatusTap,
            child: Row(
              children: [
                StatusPill(
                  label: statusText,
                  color: statusColor,
                  pulsing: pulsing,
                ),
                const Spacer(),
                Text(
                  'SSE · HTTPS',
                  style: AtlasText.monoSmall.copyWith(
                    color: AtlasColors.faint.withValues(alpha: 0.7),
                    letterSpacing: 1.6,
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(height: 12),
          Container(
            height: 1,
            decoration: BoxDecoration(
              gradient: LinearGradient(
                colors: [
                  Colors.transparent,
                  AtlasColors.cyan.withValues(alpha: 0.28),
                  AtlasColors.violet.withValues(alpha: 0.22),
                  Colors.transparent,
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _EmptyState extends StatelessWidget {
  const _EmptyState({required this.onSuggestion, required this.onPickImage});

  final ValueChanged<String> onSuggestion;
  final VoidCallback onPickImage;

  static const _suggestions = [
    'Квантовая запутанность — простыми словами',
    'План продуктивного дня',
    'Придумай имя для проекта',
  ];

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) => SingleChildScrollView(
        physics: const BouncingScrollPhysics(),
        padding: const EdgeInsets.fromLTRB(24, 8, 24, 8),
        child: ConstrainedBox(
          constraints: BoxConstraints(minHeight: constraints.maxHeight),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Container(
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  boxShadow: [
                    BoxShadow(
                      color: AtlasColors.cyan.withValues(alpha: 0.12),
                      blurRadius: 70,
                      spreadRadius: 6,
                    ),
                    BoxShadow(
                      color: AtlasColors.violet.withValues(alpha: 0.12),
                      blurRadius: 90,
                      spreadRadius: 2,
                    ),
                  ],
                ),
                child: const OrbitLogo(size: 170),
              ),
              const SizedBox(height: 22),
              Text(
                'СИГНАЛ ГОТОВ',
                style: AtlasText.monoStrong.copyWith(
                  letterSpacing: 5,
                  color: AtlasColors.cyan,
                  fontSize: 10,
                ),
              ),
              const SizedBox(height: 12),
              const Text(
                'Спроси что угодно',
                textAlign: TextAlign.center,
                style: AtlasText.display,
              ),
              const SizedBox(height: 8),
              ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 300),
                child: Text(
                  'Локальная модель на твоём сервере. Ничего не уходит в облако.',
                  textAlign: TextAlign.center,
                  style: AtlasText.bodySoft.copyWith(
                    color: AtlasColors.muted,
                    fontSize: 13.5,
                  ),
                ),
              ),
              const SizedBox(height: 18),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                alignment: WrapAlignment.center,
                children: [
                  const _CapabilityPill(
                    icon: Icons.chat_bubble_outline_rounded,
                    label: 'Текст и код',
                  ),
                  const _CapabilityPill(
                    icon: Icons.mic_none_rounded,
                    label: 'Голос',
                  ),
                  _CapabilityPill(
                    icon: Icons.add_a_photo_rounded,
                    label: 'Фото и камера',
                    accent: true,
                    onTap: onPickImage,
                  ),
                ],
              ),
              const SizedBox(height: 14),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                alignment: WrapAlignment.center,
                children: [
                  for (final text in _suggestions)
                    _SuggestionChip(
                      text: text,
                      onTap: () => onSuggestion(text),
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _CapabilityPill extends StatelessWidget {
  const _CapabilityPill({
    required this.icon,
    required this.label,
    this.accent = false,
    this.onTap,
  });

  final IconData icon;
  final String label;
  final bool accent;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final color = accent ? AtlasColors.cyan : AtlasColors.muted;
    final content = Container(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(30),
        color: accent
            ? AtlasColors.cyan.withValues(alpha: 0.10)
            : Colors.white.withValues(alpha: 0.03),
        border: Border.all(
          color: accent
              ? AtlasColors.cyan.withValues(alpha: 0.45)
              : AtlasColors.lineSoft,
        ),
        boxShadow: accent
            ? [
                BoxShadow(
                  color: AtlasColors.cyan.withValues(alpha: 0.14),
                  blurRadius: 18,
                  spreadRadius: -4,
                ),
              ]
            : null,
      ),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 7),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 14, color: color),
          const SizedBox(width: 6),
          Text(
            label,
            style: AtlasText.monoSmall.copyWith(
              fontSize: 9.5,
              letterSpacing: 0.8,
              color: accent ? AtlasColors.cyanSoft : AtlasColors.textSoft,
            ),
          ),
        ],
      ),
    );
    if (onTap == null) return content;
    return Semantics(
      button: true,
      label: 'Прикрепить фото',
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: onTap,
          borderRadius: BorderRadius.circular(30),
          child: content,
        ),
      ),
    );
  }
}

/// Нижняя шторка выбора источника фото: галерея (несколько снимков) или камера.
class _PhotoSourceSheet extends StatelessWidget {
  const _PhotoSourceSheet({required this.remaining});

  final int remaining;

  @override
  Widget build(BuildContext context) {
    return SafeArea(
      top: false,
      child: Container(
        margin: const EdgeInsets.fromLTRB(12, 0, 12, 12),
        padding: const EdgeInsets.fromLTRB(18, 14, 18, 18),
        decoration: BoxDecoration(
          color: const Color(0xFF0B1524),
          borderRadius: BorderRadius.circular(28),
          border: Border.all(color: AtlasColors.cyan.withValues(alpha: 0.22)),
          boxShadow: [
            BoxShadow(
              color: Colors.black.withValues(alpha: 0.55),
              blurRadius: 34,
              offset: const Offset(0, 14),
            ),
          ],
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Center(
              child: Container(
                width: 38,
                height: 4,
                decoration: BoxDecoration(
                  color: Colors.white.withValues(alpha: 0.14),
                  borderRadius: BorderRadius.circular(4),
                ),
              ),
            ),
            const SizedBox(height: 16),
            Row(
              children: [
                const Icon(
                  Icons.add_a_photo_rounded,
                  size: 18,
                  color: AtlasColors.cyan,
                ),
                const SizedBox(width: 9),
                Expanded(
                  child: Text(
                    'Прикрепить фото',
                    style: AtlasText.title.copyWith(fontSize: 18),
                  ),
                ),
                Text(
                  'до $remaining',
                  style: AtlasText.monoSmall.copyWith(
                    color: AtlasColors.muted,
                    letterSpacing: 1.2,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 6),
            Text(
              'Atlas распознает изображение и ответит с учётом деталей на фото.',
              style: AtlasText.bodySoft.copyWith(
                fontSize: 13,
                color: AtlasColors.muted,
              ),
            ),
            const SizedBox(height: 16),
            _SheetOption(
              icon: Icons.photo_library_rounded,
              title: 'Галерея',
              subtitle: 'Можно выбрать несколько снимков',
              onTap: () => Navigator.of(context).pop(ImageSource.gallery),
            ),
            const SizedBox(height: 10),
            _SheetOption(
              icon: Icons.photo_camera_rounded,
              title: 'Камера',
              subtitle: 'Снять фото прямо сейчас',
              onTap: () => Navigator.of(context).pop(ImageSource.camera),
            ),
          ],
        ),
      ),
    );
  }
}

class _SheetOption extends StatelessWidget {
  const _SheetOption({
    required this.icon,
    required this.title,
    required this.subtitle,
    required this.onTap,
  });

  final IconData icon;
  final String title;
  final String subtitle;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(18),
        child: Ink(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(18),
            color: AtlasColors.cyan.withValues(alpha: 0.06),
            border: Border.all(color: AtlasColors.cyan.withValues(alpha: 0.22)),
          ),
          child: Row(
            children: [
              Container(
                width: 42,
                height: 42,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  gradient: LinearGradient(
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                    colors: [
                      AtlasColors.cyan.withValues(alpha: 0.26),
                      AtlasColors.violet.withValues(alpha: 0.22),
                    ],
                  ),
                ),
                child: Icon(icon, size: 21, color: AtlasColors.cyanSoft),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      title,
                      style: AtlasText.body.copyWith(
                        fontSize: 15.5,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      subtitle,
                      style: AtlasText.bodySoft.copyWith(
                        fontSize: 12.5,
                        color: AtlasColors.muted,
                      ),
                    ),
                  ],
                ),
              ),
              const Icon(
                Icons.chevron_right_rounded,
                color: AtlasColors.muted,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _SuggestionChip extends StatelessWidget {
  const _SuggestionChip({required this.text, required this.onTap});

  final String text;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(30),
        child: Ink(
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(30),
            color: Colors.white.withValues(alpha: 0.035),
            border: Border.all(color: AtlasColors.line),
          ),
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
          child: Text(
            text,
            style: AtlasText.bodySoft.copyWith(
              fontSize: 12.5,
              color: AtlasColors.textSoft,
            ),
          ),
        ),
      ),
    );
  }
}
