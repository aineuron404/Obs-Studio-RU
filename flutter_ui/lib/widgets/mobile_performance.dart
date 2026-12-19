// SPDX-License-Identifier: GPL-2.0-or-later
import 'dart:async';
import 'package:flutter/material.dart';
import '../services/obs_bridge.dart';
import '../theme/obs_theme.dart';

class MobilePerformanceSheet extends StatefulWidget {
  final ObsBridge bridge;
  final ObsThemePalette palette;
  final bool oneHand;
  final ValueChanged<bool> onLayout;
  const MobilePerformanceSheet({
    super.key,
    required this.bridge,
    required this.palette,
    required this.oneHand,
    required this.onLayout,
  });
  @override
  State<MobilePerformanceSheet> createState() => _MobilePerformanceState();
}

class _MobilePerformanceState extends State<MobilePerformanceSheet>
    with WidgetsBindingObserver {
  static const names = {
    'AUTO': 'Авто',
    'ECO': 'Эко',
    'BALANCED': 'Сбалансированный',
    'PRO': 'Pro',
  };
  late bool oneHand = widget.oneHand;
  Map<String, dynamic> policy = {};
  List<Map<String, dynamic>> rows = [];
  String? error;
  Timer? poll;
  Timer? deadline;
  bool busy = false;
  bool saving = false;
  int generation = 0;
  bool get measuring => deadline != null;
  ObsThemePalette get p => widget.palette;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(refresh());
    poll = Timer.periodic(const Duration(seconds: 2), (_) => refresh());
  }

  static double cost(Map<String, dynamic> r) =>
      ((r['tickMs'] as num? ?? 0) + (r['renderMs'] as num? ?? 0)).toDouble();

  Future<void> refresh() async {
    if (busy || saving) return;
    busy = true;
    final id = generation;
    try {
      final next = await widget.bridge.mobilePolicy();
      if (!mounted || id != generation) return;
      final list = measuring ? await widget.bridge.sourceTimings(true) : null;
      if (!mounted || id != generation) return;
      list?.sort((a, b) => cost(b).compareTo(cost(a)));
      setState(() {
        policy = next;
        if (list != null) rows = list;
        error = null;
      });
    } catch (_) {
      if (mounted && generation == id) {
        setState(() => error = 'Не удалось прочитать локальный движок.');
      }
    } finally {
      busy = false;
    }
  }

  Future<void> save({String? profile, bool? layout}) async {
    if (saving) return;
    generation++;
    setState(() => saving = true);
    try {
      if (layout != null) {
        final value = await widget.bridge.oneHand(layout);
        if (!mounted) return;
        oneHand = value;
        widget.onLayout(value);
      } else {
        final next = await widget.bridge.mobilePolicy(profile);
        if (!mounted) return;
        policy = next;
      }
      error = null;
    } catch (_) {
      error = 'Не удалось сохранить настройку.';
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  Future<void> release() async {
    try {
      await widget.bridge.sourceTimings(false);
    } catch (_) {
      // The native watchdog also shuts sampling down after six seconds.
    }
  }

  void stop() {
    if (!measuring) return;
    generation++;
    deadline?.cancel();
    deadline = null;
    unawaited(release());
  }

  void toggle() {
    if (measuring) {
      setState(stop);
      return;
    }
    setState(() {
      generation++;
      rows = [];
      deadline = Timer(const Duration(seconds: 20), () {
        if (mounted) setState(stop);
      });
    });
    unawaited(refresh());
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed && measuring) setState(stop);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    poll?.cancel();
    stop();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final effective = policy['effective'];
    final forecast = policy['forecast'] as num?;
    final hints = TextStyle(color: p.textMuted, fontSize: 13, height: 1.4);
    final title = TextStyle(
      color: p.text,
      fontSize: 17,
      fontWeight: FontWeight.w700,
    );
    return FractionallySizedBox(
      heightFactor: .9,
      child: SafeArea(
        top: false,
        child: ListView(
          padding: const EdgeInsets.fromLTRB(18, 12, 18, 18),
          children: [
            Row(
              children: [
                Expanded(child: Text('Производительность телефона', style: title)),
                IconButton(
                  tooltip: 'Закрыть',
                  onPressed: () => Navigator.pop(context),
                  icon: Icon(Icons.close, color: p.text),
                ),
              ],
            ),
            if (error != null)
              Text(error!, style: TextStyle(color: p.recAmber)),
            if (policy.isEmpty && error == null)
              const LinearProgressIndicator(),
            if (policy.isNotEmpty) ...[
              Text(
                "${policy['soc']} · ${policy['cores']} ядер · ${((policy['ram'] as num) / 1024).toStringAsFixed(1)} ГБ",
                style: hints,
              ),
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 4,
                children: [
                  for (final item in names.entries)
                    ChoiceChip(
                      label: Text(item.value),
                      selected: policy['selected'] == item.key,
                      onSelected: saving
                          ? null
                          : (_) => save(profile: item.key),
                    ),
                ],
              ),
              const SizedBox(height: 10),
              Text(
                "${names[effective]} · предпросмотр до ${policy['preview']} FPS · веб до ${policy['browser']} FPS",
                style: TextStyle(color: p.text, fontWeight: FontWeight.w600),
              ),
              const SizedBox(height: 5),
              Text(switch (effective) {
                'ECO' =>
                  'Снижает нагрузку от камеры, экрана, графики и веб-источников. После эфира камеру, возможно, придётся открыть заново.',
                'PRO' =>
                  'Допускает до 60 FPS в веб-источниках, если позволяет нагрев.',
                _ =>
                  'Ограничивает предпросмотр до 24 FPS, а веб-источники до 30 FPS.',
              }, style: hints),
              Text(
                'Заданные выходные FPS сохраняются. У USB свой лимит предпросмотра.',
                style: hints,
              ),
              const SizedBox(height: 14),
              Container(
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: p.bgButton,
                  borderRadius: BorderRadius.circular(10),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      policy['guard'] == true
                          ? 'Упреждающая защита включена'
                          : "Тепловой уровень Android ${policy['thermal']}/6",
                      style: TextStyle(
                        color: policy['guard'] == true ? p.recAmber : p.text,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    Text(
                      forecast == null
                          ? 'Тепловой прогноз недоступен'
                          : 'Прогноз на 10 с · ${forecast.toStringAsFixed(2)} от критического порога',
                      style: hints,
                    ),
                  ],
                ),
              ),
            ],
            SwitchListTile.adaptive(
              contentPadding: EdgeInsets.zero,
              value: oneHand,
              title: Text('Режим одной руки', style: TextStyle(color: p.text)),
              subtitle: Text(
                'Нижние кнопки и управление трансляцией — в зоне большого пальца в вертикальной ориентации.',
                style: hints,
              ),
              onChanged: saving ? null : (value) => save(layout: value),
            ),
            Divider(color: p.border),
            Text('Источники и фильтры', style: title),
            Text(
              'Среднее время обновления и отрисовки кадра в локальном OBS. Измерения могут перекрываться. Это не процент загрузки GPU.',
              style: hints,
            ),
            const SizedBox(height: 10),
            FilledButton.icon(
              onPressed: toggle,
              icon: Icon(measuring ? Icons.stop : Icons.speed),
              label: Text(
                measuring ? 'Остановить замер' : 'Замерять 20 секунд',
              ),
            ),
            if (measuring && rows.isEmpty)
              Text('Ожидание данных от источников…', style: hints),
            for (final r in rows)
              ListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(
                  [
                    if ((r['parent'] ?? '') != '') r['parent'],
                    r['name'],
                  ].join(' › '),
                  style: TextStyle(color: p.text),
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                ),
                subtitle: Text(
                  "Обновление ${(r['tickMs'] as num).toStringAsFixed(2)} · Отрисовка ${(r['renderMs'] as num).toStringAsFixed(2)} мс",
                  style: hints,
                ),
                trailing: Text(
                  '${cost(r).toStringAsFixed(2)} ms',
                  style: TextStyle(
                    color: p.primaryLight,
                    fontWeight: FontWeight.bold,
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
