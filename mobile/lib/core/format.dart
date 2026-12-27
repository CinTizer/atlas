String two(int value) => value.toString().padLeft(2, '0');

String timeHm(DateTime time) => '${two(time.hour)}:${two(time.minute)}';

String relativeDay(DateTime time) {
  final now = DateTime.now();
  final today = DateTime(now.year, now.month, now.day);
  final day = DateTime(time.year, time.month, time.day);
  final diff = today.difference(day).inDays;
  if (diff == 0) return 'сегодня';
  if (diff == 1) return 'вчера';
  if (time.year == now.year) return '${two(time.day)}.${two(time.month)}';
  return '${two(time.day)}.${two(time.month)}.${time.year}';
}

String plural(int count, String one, String few, String many) {
  final mod100 = count % 100;
  final mod10 = count % 10;
  if (mod100 >= 11 && mod100 <= 14) return many;
  if (mod10 == 1) return one;
  if (mod10 >= 2 && mod10 <= 4) return few;
  return many;
}

String messagesLabel(int count) =>
    '$count ${plural(count, 'сообщение', 'сообщения', 'сообщений')}';

String durationLabel(int milliseconds) =>
    '${(milliseconds / 1000).toStringAsFixed(1)} с';
