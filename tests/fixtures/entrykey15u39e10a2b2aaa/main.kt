@JvmInline
value class UserId(val raw: Long)

fun a(m: Map<UserId, Int>) = m.entries.map { it.key.raw }
fun b(m: MutableMap<UserId, Int>) = m.entries.map { it.key.raw }

fun main() {
    val counts = HashMap<UserId, Int>()
    counts[UserId(3L)] = 2
    counts[UserId(1L)] = 5
    println(counts.entries.map { it.key.raw })
    println(a(counts))
    println(b(counts))
}
