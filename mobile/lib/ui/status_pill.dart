import 'package:flutter/material.dart';

import '../theme.dart';

class StatusPill extends StatefulWidget {
  const StatusPill({
    super.key,
    required this.label,
    required this.color,
    this.pulsing = true,
  });

  final String label;
  final Color color;
  final bool pulsing;

  @override
  State<StatusPill> createState() => _StatusPillState();
}

class _StatusPillState extends State<StatusPill>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 2200),
  )..repeat();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 7),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(30),
        color: widget.color.withValues(alpha: 0.07),
        border: Border.all(color: widget.color.withValues(alpha: 0.24)),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          AnimatedBuilder(
            animation: _controller,
            builder: (_, __) {
              final wave = widget.pulsing
                  ? 0.5 + 0.5 * Curves.easeInOut.transform(_controller.value)
                  : 1.0;
              return Container(
                width: 7,
                height: 7,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: widget.color,
                  boxShadow: [
                    BoxShadow(
                      color: widget.color.withValues(alpha: 0.35 + 0.4 * wave),
                      blurRadius: 6 + 6 * wave,
                      spreadRadius: 0.5,
                    ),
                  ],
                ),
              );
            },
          ),
          const SizedBox(width: 9),
          Text(
            widget.label.toUpperCase(),
            style: AtlasText.mono.copyWith(
              fontSize: 9,
              color: widget.color,
              letterSpacing: 1.5,
              fontWeight: FontWeight.w600,
            ),
          ),
        ],
      ),
    );
  }
}
