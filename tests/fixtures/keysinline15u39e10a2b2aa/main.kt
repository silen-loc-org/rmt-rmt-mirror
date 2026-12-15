@JvmInline
value class UserId(val raw: Long)

fun main() {
    val counts = HashMap<UserId, Int>()
    counts[UserId(3L)] = 2
    counts[UserId(1L)] = 5
    counts.keys.forEach { println(it.raw) }
    println(counts.keys.filter { it.raw > 1L }.size)
    println(counts.keys.any { it.raw > 2L })
    println(counts.keys.count { it.raw > 1L })
    println(counts.keys.associate { it.raw to 1 })
}
