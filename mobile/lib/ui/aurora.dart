import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../theme.dart';

/// Живой фон: глубокий градиент, плавающие неоновые пятна, сетка и пылинки.
class AuroraBackground extends StatefulWidget {
  const AuroraBackground({super.key, required this.child});

  final Widget child;

  @override
  State<AuroraBackground> createState() => _AuroraBackgroundState();
}

class _AuroraBackgroundState extends State<AuroraBackground>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 42),
  )..repeat();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Stack(
      children: [
        Positioned.fill(
          child: RepaintBoundary(
            child: AnimatedBuilder(
              animation: _controller,
              builder: (_, __) => CustomPaint(
                painter: _AuroraPainter(_controller.value),
              ),
            ),
          ),
        ),
        Positioned.fill(child: widget.child),
      ],
    );
  }
}

class _AuroraPainter extends CustomPainter {
  _AuroraPainter(this.t);

  final double t;

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width;
    final h = size.height;
    final rect = Offset.zero & size;
    final angle = t * math.pi * 2;

    canvas.drawRect(
      rect,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color(0xFF07111C),
            Color(0xFF04070D),
            Color(0xFF020307),
          ],
          stops: [0.0, 0.55, 1.0],
        ).createShader(rect),
    );

    void glow(Offset center, double radius, Color color, double alpha) {
      final paint = Paint()
        ..shader = RadialGradient(
          colors: [
            color.withValues(alpha: alpha),
            color.withValues(alpha: alpha * 0.45),
            color.withValues(alpha: 0),
          ],
          stops: const [0.0, 0.45, 1.0],
        ).createShader(Rect.fromCircle(center: center, radius: radius))
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 42);
      canvas.drawCircle(center, radius, paint);
    }

    glow(
      Offset(
        w * (0.16 + 0.09 * math.sin(angle)),
        h * (0.18 + 0.05 * math.cos(angle * 1.3)),
      ),
      w * 0.72,
      AtlasColors.violet,
      0.26,
    );
    glow(
      Offset(
        w * (0.92 + 0.07 * math.cos(angle * 0.8 + 1)),
        h * (0.26 + 0.06 * math.sin(angle * 1.1)),
      ),
      w * 0.58,
      AtlasColors.cyan,
      0.16,
    );
    glow(
      Offset(
        w * (0.72 + 0.12 * math.sin(angle * 0.7 + 2)),
        h * (0.86 + 0.04 * math.cos(angle)),
      ),
      w * 0.68,
      AtlasColors.magenta,
      0.11,
    );

    const step = 46.0;
    final grid = Paint()
      ..color = const Color(0x0AFFFFFF)
      ..strokeWidth = 0.6;
    for (double x = step; x < w; x += step) {
      canvas.drawLine(Offset(x, 0), Offset(x, h), grid);
    }
    for (double y = step; y < h; y += step) {
      canvas.drawLine(Offset(0, y), Offset(w, y), grid);
    }

    final cross = Paint()
      ..color = const Color(0x14FFFFFF)
      ..strokeWidth = 0.8;
    for (double x = step * 2; x < w; x += step * 2) {
      for (double y = step * 2; y < h; y += step * 2) {
        canvas.drawLine(Offset(x - 3, y), Offset(x + 3, y), cross);
        canvas.drawLine(Offset(x, y - 3), Offset(x, y + 3), cross);
      }
    }

    for (var i = 0; i < 44; i++) {
      final rx = _fract(math.sin(i * 12.9898) * 43758.5453);
      final ry = _fract(math.sin(i * 78.233) * 12345.6789);
      final twinkle = 0.5 + 0.5 * math.sin(angle * (1.2 + rx) + i);
      final r = 0.6 + rx * 1.1;
      canvas.drawCircle(
        Offset(rx * w, ry * h),
        r,
        Paint()..color = Colors.white.withValues(alpha: 0.03 + 0.10 * twinkle),
      );
    }

    canvas.drawRect(
      rect,
      Paint()
        ..shader = RadialGradient(
          radius: 0.9,
          colors: [
            Colors.transparent,
            const Color(0xFF020307).withValues(alpha: 0.55),
            const Color(0xFF020307).withValues(alpha: 0.92),
          ],
          stops: const [0.45, 0.82, 1.0],
        ).createShader(
          Rect.fromCircle(center: Offset(w / 2, h * 0.42), radius: w),
        ),
    );
  }

  double _fract(double value) => value - value.floorToDouble();

  @override
  bool shouldRepaint(_AuroraPainter oldDelegate) => oldDelegate.t != t;
}
