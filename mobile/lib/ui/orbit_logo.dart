import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../theme.dart';

/// Орбитальный знак Atlas: кольца, дуги и светящаяся буква A.
class OrbitLogo extends StatefulWidget {
  const OrbitLogo({
    super.key,
    this.size = 170,
    this.animate = true,
    this.showLetter = true,
  });

  final double size;
  final bool animate;
  final bool showLetter;

  @override
  State<OrbitLogo> createState() => _OrbitLogoState();
}

class _OrbitLogoState extends State<OrbitLogo>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 18),
  );

  @override
  void initState() {
    super.initState();
    if (widget.animate) _controller.repeat();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final size = widget.size;
    return SizedBox(
      width: size,
      height: size,
      child: Stack(
        alignment: Alignment.center,
        children: [
          AnimatedBuilder(
            animation: _controller,
            builder: (_, __) => CustomPaint(
              size: Size.square(size),
              painter: _OrbitPainter(_controller.value),
            ),
          ),
          if (widget.showLetter)
            ShaderMask(
              blendMode: BlendMode.srcIn,
              shaderCallback: (bounds) => const LinearGradient(
                begin: Alignment.topLeft,
                end: Alignment.bottomRight,
                colors: [
                  Color(0xFFEAFCFF),
                  AtlasColors.cyanSoft,
                  AtlasColors.violetSoft,
                ],
                stops: [0.0, 0.45, 1.0],
              ).createShader(bounds),
              child: Text(
                'A',
                style: TextStyle(
                  fontFamily: 'Unbounded',
                  fontSize: size * 0.34,
                  fontWeight: FontWeight.w700,
                  height: 1.0,
                  shadows: [
                    Shadow(
                      color: AtlasColors.cyan.withValues(alpha: 0.8),
                      blurRadius: 26,
                    ),
                  ],
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _OrbitPainter extends CustomPainter {
  _OrbitPainter(this.t);

  final double t;

  @override
  void paint(Canvas canvas, Size size) {
    final center = size.center(Offset.zero);
    final s = size.width;
    final angle = t * math.pi * 2;
    final radius = s * 0.43;

    canvas.drawCircle(
      center,
      radius,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 0.9
        ..color = Colors.white.withValues(alpha: 0.10),
    );
    canvas.drawCircle(
      center,
      radius * 0.66,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 0.8
        ..color = Colors.white.withValues(alpha: 0.05),
    );

    final tick = Paint()
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 1.1
      ..color = AtlasColors.cyan.withValues(alpha: 0.30);
    for (var i = 0; i < 48; i++) {
      final a = i / 48 * math.pi * 2;
      final long = i % 4 == 0;
      final inner = radius + 4;
      final outer = radius + (long ? 10 : 6.5);
      canvas.drawLine(
        center + Offset(math.cos(a) * inner, math.sin(a) * inner),
        center + Offset(math.cos(a) * outer, math.sin(a) * outer),
        tick,
      );
    }

    final arcs = <(Color, double, double)>[
      (AtlasColors.cyan, angle, 1.15),
      (AtlasColors.violet, angle + math.pi * 2 / 3, 0.85),
      (AtlasColors.magenta, angle + math.pi * 4 / 3, 0.55),
    ];
    for (final (color, start, sweep) in arcs) {
      canvas.drawArc(
        Rect.fromCircle(center: center, radius: radius),
        start,
        sweep,
        false,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.2
          ..strokeCap = StrokeCap.round
          ..color = color.withValues(alpha: 0.9)
          ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 1.4),
      );
    }

    final tilt = -0.42 + math.sin(angle) * 0.05;
    canvas.save();
    canvas.translate(center.dx, center.dy);
    canvas.rotate(tilt);
    canvas.scale(1, 0.38);
    canvas.drawCircle(
      Offset.zero,
      radius * 0.92,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.4
        ..color = AtlasColors.violet.withValues(alpha: 0.45),
    );
    canvas.restore();

    final theta = angle * 1.35;
    final ex = math.cos(theta) * radius * 0.92;
    final ey = math.sin(theta) * radius * 0.92 * 0.38;
    final node = center +
        Offset(
          ex * math.cos(tilt) - ey * math.sin(tilt),
          ex * math.sin(tilt) + ey * math.cos(tilt),
        );
    canvas.drawCircle(
      node,
      7,
      Paint()
        ..color = AtlasColors.magenta.withValues(alpha: 0.28)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 5),
    );
    canvas.drawCircle(
      node,
      2.4,
      Paint()..color = const Color(0xFFFFD9E8),
    );

    canvas.drawCircle(
      center,
      s * 0.30,
      Paint()
        ..shader = RadialGradient(
          colors: [
            AtlasColors.cyan.withValues(alpha: 0.16),
            AtlasColors.violet.withValues(alpha: 0.05),
            Colors.transparent,
          ],
          stops: const [0.0, 0.5, 1.0],
        ).createShader(Rect.fromCircle(center: center, radius: s * 0.30)),
    );
  }

  @override
  bool shouldRepaint(_OrbitPainter oldDelegate) => oldDelegate.t != t;
}
