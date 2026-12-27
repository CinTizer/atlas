import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

/// Палитра Atlas: глубокая ночь, неоновый циан, фиолет и маджента.
abstract final class AtlasColors {
  static const bg = Color(0xFF04060B);
  static const bgSoft = Color(0xFF070D16);
  static const surface = Color(0xFF0A1220);
  static const surfaceHigh = Color(0xFF101C2C);

  static const cyan = Color(0xFF3EF2FF);
  static const cyanSoft = Color(0xFF9BF8FF);
  static const violet = Color(0xFF8C5CFF);
  static const violetSoft = Color(0xFFC0AEFF);
  static const magenta = Color(0xFFFF4D96);
  static const mint = Color(0xFF5CFFC8);

  static const text = Color(0xFFEAF7FF);
  static const textSoft = Color(0xFFC2D5E4);
  static const muted = Color(0xFF7C93A8);
  static const faint = Color(0xFF4A5F72);
  static const ink = Color(0xFF03121A);

  static const line = Color(0x1FFFFFFF);
  static const lineSoft = Color(0x12FFFFFF);

  static const danger = Color(0xFFFF5C7A);
  static const warn = Color(0xFFFFC65C);
  static const ok = Color(0xFF5CFFC8);

  static const userGradient = LinearGradient(
    begin: Alignment.topLeft,
    end: Alignment.bottomRight,
    colors: [Color(0xFF54F2FF), Color(0xFF7C8CFF), Color(0xFFA45CFF)],
    stops: [0.0, 0.55, 1.0],
  );

  static const brandGradient = LinearGradient(
    begin: Alignment.centerLeft,
    end: Alignment.centerRight,
    colors: [cyan, violetSoft, magenta],
  );

  static const sendGradient = LinearGradient(
    begin: Alignment.topLeft,
    end: Alignment.bottomRight,
    colors: [Color(0xFF44F0FF), Color(0xFF8C6BFF)],
  );
}

abstract final class AtlasText {
  static const wordmark = TextStyle(
    fontFamily: 'Unbounded',
    fontSize: 22,
    fontWeight: FontWeight.w700,
    letterSpacing: 7,
    height: 1.1,
    color: AtlasColors.text,
  );

  static const display = TextStyle(
    fontFamily: 'Manrope',
    fontSize: 26,
    fontWeight: FontWeight.w700,
    height: 1.18,
    letterSpacing: -0.4,
    color: AtlasColors.text,
  );

  static const title = TextStyle(
    fontFamily: 'Manrope',
    fontSize: 19,
    fontWeight: FontWeight.w700,
    height: 1.25,
    color: AtlasColors.text,
  );

  static const body = TextStyle(
    fontFamily: 'Manrope',
    fontSize: 15.5,
    fontWeight: FontWeight.w500,
    height: 1.5,
    color: AtlasColors.text,
  );

  static const bodySoft = TextStyle(
    fontFamily: 'Manrope',
    fontSize: 14,
    fontWeight: FontWeight.w500,
    height: 1.55,
    color: AtlasColors.textSoft,
  );

  static const mono = TextStyle(
    fontFamily: 'JetBrainsMono',
    fontSize: 10,
    fontWeight: FontWeight.w400,
    letterSpacing: 1.7,
    height: 1.5,
    color: AtlasColors.muted,
  );

  static const monoSmall = TextStyle(
    fontFamily: 'JetBrainsMono',
    fontSize: 8.5,
    fontWeight: FontWeight.w400,
    letterSpacing: 1.4,
    height: 1.4,
    color: AtlasColors.faint,
  );

  static const monoStrong = TextStyle(
    fontFamily: 'JetBrainsMono',
    fontSize: 10.5,
    fontWeight: FontWeight.w600,
    letterSpacing: 1.8,
    height: 1.4,
    color: AtlasColors.cyanSoft,
  );

  static const label = TextStyle(
    fontFamily: 'JetBrainsMono',
    fontSize: 9.5,
    fontWeight: FontWeight.w600,
    letterSpacing: 2.2,
    color: AtlasColors.muted,
  );
}

ThemeData atlasTheme() {
  const scheme = ColorScheme.dark(
    primary: AtlasColors.cyan,
    secondary: AtlasColors.violet,
    surface: AtlasColors.surface,
    error: AtlasColors.danger,
    onPrimary: AtlasColors.ink,
    onSurface: AtlasColors.text,
  );

  return ThemeData(
    useMaterial3: true,
    colorScheme: scheme,
    scaffoldBackgroundColor: AtlasColors.bg,
    canvasColor: AtlasColors.bg,
    splashFactory: InkSparkle.splashFactory,
    fontFamily: 'Manrope',
    textSelectionTheme: const TextSelectionThemeData(
      cursorColor: AtlasColors.cyan,
      selectionColor: Color(0x553EF2FF),
      selectionHandleColor: AtlasColors.cyan,
    ),
    snackBarTheme: SnackBarThemeData(
      backgroundColor: AtlasColors.surfaceHigh,
      contentTextStyle: AtlasText.bodySoft,
      behavior: SnackBarBehavior.floating,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
    ),
    dialogTheme: DialogThemeData(
      backgroundColor: AtlasColors.surface,
      surfaceTintColor: Colors.transparent,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(26),
        side: const BorderSide(color: AtlasColors.line),
      ),
      titleTextStyle: AtlasText.title,
      contentTextStyle: AtlasText.bodySoft,
    ),
  );
}

void applySystemChrome() {
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);
  SystemChrome.setPreferredOrientations(const [
    DeviceOrientation.portraitUp,
    DeviceOrientation.portraitDown,
  ]);
  SystemChrome.setSystemUIOverlayStyle(
    const SystemUiOverlayStyle(
      statusBarColor: Colors.transparent,
      statusBarIconBrightness: Brightness.light,
      statusBarBrightness: Brightness.dark,
      systemNavigationBarColor: Colors.transparent,
      systemNavigationBarDividerColor: Colors.transparent,
      systemNavigationBarIconBrightness: Brightness.light,
      systemNavigationBarContrastEnforced: false,
    ),
  );
}
