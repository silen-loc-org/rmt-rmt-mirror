// Data classes (copy, destructuring, equals, hashCode, toString) and enums with members.
enum class Level(val weight: Int, val code: Char) {
    LOW(1, 'l'),
    MID(5, 'm'),
    HIGH(10, 'h');

    fun escalate(): Level = entries.getOrElse(ordinal + 1) { this }

    companion object {
        fun parse(c: Char): Level? = entries.firstOrNull { it.code == c }
    }
}

data class Ticket(val id: Int, val title: String, val level: Level, val tags: List<String> = emptyList())

data class Range(val lo: Int, val hi: Int) {
    val width: Int get() = hi - lo
    operator fun component3(): Int = width
}

fun Ticket.summary(): String = "#$id $title [${level.name.lowercase()}]"

fun main() {
    val t1 = Ticket(1, "crash on start", Level.HIGH, listOf("bug", "urgent"))
    val t2 = t1.copy(title = "crash on boot")
    val t3 = t2.copy(level = t2.level.escalate())
    println(t1)
    println(t2.summary())
    println(t3.summary())
    println(t1 == t1.copy())
    println(t1 == t2)
    println(t1.hashCode() == t1.copy().hashCode())
    val (id, title, level) = t2
    println("$id|$title|${level.weight}")
    val (a, b) = Range(3, 11)
    println(a + b)
    val r = Range(2, 9)
    val (x, y, w) = r
    println(x * y + w)
    println(Level.LOW.escalate().escalate().escalate())
    println(Level.parse('m'))
    println(Level.parse('z'))
    val sorted = listOf(t3, t1, t2).sortedByDescending { it.level.weight }
    println(sorted.map { it.id })
    println(Level.entries.map { it.code }.joinToString(""))
    val counts = mutableMapOf<Level, Int>()
    for (t in listOf(t1, t2, t3)) counts[t.level] = (counts[t.level] ?: 0) + 1
    println(counts)
    println(t1.tags.size + t2.tags.size)
}
