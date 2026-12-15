fun hex(ch: Char, sb: StringBuilder) {
    sb.append(ch.code.toString(16))
}

fun escape(ch: Char, sb: StringBuilder) {
    when (ch) {
        in '\u0000'..'\u001f' -> sb.append("\\u00").append(ch.code.toString(16).padStart(2, '0'))
        else -> sb.append(ch)
    }
}

fun main() {
    val sb = StringBuilder()
    hex('\u0001', sb)
    escape('\u0002', sb)
    escape('z', sb)
    println(sb)
}
