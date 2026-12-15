// Enum whens nested in enum whens (the inner one's mapping is numbered first), a null-only enum when
// with an else, and `if (a && b) break` / `continue` in loops.
enum class Level { LOW, MID, HIGH }

enum class Mode { ON, OFF, AUTO }

fun pick(level: Level, mode: Mode?): String {
    return when (level) {
        Level.LOW -> when (mode) {
            Mode.AUTO -> "low-auto"
            Mode.ON -> "low-on"
            else -> "low-other"
        }
        Level.MID -> when (mode) {
            Mode.OFF -> "mid-off"
            null -> "mid-null"
            else -> "mid"
        }
        Level.HIGH -> "high"
    }
}

fun scan(s: String): Int {
    var count = 0
    var i = 0
    loop@ for (ch in s) {
        val mode = Mode.entries.firstOrNull { it.name.first() == ch.uppercaseChar() }
        if (mode != null && ch != 'x') break@loop
        if (ch == 'z') continue@loop
        count++
        i++
    }
    return count * 10 + i
}

fun main() {
    for (l in Level.entries) {
        for (m in Mode.entries) println(pick(l, m))
        println(pick(l, null))
    }
    println(scan("abOxz"))
    println(scan("xyz"))
    println(scan("aqqb"))
}
