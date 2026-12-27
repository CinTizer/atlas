import 'package:flutter/material.dart';

import '../core/api.dart';
import '../core/format.dart';
import '../core/models.dart';
import '../theme.dart';
import 'glass.dart';

/// Нижняя панель истории чатов. Возвращает выбранный чат через Navigator.pop.
class HistorySheet extends StatefulWidget {
  const HistorySheet({
    super.key,
    required this.api,
    this.currentId,
    this.onDeleted,
  });

  final AtlasApi api;
  final String? currentId;
  final ValueChanged<String>? onDeleted;

  @override
  State<HistorySheet> createState() => _HistorySheetState();
}

class _HistorySheetState extends State<HistorySheet> {
  List<ConversationSummary>? _items;
  String? _error;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final items = await widget.api.conversations();
      if (!mounted) return;
      setState(() {
        _items = items;
        _loading = false;
      });
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() {
        _error = error.message;
        _loading = false;
      });
    }
  }

  Future<void> _confirmDelete(ConversationSummary item) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        backgroundColor: AtlasColors.surface,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(24),
          side: BorderSide(color: AtlasColors.danger.withValues(alpha: 0.35)),
        ),
        title: const Text('Удалить чат?', style: AtlasText.title),
        content: Text(
          '«${item.title}» и вся переписка исчезнут с сервера.',
          style: AtlasText.bodySoft,
        ),
        actionsPadding: const EdgeInsets.fromLTRB(16, 0, 16, 14),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text(
              'ОТМЕНА',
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
              'УДАЛИТЬ',
              style: TextStyle(
                fontFamily: 'JetBrainsMono',
                fontSize: 10,
                letterSpacing: 1.6,
                color: AtlasColors.danger,
              ),
            ),
          ),
        ],
      ),
    );
    if (confirmed != true) return;

    try {
      await widget.api.deleteConversation(item.id);
      if (!mounted) return;
      setState(() => _items?.removeWhere((entry) => entry.id == item.id));
      widget.onDeleted?.call(item.id);
    } on ApiException catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(error.message, style: AtlasText.bodySoft)),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final height = MediaQuery.sizeOf(context).height * 0.78;
    return Container(
      height: height,
      decoration: BoxDecoration(
        borderRadius: const BorderRadius.vertical(top: Radius.circular(30)),
        gradient: const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xFF0B1420), Color(0xFF05090F)],
        ),
        border: Border(
          top: BorderSide(color: AtlasColors.cyan.withValues(alpha: 0.22)),
        ),
      ),
      child: Column(
        children: [
          const SizedBox(height: 10),
          Container(
            width: 46,
            height: 4,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(2),
              color: Colors.white.withValues(alpha: 0.16),
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(22, 18, 14, 12),
            child: Row(
              children: [
                Container(
                  width: 38,
                  height: 38,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: AtlasColors.violet.withValues(alpha: 0.12),
                    border: Border.all(
                      color: AtlasColors.violet.withValues(alpha: 0.32),
                    ),
                  ),
                  child: const Icon(
                    Icons.history_rounded,
                    size: 19,
                    color: AtlasColors.violetSoft,
                  ),
                ),
                const SizedBox(width: 12),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('ИСТОРИЯ', style: AtlasText.label),
                    const SizedBox(height: 2),
                    Text(
                      _items == null
                          ? 'загрузка…'
                          : '${_items!.length} ${plural(_items!.length, 'чат', 'чата', 'чатов')}',
                      style: AtlasText.monoSmall.copyWith(color: AtlasColors.faint),
                    ),
                  ],
                ),
                const Spacer(),
                GlassIconButton(
                  icon: Icons.close_rounded,
                  label: 'Закрыть',
                  size: 38,
                  onTap: () => Navigator.pop(context),
                ),
              ],
            ),
          ),
          Divider(height: 1, color: AtlasColors.lineSoft),
          Expanded(child: _body()),
          if (_items != null && _items!.isNotEmpty)
            Padding(
              padding: const EdgeInsets.fromLTRB(22, 8, 22, 18),
              child: Text(
                'УДЕРЖИВАЙ ЧАТ, ЧТОБЫ УДАЛИТЬ',
                style: AtlasText.monoSmall.copyWith(color: AtlasColors.faint),
              ),
            ),
        ],
      ),
    );
  }

  Widget _body() {
    if (_loading) {
      return const Center(
        child: SizedBox(
          width: 26,
          height: 26,
          child: CircularProgressIndicator(
            strokeWidth: 2,
            color: AtlasColors.cyan,
          ),
        ),
      );
    }
    if (_error != null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(28),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(
                Icons.cloud_off_rounded,
                color: AtlasColors.danger,
                size: 34,
              ),
              const SizedBox(height: 14),
              Text(
                _error!,
                textAlign: TextAlign.center,
                style: AtlasText.bodySoft,
              ),
              const SizedBox(height: 18),
              OutlineButton(
                label: 'ПОВТОРИТЬ',
                icon: Icons.refresh_rounded,
                height: 44,
                onTap: _load,
              ),
            ],
          ),
        ),
      );
    }
    final items = _items ?? const <ConversationSummary>[];
    if (items.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(32),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(
                Icons.forum_outlined,
                size: 40,
                color: AtlasColors.muted.withValues(alpha: 0.6),
              ),
              const SizedBox(height: 16),
              const Text('Пока пусто', style: AtlasText.title),
              const SizedBox(height: 6),
              Text(
                'Задай первый вопрос — чат сохранится здесь.',
                textAlign: TextAlign.center,
                style: AtlasText.bodySoft.copyWith(color: AtlasColors.muted),
              ),
            ],
          ),
        ),
      );
    }

    return ListView.separated(
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 8),
      physics: const BouncingScrollPhysics(),
      itemCount: items.length,
      separatorBuilder: (_, __) => const SizedBox(height: 9),
      itemBuilder: (context, index) {
        final item = items[index];
        final current = item.id == widget.currentId;
        return _HistoryTile(
          item: item,
          current: current,
          onTap: () => Navigator.pop(context, item),
          onLongPress: () => _confirmDelete(item),
          onDelete: () => _confirmDelete(item),
        );
      },
    );
  }
}

class _HistoryTile extends StatelessWidget {
  const _HistoryTile({
    required this.item,
    required this.current,
    required this.onTap,
    required this.onLongPress,
    required this.onDelete,
  });

  final ConversationSummary item;
  final bool current;
  final VoidCallback onTap;
  final VoidCallback onLongPress;
  final VoidCallback onDelete;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: onTap,
        onLongPress: onLongPress,
        borderRadius: BorderRadius.circular(18),
        child: Ink(
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(18),
            color: current
                ? AtlasColors.cyan.withValues(alpha: 0.07)
                : Colors.white.withValues(alpha: 0.028),
            border: Border.all(
              color: current
                  ? AtlasColors.cyan.withValues(alpha: 0.30)
                  : AtlasColors.lineSoft,
            ),
          ),
          padding: const EdgeInsets.fromLTRB(14, 11, 6, 11),
          child: Row(
            children: [
              Container(
                width: 34,
                height: 34,
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(11),
                  gradient: LinearGradient(
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                    colors: current
                        ? const [AtlasColors.cyan, AtlasColors.violet]
                        : const [Color(0x22FFFFFF), Color(0x0AFFFFFF)],
                  ),
                  border: Border.all(color: AtlasColors.lineSoft),
                ),
                child: Icon(
                  Icons.chat_bubble_outline_rounded,
                  size: 16,
                  color: current ? AtlasColors.ink : AtlasColors.textSoft,
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      item.title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: AtlasText.body.copyWith(
                        fontSize: 14,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      '${relativeDay(item.updatedAt)} · ${timeHm(item.updatedAt)} · ${item.messageCount}',
                      style: AtlasText.monoSmall.copyWith(
                        color: AtlasColors.faint,
                        letterSpacing: 1.0,
                      ),
                    ),
                  ],
                ),
              ),
              IconButton(
                onPressed: onDelete,
                tooltip: 'Удалить чат',
                icon: const Icon(
                  Icons.delete_outline_rounded,
                  size: 18,
                  color: AtlasColors.faint,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Показать историю. Возвращает выбранный чат или null.
Future<ConversationSummary?> showHistorySheet(
  BuildContext context, {
  required AtlasApi api,
  String? currentId,
  ValueChanged<String>? onDeleted,
}) {
  return showModalBottomSheet<ConversationSummary>(
    context: context,
    isScrollControlled: true,
    backgroundColor: Colors.transparent,
    barrierColor: const Color(0xB3000000),
    builder: (_) => HistorySheet(
      api: api,
      currentId: currentId,
      onDeleted: onDeleted,
    ),
  );
}
