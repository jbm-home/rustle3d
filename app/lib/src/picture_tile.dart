// A choice shown as a picture with its name: the Body panel's hairstyles
// and faces, the fabrics.

import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import 'design/tokens.dart';

/// A hairstyle, a face or a fabric to pick: its picture ([placeholder]
/// until it is drawn) and its name, ringed when chosen.
class PictureTile extends StatelessWidget {
  const PictureTile({
    super.key,
    required this.name,
    required this.picture,
    required this.chosen,
    required this.onTap,
    this.side = 80,
    this.nameLines = 1,
    this.placeholder = const _Face(),
  });

  final String name;
  final Uint8List? picture;
  final bool chosen;

  /// `null` greys it out (the dress form has no hair).
  final VoidCallback? onTap;

  /// Side of the picture (logical pixels).
  final double side;
  final int nameLines;
  final Widget placeholder;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final radius = BorderRadius.circular(kRadius);
    final picture = this.picture;
    return Opacity(
      opacity: onTap == null ? 0.45 : 1,
      child: InkWell(
        onTap: onTap,
        borderRadius: radius,
        child: SizedBox(
          width: side,
          child: Column(
            children: [
              Container(
                width: side,
                height: side,
                clipBehavior: Clip.antiAlias,
                decoration: BoxDecoration(
                  color: p.surfaceMuted,
                  borderRadius: radius,
                  border: Border.all(
                    color: chosen ? p.accent : p.border,
                    width: chosen ? 2.5 : 1,
                  ),
                ),
                child: picture == null
                    ? placeholder
                    : Image.memory(
                        picture,
                        fit: BoxFit.cover,
                        gaplessPlayback: true,
                      ),
              ),
              const SizedBox(height: 4),
              Text(
                name,
                maxLines: nameLines,
                textAlign: TextAlign.center,
                overflow: TextOverflow.ellipsis,
                style: ts(
                  // Two lines: a narrow tile, its longest word whole.
                  fontSize: nameLines > 1 ? 11 : 12,
                  fontWeight: chosen ? FontWeight.w600 : FontWeight.w400,
                  color: chosen ? p.text : p.textMuted,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Face extends StatelessWidget {
  const _Face();

  @override
  Widget build(BuildContext context) => Icon(
    Icons.face_outlined,
    size: 32,
    color: Tokens.of(context).textMuted.withValues(alpha: 0.5),
  );
}
