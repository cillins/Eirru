"""Director's notes for two independent edits. Use global zero-based frame numbers."""

from eirru import shot_cue


def canal_run():
    return [
        shot_cue(0, "高位俯冲，汽车紧追繁忙街道上的摩托车", subjects=["bike", "pursuit"], highlight=True),
        shot_cue(52, "低机位倒跟摩托车穿过车流，追车从后方逼近", subjects=["bike", "pursuit"]),
        shot_cue(101, "贴近骑手后方，摩托车驶进逆行车道，迎面卡车迅速逼近", subjects=["bike", "traffic_000"]),
        shot_cue(141, "从来车方向看两车逼近，车道间的空隙越来越窄", subjects=["bike", "pursuit"]),
        shot_cue(
            153,
            "俯拍两车在逆行车道分向避让迎面卡车",
            subjects=["bike", "pursuit", "traffic_000"],
            events=[(155, "摩托车擦过车头"), (161, "追车从另一侧闪过")],
            highlight=True,
        ),
        shot_cue(
            175,
            "从追车前方看第二辆货车迎面掠过，摩托车重新出现在前方",
            subjects=["pursuit", "traffic_001", "bike"],
        ),
        shot_cue(210, "低位倒跟，追车在骑手身后重新咬紧", subjects=["bike", "pursuit"]),
        shot_cue(
            241,
            "侧后方跟拍骑手回身，左手稳住车把",
            subjects=["bike", "pistol"],
            events=[(262, "右手拔枪")],
            highlight=True,
        ),
        shot_cue(
            273,
            "骑手扭身对准后方追车",
            subjects=["bike", "pistol", "pursuit"],
            events=[(293, "骑手向后开枪")],
            highlight=True,
        ),
        shot_cue(
            295,
            "切至追车挡风玻璃特写",
            subjects=["pursuit", "face", "hit_0", "hit_1"],
            events=[
                (295, "子弹击中挡风玻璃，裂纹散开"),
                (313, "骑手再次开火"),
                (315, "第二处弹痕出现，司机低头侧身躲闪"),
            ],
            highlight=True,
        ),
        shot_cue(337, "骑手收回右手，转向前方，重新握住车把", subjects=["bike", "helmet"]),
        shot_cue(
            375, "运河上的双翼桥缓缓抬起，游船驶向桥下", subjects=["near", "far", "boat"], highlight=True
        ),
        shot_cue(422, "从骑手背后看断口逼近，追车仍在身后", subjects=["bike", "near"]),
        shot_cue(
            463,
            "侧拍摩托车沿升起的桥面加速",
            subjects=["bike", "near"],
            events=[(486, "摩托车冲出桥面，进入升格慢动作")],
            highlight=True,
        ),
        shot_cue(496, "侧面远景保持慢动作，摩托车悬在两岸之间，游船从下方驶过", subjects=["bike", "boat"]),
        shot_cue(
            546,
            "侧跟骑手在空中的姿态",
            subjects=["bike", "boat"],
            events=[(563, "摩托车慢动作飞越游船顶部")],
            highlight=True,
        ),
        shot_cue(595, "高位跟拍，摩托车越过船尾，车头向对岸桥面下降", subjects=["bike", "far"]),
        shot_cue(
            639,
            "侧面跟拍摩托车落向对岸",
            subjects=["bike", "far"],
            events=[(651, "车轮落地，悬挂压缩回弹")],
            highlight=True,
        ),
        shot_cue(664, "追车急刹，车头向下沉，轮胎在桥面留下刹车印", subjects=["pursuit", "near"]),
        shot_cue(692, "追车停在断桥边缘，摩托车已到对岸", subjects=["pursuit", "near"], highlight=True),
    ]


def undertow():
    return [
        shot_cue(
            0, "镜头沿城市主干道俯冲，汽车在车流中追赶摩托车", subjects=["bike", "pursuit"], highlight=True
        ),
        shot_cue(55, "低位倒跟摩托车穿过车流，驶向对向车道", subjects=["bike", "pursuit"]),
        shot_cue(
            106,
            "从骑手背后紧跟，摩托车逆行逼近迎面卡车",
            subjects=["bike", "traffic_000"],
            events=[(144, "骑手向右压弯避让卡车")],
            highlight=True,
        ),
        shot_cue(150, "追车从卡车另一侧擦过，转回原车道", subjects=["pursuit", "traffic_000"]),
        shot_cue(
            199,
            "侧面跟拍骑手回头盯住追车，左手稳住车把",
            subjects=["bike", "pistol"],
            events=[(218, "右手拔枪")],
            highlight=True,
        ),
        shot_cue(
            246,
            "越过骑手肩头看向追车",
            subjects=["bike", "pistol", "pursuit"],
            events=[(259, "骑手向后开枪"), (262, "子弹击中挡风玻璃，出现第一处裂纹")],
            highlight=True,
        ),
        shot_cue(
            268,
            "从挡风玻璃外紧盯司机",
            subjects=["pursuit", "face", "hit_0", "hit_1"],
            events=[(285, "骑手再次开火"), (288, "第二处裂纹散开，司机向副驾侧低头躲闪")],
            highlight=True,
        ),
        shot_cue(
            320,
            "双翼桥在游船前方缓缓抬起，露出两岸之间的水面",
            subjects=["near", "far", "boat"],
            highlight=True,
        ),
        shot_cue(342, "从追车方向跟拍摩托车驶向上桥口", subjects=["bike", "near", "pursuit"]),
        shot_cue(366, "镜头从前侧绕到车后，骑手伏低身体，悬挂随坡面起伏", subjects=["bike", "near"]),
        shot_cue(
            421,
            "摩托车沿抬起的桥面加速",
            subjects=["bike", "near"],
            events=[(438, "摩托车腾空离桥，进入升格慢动作")],
            highlight=True,
        ),
        shot_cue(
            486,
            "沿运河移动机位，保持两岸与船的相对位置",
            subjects=["bike", "boat"],
            events=[(544, "摩托车慢动作飞越游船顶部")],
            highlight=True,
        ),
        shot_cue(
            618,
            "摩托车向对岸下降，恢复常速",
            subjects=["bike", "far"],
            events=[(639, "车轮落地，悬挂压缩回弹")],
            highlight=True,
        ),
        shot_cue(
            665, "从追车近景拉高，露出刹车印，汽车急停在断桥前", subjects=["pursuit", "near"], highlight=True
        ),
        shot_cue(694, "摩托车独自驶入对岸街区", subjects=["bike"]),
    ]
