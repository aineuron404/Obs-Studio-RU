// SPDX-License-Identifier: GPL-2.0-or-later
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:obs_flutter_ui/services/obs_bridge.dart';
import 'package:obs_flutter_ui/theme/obs_theme.dart';
import 'package:obs_flutter_ui/widgets/vertical_studio.dart';

class _StudioBridge extends ObsBridge {
  final calls = <Map<String, dynamic>>[];
  final previews = <String?>[];
  @override
  Future<ObsMultistreamState> getMultistream() async =>
      ObsMultistreamState.fromJson({
        'vertical': {
          'program': 'Juego',
          'mainScenes': ['Juego', 'Pausa'],
          'independent': ['[V] Cámara'],
          'sceneChoices': ['[V] Cámara', 'Anterior'],
          'fit': 4,
          'resolved': '[V] Cámara',
          'links': {'Juego': '[V] Cámara', 'Pausa': '__UNLINKED__'},
          'bitrate': 4800,
        },
      });

  @override
  Future<ObsActionResult> multistreamAction(
    Map<String, dynamic> payload,
  ) async {
    calls.add(payload);
    return const ObsActionResult(ok: true);
  }

  @override
  Future<int?> attachStudioPreview({
    int width = 960,
    int height = 540,
    String? verticalScene,
  }) async {
    previews.add(verticalScene);
    return 4;
  }

  @override
  Future<Map<String, dynamic>> sceneSourceAction(
    Map<String, dynamic> payload,
  ) async {
    calls.add(payload);
    return {
      'ok': true,
      'sources': [
        {
          'name': 'Color',
          'id': 1,
          'visible': true,
          'w': 720,
          'h': 1280,
          'srcW': 1920,
          'srcH': 1080,
        },
      ],
      'inputs': ['Color'],
    };
  }
}

void main() {
  late _StudioBridge bridge;
  setUp(() => bridge = _StudioBridge());
  Future<void> panel(WidgetTester tester, {bool editor = false}) async {
    tester.view.physicalSize = const Size(360, 780);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final palette = kObsThemes.first;
    await tester.pumpWidget(
      MaterialApp(
        theme: palette.toMaterialTheme(),
        home: editor
            ? VerticalEditor(
                bridge: bridge,
                palette: palette,
                scene: '[V] Cámara',
              )
            : Scaffold(
                body: VerticalOutputPanel(
                  bridge: bridge,
                  palette: palette,
                  program: 'Juego',
                  scenes: const ['Juego', 'Pausa'],
                  openEditor: (name) async => bridge.previews.add(name),
                ),
              ),
      ),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('Copy Program does not activate or overwrite the output', (
    tester,
  ) async {
    await panel(tester);
    expect(find.text('Vinculada · Cámara'), findsOneWidget);
    expect(find.text('Editar fuentes'), findsOneWidget);
    await tester.tap(find.text('Editar fuentes'));
    await tester.pumpAndSettle();
    expect(bridge.previews, ['[V] Cámara']);
    await tester.tap(find.text('Copiar Programa'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'Presentación');
    await tester.tap(find.text('Crear'));
    await tester.pumpAndSettle();
    expect(bridge.calls.single, {
      'action': 'layout_create',
      'program': true,
      'name': 'Presentación',
    });
  });
  testWidgets('Assign a specific layout to the second horizontal scene', (
    tester,
  ) async {
    await panel(tester);
    await tester.tap(find.text('Vínculos'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Mantener la anterior').hitTestable());
    await tester.pumpAndSettle();
    await tester.tap(find.text('Cámara').last);
    await tester.pumpAndSettle();
    expect(bridge.calls.single, {
      'action': 'layout_link',
      'main': 'Pausa',
      'scene': '[V] Cámara',
    });
  });
  testWidgets('Output framing only patches the chosen mode', (tester) async {
    await panel(tester);
    await tester.tap(find.text('Salida'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Escenas vinculadas').hitTestable());
    await tester.pumpAndSettle();
    await tester.tap(find.text('Programa + fondo borroso').last);
    await tester.pumpAndSettle();
    expect(bridge.calls.single, {'action': 'save_vertical', 'fit': 3});
  });
  testWidgets(
    'Editing a vertical item never targets the horizontal scene with the same item id',
    (tester) async {
      await panel(tester, editor: true);
      expect(bridge.previews, ['[V] Cámara']);
      await tester.tap(find.byTooltip('Ocultar'));
      await tester.pumpAndSettle();
      await tester.tap(find.byTooltip('Reducir'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Recortar'));
      await tester.pumpAndSettle();
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      expect(
        bridge.calls.map((c) => c['action']),
        containsAll(['set_source_visible', 'transform_delta', 'transform_set']),
      );
      for (final call in bridge.calls) {
        expect(call['verticalScene'], '[V] Cámara');
        expect(call.containsKey('scene'), isFalse);
      }
    },
  );
}
