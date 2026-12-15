pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.Commons
import "Model.js" as Model

Rectangle {
  id: root

  required property var colors
  required property color accentColor
  required property string fontFamily
  required property string heartRateState
  required property int bpm
  required property string side
  required property var history
  required property var stats
  property string autoOffWord: Model.HEART_RATE_AUTO_OFF_DEFAULT

  readonly property bool isStreaming: heartRateState === Model.HEART_RATE_STREAMING && bpm > 0
  readonly property int cardPaddingY: Style.space(20)
  readonly property int cardPaddingX: Style.space(12)
  readonly property int sparklineWidth: Style.space(104)
  readonly property int sparklineHeight: Style.space(32)
  readonly property real sparklineMinSpan: 4
  readonly property real sparklinePadY: 3
  readonly property real sparklineLineWidth: 1.75

  implicitHeight: contentRow.implicitHeight + cardPaddingY
  radius: Style.cornerRadius
  color: colors.toggleOffFill
  border.width: Style.spacing.hairline
  border.color: colors.toggleOff

  onHistoryChanged: sparkline.requestPaint()
  onAccentColorChanged: sparkline.requestPaint()

  RowLayout {
    id: contentRow
    anchors.left: parent.left
    anchors.right: parent.right
    anchors.verticalCenter: parent.verticalCenter
    anchors.leftMargin: root.cardPaddingX
    anchors.rightMargin: root.cardPaddingX
    spacing: root.cardPaddingX

    ColumnLayout {
      Layout.fillWidth: true
      spacing: Style.space(2)

      RowLayout {
        spacing: Style.space(6)

        Text {
          textFormat: Text.PlainText
          text: Model.GLYPH_HEART
          color: root.isStreaming ? root.accentColor : root.colors.quiet
          font.family: root.fontFamily
          font.pixelSize: Style.font.title
        }

        Text {
          Layout.fillWidth: true
          textFormat: Text.PlainText
          text: Model.heartRateReadout(root.heartRateState, root.bpm)
          color: root.isStreaming ? root.colors.foreground : root.colors.quiet
          font.family: root.fontFamily
          font.pixelSize: Style.font.title
          font.bold: true
          elide: Text.ElideRight
        }
      }

      Text {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        text: Model.heartRateMeta(root.heartRateState, root.side, root.stats, root.autoOffWord)
        color: root.colors.quiet
        font.family: root.fontFamily
        font.pixelSize: Style.font.caption
        elide: Text.ElideRight
      }
    }

    Canvas {
      id: sparkline
      visible: root.history && root.history.length >= 2
      Layout.preferredWidth: root.sparklineWidth
      Layout.preferredHeight: root.sparklineHeight
      antialiasing: true
      onVisibleChanged: if (visible) requestPaint()
      onWidthChanged: if (visible) requestPaint()
      onHeightChanged: if (visible) requestPaint()

      onPaint: {
        var context = getContext("2d")
        context.clearRect(0, 0, width, height)
        var points = root.history
        if (!points || points.length < 2) return
        var minValue = points[0]
        var maxValue = points[0]
        for (var i = 1; i < points.length; i++) {
          if (points[i] < minValue) minValue = points[i]
          if (points[i] > maxValue) maxValue = points[i]
        }
        var span = Math.max(root.sparklineMinSpan, maxValue - minValue)
        var usableHeight = Math.max(1, height - root.sparklinePadY * 2)
        var stepX = width / Math.max(1, points.length - 1)

        context.beginPath()
        for (var j = 0; j < points.length; j++) {
          var x = j * stepX
          var y = root.sparklinePadY + usableHeight * (1 - (points[j] - minValue) / span)
          if (j === 0) context.moveTo(x, y)
          else context.lineTo(x, y)
        }
        context.strokeStyle = root.accentColor
        context.lineWidth = root.sparklineLineWidth
        context.lineJoin = "round"
        context.lineCap = "round"
        context.stroke()
      }
    }
  }
}
