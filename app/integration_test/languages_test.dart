// Every UI language fits the screens (spec 50): the start screen and the
// editor, with nothing, a piece and an edge selected, show no text cut
// off and no overflow, on a small 1280×720 window.
//
// With `--dart-define=R3D_CAPTURE=<folder>` each screen is also saved as
// a PNG there, for a visual review.

import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/i18n.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

const captureDir = String.fromEnvironment('R3D_CAPTURE');

/// The texts drawn narrower than they need (cut off with an ellipsis or
/// clipped) or with more lines than allowed. The status bar's hint is
/// cut on a small window by design; numbers alone are slider labels not
/// shown.
List<String> cutOff(WidgetTester tester) {
  final found = <String>[];
  bool inStatusBar(RenderObject o) {
    var inside = false;
    if (o.debugCreator case DebugCreator(:final element)) {
      element.visitAncestorElements((e) {
        inside = e.widget.runtimeType.toString() == '_StatusBar';
        return !inside;
      });
    }
    return inside;
  }

  void visit(RenderObject o) {
    if (o is RenderParagraph &&
        o.hasSize &&
        o.size.width > 0 &&
        double.tryParse(o.text.toPlainText()) == null &&
        !inStatusBar(o)) {
      final oneLine = o.maxLines == 1 || !o.softWrap;
      final needed = o.getMaxIntrinsicWidth(double.infinity);
      if ((oneLine && needed > o.size.width + 0.5) || o.didExceedMaxLines) {
        found.add(o.text.toPlainText());
      }
    }
    o.visitChildren(visit);
  }

  for (final view in tester.binding.renderViews) {
    visit(view);
  }
  return found;
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  for (final (code, _) in languages) {
    testWidgets('$code fits the screens', (tester) async {
      tester.view.physicalSize = const Size(1280, 720);
      tester.view.devicePixelRatio = 1;
      final problems = <String>[];
      final onError = FlutterError.onError;
      FlutterError.onError = (d) =>
          problems.add('error: ${d.exceptionAsString()}');

      final dir = Directory.systemTemp.createTempSync('r3d').path;
      final store = ProjectStore(projectsDir: dir, libraryDir: dir);
      LanguageMemory(dir).code = code;
      File('$dir/tour-seen').createSync();
      final l = await L.delegate.load(Locale(code));

      Future<void> frames([int n = 12]) async {
        for (var i = 0; i < n; i++) {
          await tester.pump(const Duration(milliseconds: 40));
        }
      }

      Future<void> check(String screen) async {
        await frames();
        for (final text in cutOff(tester)) {
          problems.add('$screen: cut off: $text');
        }
        if (captureDir.isEmpty) return;
        final root = tester.binding.renderViews.first;
        await tester.runAsync(() async {
          // ignore: invalid_use_of_protected_member
          final layer = root.debugLayer! as OffsetLayer;
          final image = await layer.toImage(Offset.zero & root.size);
          final png = await image.toByteData(format: ui.ImageByteFormat.png);
          File('$captureDir/$code-$screen.png')
            ..createSync(recursive: true)
            ..writeAsBytesSync(png!.buffer.asUint8List());
        });
      }

      // The start screen.
      await tester.pumpWidget(Rustle3dApp(store: store));
      await check('start');

      // Opens what [target] opens, checks it, does [inside] there if given,
      // then closes it.
      Future<void> open(
        String screen,
        Finder target, {
        Future<void> Function()? inside,
      }) async {
        // The one on screen (the start screen stays below the editor).
        // (once what was open before has gone: wait for it).
        final shown = target.hitTestable();
        for (var i = 0; i < 25 && shown.evaluate().isEmpty; i++) {
          await frames(1);
        }
        if (shown.evaluate().isEmpty) {
          problems.add('$screen: not found');
          return;
        }
        await tester.tap(shown.first);
        // Some windows read files off the UI thread before they show.
        for (var i = 0; i < 10; i++) {
          await tester.runAsync(
            () => Future<void>.delayed(const Duration(milliseconds: 100)),
          );
          await tester.pump(const Duration(milliseconds: 40));
        }
        await check(screen);
        await inside?.call();
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await frames(6);
      }

      await open('new-project', find.text(l.templateTShirt));

      // The editor on a T-shirt: nothing, a piece, then an edge selected.
      final engine = Engine.open(
        path: await store.create(
          name: 'T',
          body: store.standardBody(),
          template: 't_shirt',
          pieceNames: pieceNames(l),
        ),
      );
      await tester.pumpWidget(const SizedBox());
      await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
      for (var i = 0; i < 400; i++) {
        await frames(1);
        if (find.byType(ModalBarrier).evaluate().isEmpty) break;
      }
      await check('editor');

      // Every tab of the right panel, on what is picked.
      Future<void> tabs(String screen, List<String> ids) async {
        for (final id in ids) {
          final tab = find.byKey(ValueKey('tab_$id'));
          if (tab.evaluate().isEmpty) {
            problems.add('$screen: no tab $id');
            continue;
          }
          await tester.tap(tab);
          await check('$screen-$id');
        }
      }

      await tabs('project', ['variables', 'drape', 'sizes']);
      final line = find.byKey(const ValueKey('garmentLine:garment:1'));
      await tester.tap(line);
      await frames(3);
      await tabs('garment', ['look', 'buying', 'fabric']);
      await tester.tap(find.byKey(const ValueKey('bodyLine')));
      await frames(3);
      await tabs('body', ['measures', 'look', 'size']);
      await tester.tap(line);
      await frames(3);

      // Clicks on the board, at pattern points (mm).
      final board = tester.getRect(
        find.byWidgetPredicate(
          (w) => w is RustView && w.kind == ViewKind.board,
        ),
      );
      final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
      Future<void> click(double x, double y) async {
        for (var view = 0; view < 8; view++) {
          final px = engine.toView(view: view, xMm: x, yMm: y);
          if (px == null) continue;
          final p = board.topLeft + Offset(px[0], px[1]) / ratio;
          if (!board.contains(p)) continue;
          await tester.tapAt(p);
          await frames(3);
          return;
        }
      }

      final panels =
          jsonDecode(engine.run(stepJson: '{"type":"panel.list"}')) as List;
      final front = panels.first as Map;

      double at(Object? v, int i) => switch (v) {
        List v => (v[i] as num).toDouble(),
        Map v => (v[i == 0 ? 'x' : 'y'] as num).toDouble(),
        _ => 0,
      };
      final box = front['bbox'] as Map;
      final (min, max) = (box['min'], box['max']);
      final midX = (at(min, 0) + at(max, 0)) / 2;
      await click(midX, (at(min, 1) + at(max, 1)) / 2);
      expect(engine.selection(), isNotEmpty);
      await check('piece');
      await tabs('piece', ['fabric', 'placement', 'piece']);

      // The hem: the bottom of the piece, whichever way the board's y runs.
      await click(midX, at(min, 1) + 1);
      if (engine.selectedEdge() == null) await click(midX, at(max, 1) - 1);
      expect(engine.selectedEdge(), isNotNull);
      await check('edge');

      // The top bar's windows and menus, then the production windows
      // (not the tech pack: it asks for a file first, in the system's window).
      await open('versions', find.byKey(const ValueKey('versionsButton')));
      await open('learn', find.text(l.learn));
      // The Learn panel stays on Escape: its own button closes it.
      // (the rightmost close button: the panel slides in from the right).
      final closes = find.byIcon(Icons.close_rounded).hitTestable();
      await tester.tapAt(
        closes
            .evaluate()
            .map((e) => tester.getCenter(find.byWidget(e.widget)))
            .reduce((a, b) => a.dx > b.dx ? a : b),
      );
      await frames(6);
      await open('library', find.byKey(const ValueKey('libraryButton')));
      await open('export-menu', find.text(l.export));
      for (final (screen, label) in [
        ('marker', l.exportMarker),
        ('projector', l.exportProjector),
        ('model', l.exportModel),
        ('game', l.exportGame),
      ]) {
        await tester.tap(find.text(l.export).first);
        await frames(6);
        await open(
          screen,
          find.text(label),
          inside: screen != 'model'
              ? null
              : () async {
                  // In USD, the garment can be exported moving.
                  await tester.tap(find.text('USD'));
                  await frames(6);
                  await tester.tap(find.byKey(const ValueKey('modelMotion')));
                  await frames();
                  await tester.tap(find.text(l.motionWalk).last);
                  await check('model-moving');
                  if (find.text(l.modelMovementHint).evaluate().isEmpty) {
                    problems.add('model-moving: not shown');
                  }
                },
        );
      }

      FlutterError.onError = onError;
      await tester.pumpWidget(const SizedBox());
      tester.view.reset();
      expect(problems, isEmpty, reason: problems.join('\n'));
    });
  }
}
