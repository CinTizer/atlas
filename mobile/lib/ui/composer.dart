import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/material.dart';

import '../theme.dart';

/// Сколько фото можно прикрепить к одному сообщению.
const int kMaxPendingPhotos = 4;

class Composer extends StatelessWidget {
  const Composer({
    super.key,
    required this.controller,
    required this.focusNode,
    required this.onSend,
    required this.onStop,
    required this.onMic,
    required this.onPickImage,
    required this.onRemoveImage,
    required this.busy,
    this.pendingImages = const [],
    this.picking = false,
  });

  final TextEditingController controller;
  final FocusNode focusNode;
  final VoidCallback onSend;
  final VoidCallback onStop;
  final VoidCallback onMic;
  final VoidCallback? onPickImage;
  final ValueChanged<int> onRemoveImage;
  final bool busy;
  final List<String> pendingImages;
  final bool picking;

  @override
  Widget build(BuildContext context) {
    final hasPhotos = pendingImages.isNotEmpty;
    return Container(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(26),
        gradient: const LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [Color(0xFF0D1928), Color(0xFF080F19)],
        ),
        border: Border.all(
          color: AtlasColors.cyan.withValues(alpha: hasPhotos ? 0.42 : 0.18),
          width: 1,
        ),
        boxShadow: [
          BoxShadow(
            color: Colors.black.withValues(alpha: 0.45),
            blurRadius: 26,
            spreadRadius: 2,
            offset: const Offset(0, 10),
          ),
          BoxShadow(
            color: AtlasColors.cyan.withValues(alpha: hasPhotos ? 0.12 : 0.06),
            blurRadius: 36,
            spreadRadius: -8,
          ),
        ],
      ),
      padding: const EdgeInsets.fromLTRB(14, 8, 8, 8),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (hasPhotos) _tray(context),
          Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(4, 8, 0, 8),
                  child: TextField(
                    controller: controller,
                    focusNode: focusNode,
                    minLines: 1,
                    maxLines: 5,
                    textCapitalization: TextCapitalization.sentences,
                    keyboardType: TextInputType.multiline,
                    style: AtlasText.body.copyWith(fontSize: 15),
                    cursorColor: AtlasColors.cyan,
                    cursorWidth: 1.6,
                    cursorRadius: const Radius.circular(2),
                    decoration: InputDecoration(
                      isDense: true,
                      border: InputBorder.none,
                      hintText: busy
                          ? 'Атлас отвечает…'
                          : hasPhotos
                              ? 'Подпись к фото…'
                              : 'Сообщение или фото…',
                      hintStyle: AtlasText.body.copyWith(
                        fontSize: 15,
                        color: AtlasColors.faint,
                      ),
                      contentPadding: EdgeInsets.zero,
                    ),
                  ),
                ),
              ),
              const SizedBox(width: 6),
              _RoundAction(
                icon: Icons.mic_none_rounded,
                label: 'Голосовой ввод',
                onTap: busy ? null : onMic,
                size: 42,
              ),
              const SizedBox(width: 7),
              _PhotoAction(
                count: pendingImages.length,
                loading: picking,
                onTap: busy || picking ? null : onPickImage,
              ),
              const SizedBox(width: 7),
              ValueListenableBuilder<TextEditingValue>(
                valueListenable: controller,
                builder: (context, value, _) {
                  final canSend =
                      busy || value.text.trim().isNotEmpty || hasPhotos;
                  return _SendButton(
                    busy: busy,
                    enabled: canSend,
                    onTap: busy ? onStop : (canSend ? onSend : null),
                  );
                },
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _tray(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(2, 4, 4, 2),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Icon(
                Icons.photo_library_rounded,
                size: 13,
                color: AtlasColors.cyan,
              ),
              const SizedBox(width: 6),
              Expanded(
                child: Text(
                  'ФОТО К ОТПРАВКЕ · ${pendingImages.length} ИЗ $kMaxPendingPhotos',
                  style: AtlasText.monoSmall.copyWith(
                    color: AtlasColors.cyanSoft,
                    letterSpacing: 1.3,
                  ),
                ),
              ),
              Text(
                'нажми ↗ чтобы отправить',
                style: AtlasText.monoSmall.copyWith(
                  color: AtlasColors.faint,
                  letterSpacing: 0.6,
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          SizedBox(
            height: 64,
            child: ListView.separated(
              scrollDirection: Axis.horizontal,
              physics: const BouncingScrollPhysics(),
              itemCount:
                  pendingImages.length + (pendingImages.length < kMaxPendingPhotos ? 1 : 0),
              separatorBuilder: (_, __) => const SizedBox(width: 8),
              itemBuilder: (context, index) {
                if (index >= pendingImages.length) {
                  return _AddTile(onTap: busy ? null : onPickImage);
                }
                return _PendingThumb(
                  bytes: _decode(pendingImages[index]),
                  index: index,
                  onRemove: () => onRemoveImage(index),
                );
              },
            ),
          ),
          const SizedBox(height: 4),
        ],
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

class _PendingThumb extends StatelessWidget {
  const _PendingThumb({
    required this.bytes,
    required this.index,
    required this.onRemove,
  });

  final Uint8List? bytes;
  final int index;
  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      label: 'Фото ${index + 1}',
      child: SizedBox(
        width: 64,
        height: 64,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned.fill(
              child: Container(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(16),
                  border: Border.all(
                    color: AtlasColors.cyan.withValues(alpha: 0.35),
                  ),
                  color: const Color(0xFF101C2C),
                ),
                clipBehavior: Clip.antiAlias,
                child: bytes == null
                    ? const Icon(
                        Icons.broken_image_outlined,
                        color: AtlasColors.faint,
                        size: 22,
                      )
                    : Image.memory(
                        bytes!,
                        fit: BoxFit.cover,
                        gaplessPlayback: true,
                        filterQuality: FilterQuality.medium,
                      ),
              ),
            ),
            Positioned(
              top: -6,
              right: -6,
              child: Material(
                color: const Color(0xFF122033),
                shape: const CircleBorder(
                  side: BorderSide(color: AtlasColors.line),
                ),
                child: InkWell(
                  onTap: onRemove,
                  customBorder: const CircleBorder(),
                  child: const SizedBox(
                    width: 24,
                    height: 24,
                    child: Icon(
                      Icons.close_rounded,
                      size: 14,
                      color: AtlasColors.textSoft,
                    ),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _AddTile extends StatelessWidget {
  const _AddTile({required this.onTap});

  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      label: 'Добавить фото',
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: onTap,
          borderRadius: BorderRadius.circular(16),
          child: Container(
            width: 64,
            height: 64,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(16),
              color: AtlasColors.cyan.withValues(alpha: 0.06),
              border: Border.all(
                color: AtlasColors.cyan.withValues(alpha: 0.30),
              ),
            ),
            child: const Icon(
              Icons.add_a_photo_outlined,
              size: 22,
              color: AtlasColors.cyan,
            ),
          ),
        ),
      ),
    );
  }
}

class _RoundAction extends StatelessWidget {
  const _RoundAction({
    required this.icon,
    required this.label,
    required this.onTap,
    required this.size,
  });

  final IconData icon;
  final String label;
  final VoidCallback? onTap;
  final double size;

  @override
  Widget build(BuildContext context) {
    final enabled = onTap != null;
    return Semantics(
      button: true,
      label: label,
      child: Tooltip(
        message: label,
        child: Material(
          color: Colors.transparent,
          child: InkWell(
            onTap: onTap,
            borderRadius: BorderRadius.circular(size / 2),
            child: Container(
              width: size,
              height: size,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: Colors.white.withValues(alpha: 0.045),
                border: Border.all(color: AtlasColors.lineSoft),
              ),
              child: Icon(
                icon,
                size: size * 0.46,
                color: enabled ? AtlasColors.textSoft : AtlasColors.faint,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Заметная кнопка прикрепления фото: всегда подсвечена цианом,
/// с бейджем-счётчиком, когда фото уже выбраны.
class _PhotoAction extends StatelessWidget {
  const _PhotoAction({
    required this.count,
    required this.loading,
    required this.onTap,
  });

  final int count;
  final bool loading;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final enabled = onTap != null;
    final active = count > 0;
    return Semantics(
      button: true,
      label: active ? 'Прикреплено фото: $count. Добавить ещё' : 'Прикрепить фото',
      child: Tooltip(
        message: active ? 'Фото прикреплено: $count' : 'Прикрепить фото',
        child: Opacity(
          opacity: enabled || loading ? 1 : 0.4,
          child: Material(
            color: Colors.transparent,
            child: InkWell(
              onTap: onTap,
              customBorder: const CircleBorder(),
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  Container(
                    width: 44,
                    height: 44,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      gradient: LinearGradient(
                        begin: Alignment.topLeft,
                        end: Alignment.bottomRight,
                        colors: active
                            ? const [Color(0xFF3EF2FF), Color(0xFF8C5CFF)]
                            : const [
                                Color(0x2E3EF2FF),
                                Color(0x1F8C5CFF),
                              ],
                      ),
                      border: Border.all(
                        color: active
                            ? Colors.transparent
                            : AtlasColors.cyan.withValues(alpha: 0.55),
                      ),
                      boxShadow: [
                        BoxShadow(
                          color: AtlasColors.cyan
                              .withValues(alpha: active ? 0.35 : 0.14),
                          blurRadius: 16,
                          spreadRadius: -3,
                        ),
                      ],
                    ),
                    child: loading
                        ? const Padding(
                            padding: EdgeInsets.all(13),
                            child: CircularProgressIndicator(
                              strokeWidth: 2,
                              color: AtlasColors.cyan,
                            ),
                          )
                        : Icon(
                            Icons.add_a_photo_rounded,
                            size: 20,
                            color: active ? AtlasColors.ink : AtlasColors.cyan,
                          ),
                  ),
                  if (active)
                    Positioned(
                      top: -4,
                      right: -4,
                      child: Container(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 5,
                          vertical: 1,
                        ),
                        constraints: const BoxConstraints(minWidth: 17),
                        decoration: BoxDecoration(
                          color: AtlasColors.magenta,
                          borderRadius: BorderRadius.circular(10),
                          border: Border.all(
                            color: const Color(0xFF080F19),
                            width: 1.5,
                          ),
                        ),
                        child: Text(
                          '$count',
                          textAlign: TextAlign.center,
                          style: const TextStyle(
                            fontFamily: 'JetBrainsMono',
                            fontSize: 10,
                            fontWeight: FontWeight.w700,
                            color: Colors.white,
                            height: 1.2,
                          ),
                        ),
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
}

class _SendButton extends StatelessWidget {
  const _SendButton({
    required this.busy,
    required this.enabled,
    required this.onTap,
  });

  final bool busy;
  final bool enabled;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      label: busy ? 'Остановить' : 'Отправить',
      child: AnimatedOpacity(
        duration: const Duration(milliseconds: 180),
        opacity: enabled ? 1 : 0.35,
        child: Container(
          width: 46,
          height: 46,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            gradient: busy
                ? const LinearGradient(
                    colors: [Color(0xFFFF6B8B), Color(0xFFFF3D6E)],
                  )
                : AtlasColors.sendGradient,
            boxShadow: [
              BoxShadow(
                color: (busy ? AtlasColors.danger : AtlasColors.cyan)
                    .withValues(alpha: 0.38),
                blurRadius: 18,
                spreadRadius: -2,
              ),
            ],
          ),
          child: Material(
            color: Colors.transparent,
            child: InkWell(
              onTap: onTap,
              customBorder: const CircleBorder(),
              child: Icon(
                busy ? Icons.stop_rounded : Icons.arrow_upward_rounded,
                size: 22,
                color: AtlasColors.ink,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
