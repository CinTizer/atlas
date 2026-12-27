import 'package:flutter/material.dart';

import '../theme.dart';

class GlassPanel extends StatelessWidget {
  const GlassPanel({
    super.key,
    required this.child,
    this.radius = 24,
    this.padding = const EdgeInsets.all(18),
    this.borderColor,
    this.highlight = false,
    this.glow = false,
  });

  final Widget child;
  final double radius;
  final EdgeInsetsGeometry padding;
  final Color? borderColor;
  final bool highlight;
  final bool glow;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: padding,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(radius),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: highlight
              ? const [Color(0x1A3EF2FF), Color(0x0A8C5CFF)]
              : const [Color(0x12FFFFFF), Color(0x05FFFFFF)],
        ),
        border: Border.all(
          color: borderColor ??
              (highlight
                  ? AtlasColors.cyan.withValues(alpha: 0.30)
                  : AtlasColors.lineSoft),
          width: 1,
        ),
        boxShadow: glow
            ? [
                BoxShadow(
                  color: AtlasColors.cyan.withValues(alpha: 0.10),
                  blurRadius: 34,
                  spreadRadius: -8,
                ),
                BoxShadow(
                  color: AtlasColors.violet.withValues(alpha: 0.10),
                  blurRadius: 46,
                  spreadRadius: -12,
                ),
              ]
            : null,
      ),
      child: child,
    );
  }
}

class GlassIconButton extends StatelessWidget {
  const GlassIconButton({
    super.key,
    required this.icon,
    required this.label,
    this.onTap,
    this.size = 44,
    this.accent,
    this.active = false,
  });

  final IconData icon;
  final String label;
  final VoidCallback? onTap;
  final double size;
  final Color? accent;
  final bool active;

  @override
  Widget build(BuildContext context) {
    final color = accent ?? (active ? AtlasColors.cyan : AtlasColors.textSoft);
    return Semantics(
      button: true,
      label: label,
      child: Tooltip(
        message: label,
        child: SizedBox(
          width: size,
          height: size,
          child: Material(
            color: Colors.transparent,
            child: InkWell(
              onTap: onTap,
              borderRadius: BorderRadius.circular(size * 0.34),
              child: Ink(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(size * 0.34),
                  color: active
                      ? AtlasColors.cyan.withValues(alpha: 0.12)
                      : Colors.white.withValues(alpha: 0.045),
                  border: Border.all(
                    color: active
                        ? AtlasColors.cyan.withValues(alpha: 0.45)
                        : AtlasColors.lineSoft,
                  ),
                ),
                child: Icon(icon, size: size * 0.46, color: color),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class GradientButton extends StatelessWidget {
  const GradientButton({
    super.key,
    required this.label,
    this.onTap,
    this.icon,
    this.height = 54,
    this.loading = false,
    this.gradient = AtlasColors.sendGradient,
  });

  final String label;
  final VoidCallback? onTap;
  final IconData? icon;
  final double height;
  final bool loading;
  final Gradient gradient;

  @override
  Widget build(BuildContext context) {
    final enabled = onTap != null && !loading;
    return AnimatedOpacity(
      duration: const Duration(milliseconds: 180),
      opacity: enabled ? 1 : 0.45,
      child: Container(
        height: height,
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(18),
          boxShadow: enabled
              ? [
                  BoxShadow(
                    color: AtlasColors.cyan.withValues(alpha: 0.22),
                    blurRadius: 26,
                    spreadRadius: -6,
                    offset: const Offset(0, 8),
                  ),
                ]
              : null,
        ),
        child: Material(
          color: Colors.transparent,
          child: InkWell(
            onTap: enabled ? onTap : null,
            borderRadius: BorderRadius.circular(18),
            child: Ink(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(18),
                gradient: gradient,
              ),
              child: Center(
                child: loading
                    ? const SizedBox(
                        width: 22,
                        height: 22,
                        child: CircularProgressIndicator(
                          strokeWidth: 2,
                          color: AtlasColors.ink,
                        ),
                      )
                    : Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (icon != null) ...[
                            Icon(icon, size: 19, color: AtlasColors.ink),
                            const SizedBox(width: 9),
                          ],
                          Text(
                            label,
                            style: const TextStyle(
                              fontFamily: 'JetBrainsMono',
                              fontSize: 11.5,
                              fontWeight: FontWeight.w700,
                              letterSpacing: 2.0,
                              color: AtlasColors.ink,
                            ),
                          ),
                        ],
                      ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class OutlineButton extends StatelessWidget {
  const OutlineButton({
    super.key,
    required this.label,
    this.onTap,
    this.icon,
    this.height = 52,
    this.color = AtlasColors.cyan,
    this.loading = false,
  });

  final String label;
  final VoidCallback? onTap;
  final IconData? icon;
  final double height;
  final Color color;
  final bool loading;

  @override
  Widget build(BuildContext context) {
    final enabled = onTap != null && !loading;
    return AnimatedOpacity(
      duration: const Duration(milliseconds: 180),
      opacity: enabled ? 1 : 0.5,
      child: SizedBox(
        height: height,
        child: Material(
          color: Colors.transparent,
          child: InkWell(
            onTap: enabled ? onTap : null,
            borderRadius: BorderRadius.circular(16),
            child: Ink(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(16),
                color: color.withValues(alpha: 0.06),
                border: Border.all(color: color.withValues(alpha: 0.34)),
              ),
              child: Center(
                child: loading
                    ? SizedBox(
                        width: 20,
                        height: 20,
                        child: CircularProgressIndicator(
                          strokeWidth: 2,
                          color: color,
                        ),
                      )
                    : Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (icon != null) ...[
                            Icon(icon, size: 18, color: color),
                            const SizedBox(width: 8),
                          ],
                          Text(
                            label,
                            style: TextStyle(
                              fontFamily: 'JetBrainsMono',
                              fontSize: 10.5,
                              fontWeight: FontWeight.w600,
                              letterSpacing: 1.8,
                              color: color,
                            ),
                          ),
                        ],
                      ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
