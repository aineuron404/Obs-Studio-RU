// SPDX-License-Identifier: GPL-2.0-or-later
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

const _channel = MethodChannel('org.obsandroid.port/studio');

Future<void> showMobilePlugins(
  BuildContext context,
  List<String> scenes,
  List<String> audio,
) async {
  final state =
      await _channel.invokeMapMethod<String, dynamic>('mobilePluginState') ??
      {};
  if (!context.mounted) return;
  await showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    backgroundColor: const Color(0xff101825),
    builder: (context) => FractionallySizedBox(
      heightFactor: .91,
      child: Theme(
        data: ThemeData.dark(useMaterial3: true),
        child: _Controls(state: state, scenes: scenes, audio: audio),
      ),
    ),
  );
}

class _Controls extends StatefulWidget {
  const _Controls({
    required this.state,
    required this.scenes,
    required this.audio,
  });
  final Map<String, dynamic> state;
  final List<String> scenes, audio;
  @override
  State<_Controls> createState() => _ControlsState();
}

class _ControlsState extends State<_Controls> {
  late final values = Map<String, dynamic>.from(widget.state)
    ..remove('devices')
    ..remove('connected');
  late final devices = {
    for (final d in widget.state['devices'] as List)
      d['key'] as String: d['label'] as String,
  };
  String get mode => values['mode'] ?? 'off';
  bool busy = false;
  String error = '';
  Widget choice(
    String key,
    String label,
    List<String> items, {
    Map<String, String>? names,
  }) {
    final options = items.toSet();
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: DropdownButtonFormField<String>(
        key: ValueKey(key),
        isExpanded: true,
        initialValue: options.contains(values[key]) ? values[key] : null,
        decoration: InputDecoration(
          labelText: label,
          border: const OutlineInputBorder(),
        ),
        items: [
          for (final item in options)
            DropdownMenuItem(
              value: item,
              child: Text(
                names?[item] ?? item,
                overflow: TextOverflow.ellipsis,
              ),
            ),
        ],
        onChanged: (s) => setState(() => values[key] = s),
      ),
    );
  }

  Widget toggle(String key, String title, String detail) => SwitchListTile(
    contentPadding: EdgeInsets.zero,
    title: Text(title),
    subtitle: Text(detail),
    value: values[key] == true,
    onChanged: (v) => setState(() => values[key] = v),
  );
  Widget number(String key, String label, int initial, int min, int max) =>
      TextFormField(
        key: ValueKey(key),
        decoration: InputDecoration(labelText: label),
        initialValue: '${values[key] ?? initial}',
        keyboardType: TextInputType.number,
        inputFormatters: [FilteringTextInputFormatter.digitsOnly],
        onChanged: (s) => values[key] = int.tryParse(s) ?? -1,
      );
  Future<void> apply() async {
    if (busy) return;
    setState(() {
      busy = true;
      error = '';
    });
    try {
      if (mode != 'off' &&
          (!widget.scenes.contains(values['sceneA']) ||
              !widget.scenes.contains(values['sceneB']) ||
              values['sceneA'] == values['sceneB'])) {
        throw 'Выберите две разные сцены.';
      }
      if (mode == 'voice' &&
          (!widget.audio.contains(values['inputA']) ||
              !widget.audio.contains(values['inputB']) ||
              values['inputA'] == values['inputB'])) {
        throw 'Выберите два разных аудиоканала.';
      }
      if (mode == 'midi') {
        int a = values['keyA'] ?? 60, b = values['keyB'] ?? 62;
        if (!devices.containsKey(values['device'])) {
          throw 'Подключите MIDI-устройство и выберите порт.';
        }
        if (a == b || a < 0 || b < 0 || a > 127 || b > 127) {
          throw 'Укажите два разных числа от 0 до 127.';
        }
      }
      if (mode == 'timer' &&
          ((values['seconds'] ?? 15) < 3 || (values['seconds'] ?? 15) > 3600)) {
        throw 'Укажите от 3 до 3600 секунд.';
      }
      await _channel.invokeMethod('mobilePluginApply', {'config': values});
      if (mounted) Navigator.pop(context);
    } catch (e) {
      if (mounted) {
        setState(() {
          busy = false;
          error = e is PlatformException ? e.message ?? e.code : '$e';
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    const modes = {
      'off': 'Выключено',
      'timer': 'Таймер',
      'voice': 'По уровню голоса',
      'midi': 'MIDI',
    };
    return Padding(
      padding: EdgeInsets.fromLTRB(
        18,
        12,
        18,
        MediaQuery.viewInsetsOf(context).bottom + 12,
      ),
      child: Column(
        children: [
          Row(
            children: [
              const Expanded(
                child: Text(
                  'Плагины и автоматизация',
                  style: TextStyle(fontSize: 19, fontWeight: FontWeight.w600),
                ),
              ),
              IconButton(
                onPressed: () => Navigator.pop(context),
                icon: const Icon(Icons.close),
              ),
            ],
          ),
          Expanded(
            child: ListView(
              children: [
                const Text(
                  'Режиссёр переключает сцену в эфире. Выключается при закрытии студии.',
                ),
                choice(
                  'mode',
                  'Мобильный режиссёр',
                  modes.keys.toList(),
                  names: modes,
                ),
                if (mode != 'off') ...[
                  choice('sceneA', 'Сцена A', widget.scenes),
                  choice('sceneB', 'Сцена B', widget.scenes),
                ],
                if (mode == 'timer')
                  number(
                    'seconds',
                    'Переключать каждые 3–3600 секунд',
                    15,
                    3,
                    3600,
                  ),
                if (mode == 'voice') ...[
                  const Text(
                    'Нужны два активных микрофона. Переключение требует устойчивого голоса и разницы в 5 дБ.',
                  ),
                  choice('inputA', 'Микрофон A', widget.audio),
                  choice('inputB', 'Микрофон B', widget.audio),
                ],
                if (mode == 'midi') ...[
                  if (devices.isEmpty)
                    const Text(
                      'Подключите MIDI-контроллер и откройте панель заново.',
                    ),
                  choice(
                    'device',
                    'MIDI-порт',
                    devices.keys.toList(),
                    names: devices,
                  ),
                  const Text('Нота, программа или контроллер MIDI (0–127).'),
                  Row(
                    children: [
                      Expanded(child: number('keyA', 'A', 60, 0, 127)),
                      const SizedBox(width: 12),
                      Expanded(child: number('keyB', 'B', 62, 0, 127)),
                    ],
                  ),
                ],
                toggle(
                  'alerts',
                  'Тепловые предупреждения',
                  'Предупреждает о росте риска перегрева, не меняя битрейт.',
                ),
                toggle(
                  'reconnect',
                  'Быстрое переподключение SRT и RIST',
                  'Повторно запускает прерванный вывод, когда Android восстанавливает сеть.',
                ),
                const Divider(),
                const ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: Icon(Icons.closed_caption_outlined),
                  title: Text('LocalVocal'),
                  subtitle: Text(
                    'Создайте источник «Текст». В фильтрах микрофона добавьте LocalVocal и выберите этот источник как целевой.',
                  ),
                ),
                const ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: Icon(Icons.tune),
                  title: Text('Шейдер и аудиомонитор'),
                  subtitle: Text(
                    'Добавьте GPU-фильтр шейдера к видеоисточнику или аудиомонитор к звуковому источнику.',
                  ),
                ),
                const ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: Icon(Icons.router_outlined),
                  title: Text('Сеть и макросы'),
                  subtitle: Text(
                    'SRTLA находится в «Инструменты производства» → «Выводы». В Qt откройте «Инструменты» для расширенных макросов и вывода OMT. Нужны модули, включённые в APK.',
                  ),
                ),
              ],
            ),
          ),
          if (error.isNotEmpty)
            Text(error, style: const TextStyle(color: Colors.orangeAccent)),
          SizedBox(
            width: double.infinity,
            child: FilledButton(
              onPressed: busy ? null : apply,
              child: const Text('Применить к этому сеансу'),
            ),
          ),
        ],
      ),
    );
  }
}
