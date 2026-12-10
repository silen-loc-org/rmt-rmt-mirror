// A value class over Int passed through generic helpers, nullable positions and string templates.
@JvmInline
value class Score(val points: Int) {
    operator fun plus(o: Score): Score = Score(points + o.points)
    fun doubled(): Score = Score(points * 2)
}

fun <T> pick(first: T, second: T, useFirst: Boolean): T = if (useFirst) first else second

fun <T : Any> lastOrNull2(items: List<T?>): T? {
    var found: T? = null
    for (x in items) if (x != null) found = x
    return found
}

fun <T> repeatValue(x: T, times: Int): List<T> {
    val out = ArrayList<T>()
    repeat(times) { out.add(x) }
    return out
}

fun total(scores: List<Score>): Score = scores.fold(Score(0)) { acc, s -> acc + s }

class Box<T>(val value: T) {
    fun map(f: (T) -> T): Box<T> = Box(f(value))
    override fun toString(): String = "Box($value)"
}

fun main() {
    val s1 = Score(7)
    val s2 = Score(-3)
    println(s1)
    println(pick(s1, s2, true))
    println(pick(s1, s2, false))
    println(pick<Any>(s1, "text", false))
    println(pick<Score?>(null, s2, true))
    println(lastOrNull2(listOf(s1, null, s2, null)))
    println(lastOrNull2(listOf<Score?>(null, null)))
    println(repeatValue(s1, 3))
    println(repeatValue(s2.doubled(), 2).size)
    println("s1=$s1 s2=$s2 sum=${s1 + s2}")
    println("tmpl ${total(listOf(s1, s2, Score(10)))}")
    println(total(emptyList()))
    val b = Box(s1)
    println(b)
    println(b.map { it + Score(100) })
    println(b.value.points)
    val boxes = listOf(Box(s1), Box(s2), Box(Score(0)))
    println(boxes)
    println(boxes.maxBy { it.value.points })
    println(boxes.sortedBy { it.value.points }.map { it.value })
    val nullable: List<Score?> = listOf(s1, null, s2)
    println(nullable)
    println(nullable.filterNotNull().map { it.doubled() })
    println(nullable.map { it?.points ?: -1 })
    val byKey = mapOf(1 to s1, 2 to s2)
    println(byKey)
    println(byKey[2])
    println(byKey.values.map { it.points })
    val pair = Pair(s2, listOf(s1))
    println(pair)
    val (first, rest) = pair
    println("$first ${rest.single()}")
    val arr = arrayOf(s1, s2)
    println(arr.toList())
    println(arr.joinToString { "<$it>" })
    println(Score(Int.MAX_VALUE) + Score(1))
    println(s1.equals(Score(7)))
    println(s1 == s2)
    println(listOf(Score(1), Score(1)).distinct())
}
