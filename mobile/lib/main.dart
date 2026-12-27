import 'package:flutter/material.dart';

import 'core/config.dart';
import 'tv_control.dart';
import 'theme.dart';
import 'ui/chat_screen.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  applySystemChrome();
  final config = await Config.load();
  // Серввер для команд с телефона (Android TV упрощённый режим).
  startTvControlServer((cmd) {
    debugPrint('TV control command: $cmd');
  });
  runApp(AtlasApp(config: config));
}

class AtlasApp extends StatelessWidget {
  const AtlasApp({super.key, required this.config});

  final Config config;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Atlas',
      debugShowCheckedModeBanner: false,
      theme: atlasTheme(),
      home: ChatScreen(config: config),
      builder: (context, child) {
        final media = MediaQuery.of(context);
        return MediaQuery(
          data: media.copyWith(
            textScaler: media.textScaler.clamp(maxScaleFactor: 1.25),
          ),
          child: child ?? const SizedBox.shrink(),
        );
      },
    );
  }
}
