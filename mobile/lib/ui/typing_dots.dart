import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../theme.dart';

class TypingDots extends StatefulWidget {
  const TypingDots({super.key, this.color = AtlasColors.cyan});

  final Color color;

  @override
  State<TypingDots> createState() => _TypingDotsState();
}

class _TypingDotsState extends State<TypingDots>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1300),
  )..repeat();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      builder: (_, __) {
        return Row(
          mainAxisSize: MainAxisSize.min,
          children: List.generate(3, (index) {
            final phase = (_controller.value - index * 0.16) % 1.0;
            final wave = (math.sin(phase * math.pi * 2) + 1) / 2;
            return Padding(
              padding: EdgeInsets.only(right: index == 2 ? 0 : 5),
              child: Transform.translate(
                offset: Offset(0, -2.2 * wave),
                child: Container(
                  width: 6,
                  height: 6,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: widget.color.withValues(alpha: 0.45 + 0.55 * wave),
                    boxShadow: [
                      BoxShadow(
                        color: widget.color.withValues(alpha: 0.5 * wave),
                        blurRadius: 8,
                        spreadRadius: 1,
                      ),
                    ],
                  ),
                ),
              ),
            );
          }),
        );
      },
    );
  }
}

class StreamingCaret extends StatefulWidget {
  const StreamingCaret({super.key});

  @override
  State<StreamingCaret> createState() => _StreamingCaretState();
}

class _StreamingCaretState extends State<StreamingCaret>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 900),
  )..repeat(reverse: true);

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      builder: (_, __) => Container(
        width: 2.4,
        height: 15,
        margin: const EdgeInsets.only(left: 3, bottom: 1),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(2),
          gradient: const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [AtlasColors.cyan, AtlasColors.violet],
          ),
          boxShadow: [
            BoxShadow(
              color: AtlasColors.cyan
                  .withValues(alpha: 0.25 + 0.45 * _controller.value),
              blurRadius: 7,
            ),
          ],
        ),
      ),
    );
  }
}
