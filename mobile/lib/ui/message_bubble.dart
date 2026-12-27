import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../core/models.dart';
import '../theme.dart';
import 'typing_dots.dart';

class MessageBubble extends StatelessWidget {
  const MessageBubble({super.key, required this.message});

  final ChatMessage message;

  @override
  Widget build(BuildContext context) {
    final isUser = message.sender == Sender.user;
    return TweenAnimationBuilder<double>(
      tween: Tween(begin: 0, end: 1),
      duration: const Duration(milliseconds: 420),
      curve: Curves.easeOutCubic,
      builder: (context, value, child) => Opacity(
        opacity: value,
        child: Transform.translate(
          offset: Offset(0, (1 - value) * 14),
          child: child,
        ),
      ),
      child: isUser ? _user(context) : _assistant(context),
    );
  }

  Widget _user(BuildContext context) {
    final hasImages = message.images.isNotEmpty;
    final caption = message.text.trim();
    final showText = caption.isNotEmpty && !(hasImages && caption == 'Фото');
    final maxWidth = MediaQuery.sizeOf(context).width * 0.76;
    return Padding(
      padding: EdgeInsets.only(left: hasImages ? 34 : 52, top: 6, bottom: 6),
      child: Align(
        alignment: Alignment.centerRight,
        child: GestureDetector(
          onLongPress: () => _copy(context),
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: maxWidth),
            child: Container(
              padding: hasImages
                  ? const EdgeInsets.fromLTRB(6, 6, 6, 8)
                  : const EdgeInsets.fromLTRB(16, 12, 16, 13),
              decoration: BoxDecoration(
                gradient: AtlasColors.userGradient,
                borderRadius: const BorderRadius.only(
                  topLeft: Radius.circular(22),
                  topRight: Radius.circular(22),
                  bottomLeft: Radius.circular(22),
                  bottomRight: Radius.circular(7),
                ),
                boxShadow: [
                  BoxShadow(
                    color: AtlasColors.cyan.withValues(alpha: 0.18),
                    blurRadius: 26,
                    spreadRadius: -6,
                    offset: const Offset(0, 8),
                  ),
                ],
              ),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment:
                    hasImages ? CrossAxisAlignment.stretch : CrossAxisAlignment.start,
                children: [
                  if (hasImages) _images(context),
                  if (showText)
                    Padding(
                      padding: hasImages
                          ? const EdgeInsets.fromLTRB(10, 9, 10, 4)
                          : EdgeInsets.zero,
                      child: Text(
                        message.text,
                        style: AtlasText.body.copyWith(
                          color: AtlasColors.ink,
                          fontSize: 15,
                          fontWeight: FontWeight.w600,
                          height: 1.45,
                        ),
                      ),
                    ),
                  if (hasImages && caption.isNotEmpty && !showText)
                    Padding(
                      padding: const EdgeInsets.fromLTRB(10, 6, 10, 2),
                      child: Row(
                        children: [
                          const Icon(
                            Icons.photo_camera_back_rounded,
                            size: 13,
                            color: AtlasColors.ink,
                          ),
                          const SizedBox(width: 5),
                          Text(
                            message.images.length == 1
                                ? 'Фото'
                                : 'Фото · ${message.images.length}',
                            style: const TextStyle(
                              fontFamily: 'JetBrainsMono',
                              fontSize: 9.5,
                              fontWeight: FontWeight.w700,
                              letterSpacing: 1.2,
                              color: AtlasColors.ink,
                            ),
                          ),
                        ],
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _images(BuildContext context) {
    final decoded = <Uint8List?>[for (final item in message.images) _decode(item)];
    if (decoded.length == 1) {
      return _ImageTile(
        bytes: decoded.first,
        width: 228,
        height: 244,
        radius: 17,
        onTap: () => _openViewer(context, decoded.first),
      );
    }
    const gap = 5.0;
    const side = 108.0;
    return SizedBox(
      width: side * 2 + gap,
      child: Wrap(
        spacing: gap,
        runSpacing: gap,
        children: [
          for (final bytes in decoded)
            _ImageTile(
              bytes: bytes,
              width: side,
              height: side,
              radius: 14,
              onTap: () => _openViewer(context, bytes),
            ),
        ],
      ),
    );
  }

  Future<void> _openViewer(BuildContext context, Uint8List? bytes) async {
    if (bytes == null) return;
    await showGeneralDialog<void>(
      context: context,
      barrierDismissible: true,
      barrierLabel: 'Закрыть фото',
      barrierColor: Colors.black.withValues(alpha: 0.92),
      transitionDuration: const Duration(milliseconds: 200),
      pageBuilder: (context, _, __) => GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: () => Navigator.of(context).pop(),
        child: SafeArea(
          child: Stack(
            children: [
              Positioned.fill(
                child: InteractiveViewer(
                  minScale: 0.8,
                  maxScale: 4,
                  child: Center(
                    child: Image.memory(bytes, fit: BoxFit.contain),
                  ),
                ),
              ),
              Positioned(
                top: 10,
                right: 10,
                child: Material(
                  color: Colors.white.withValues(alpha: 0.10),
                  shape: const CircleBorder(
                    side: BorderSide(color: AtlasColors.line),
                  ),
                  child: InkWell(
                    onTap: () => Navigator.of(context).pop(),
                    customBorder: const CircleBorder(),
                    child: const SizedBox(
                      width: 42,
                      height: 42,
                      child: Icon(
                        Icons.close_rounded,
                        color: AtlasColors.text,
                        size: 22,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
      transitionBuilder: (_, animation, __, child) => FadeTransition(
        opacity: animation,
        child: child,
      ),
    );
  }

  Widget _assistant(BuildContext context) {
    final emptyStreaming = message.streaming && message.text.trim().isEmpty;
    return Padding(
      padding: const EdgeInsets.only(right: 26, top: 6, bottom: 6),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          _Avatar(failed: message.failed),
          const SizedBox(width: 10),
          Flexible(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                GestureDetector(
                  onLongPress: () => _copy(context),
                  child: Container(
                    padding: const EdgeInsets.fromLTRB(16, 13, 16, 14),
                    decoration: BoxDecoration(
                      borderRadius: const BorderRadius.only(
                        topLeft: Radius.circular(7),
                        topRight: Radius.circular(22),
                        bottomLeft: Radius.circular(22),
                        bottomRight: Radius.circular(22),
                      ),
                      gradient: LinearGradient(
                        begin: Alignment.topLeft,
                        end: Alignment.bottomRight,
                        colors: message.failed
                            ? const [Color(0x22FF5C7A), Color(0x0AFF5C7A)]
                            : const [Color(0x14FFFFFF), Color(0x07FFFFFF)],
                      ),
                      border: Border.all(
                        color: message.failed
                            ? AtlasColors.danger.withValues(alpha: 0.45)
                            : AtlasColors.lineSoft,
                      ),
                    ),
                    child: emptyStreaming
                        ? const Padding(
                            padding: EdgeInsets.symmetric(vertical: 6),
                            child: TypingDots(),
                          )
                        : Text.rich(
                            TextSpan(
                              children: [
                                TextSpan(
                                  text: message.text,
                                  style: AtlasText.body.copyWith(
                                    fontSize: 15,
                                    height: 1.55,
                                    color: message.failed
                                        ? const Color(0xFFFFB6C3)
                                        : AtlasColors.text,
                                  ),
                                ),
                                if (message.streaming)
                                  const WidgetSpan(
                                    alignment: PlaceholderAlignment.middle,
                                    child: StreamingCaret(),
                                  ),
                              ],
                            ),
                          ),
                  ),
                ),
                _meta(),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _meta() {
    final String label;
    final Color color;
    if (message.failed) {
      label = 'ошибка';
      color = AtlasColors.danger;
    } else if (message.streaming) {
      label = 'генерирую';
      color = AtlasColors.cyan;
    } else if (message.elapsedMs != null) {
      label = 'atlas · ${(message.elapsedMs! / 1000).toStringAsFixed(1)} с';
      color = AtlasColors.faint;
    } else {
      label = 'atlas';
      color = AtlasColors.faint;
    }
    return Padding(
      padding: const EdgeInsets.only(top: 6, left: 4),
      child: Text(
        label.toUpperCase(),
        style: AtlasText.monoSmall.copyWith(letterSpacing: 1.6, color: color),
      ),
    );
  }

  Future<void> _copy(BuildContext context) async {
    await Clipboard.setData(ClipboardData(text: message.text));
    if (!context.mounted) return;
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text('Скопировано', style: AtlasText.bodySoft),
          duration: const Duration(milliseconds: 1200),
        ),
      );
  }
}

Uint8List? _decode(String base64Text) {
  try {
    return base64Decode(base64Text);
  } catch (_) {
    return null;
  }
}

class _ImageTile extends StatelessWidget {
  const _ImageTile({
    required this.bytes,
    required this.width,
    required this.height,
    required this.radius,
    required this.onTap,
  });

  final Uint8List? bytes;
  final double width;
  final double height;
  final double radius;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: bytes != null,
      label: 'Открыть фото',
      child: Material(
        color: const Color(0xFF0E2233),
        borderRadius: BorderRadius.circular(radius),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: bytes == null ? null : onTap,
          child: SizedBox(
            width: width,
            height: height,
            child: bytes == null
                ? const Center(
                    child: Icon(
                      Icons.broken_image_outlined,
                      color: AtlasColors.faint,
                      size: 28,
                    ),
                  )
                : Image.memory(
                    bytes!,
                    fit: BoxFit.cover,
                    gaplessPlayback: true,
                    filterQuality: FilterQuality.medium,
                  ),
          ),
        ),
      ),
    );
  }
}

class _Avatar extends StatelessWidget {
  const _Avatar({this.failed = false});

  final bool failed;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: 28,
      height: 28,
      margin: const EdgeInsets.only(top: 6),
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: failed
              ? const [AtlasColors.danger, Color(0xFF7A2233)]
              : const [AtlasColors.cyan, AtlasColors.violet],
        ),
        boxShadow: [
          BoxShadow(
            color: (failed ? AtlasColors.danger : AtlasColors.cyan)
                .withValues(alpha: 0.35),
            blurRadius: 14,
            spreadRadius: -2,
          ),
        ],
      ),
      alignment: Alignment.center,
      child: Text(
        failed ? '!' : 'A',
        style: const TextStyle(
          fontFamily: 'Unbounded',
          fontSize: 11,
          fontWeight: FontWeight.w700,
          color: AtlasColors.ink,
          height: 1,
        ),
      ),
    );
  }
}
