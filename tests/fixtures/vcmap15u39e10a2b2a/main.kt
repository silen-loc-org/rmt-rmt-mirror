@JvmInline
value class UserId(val raw: Long)

fun main() {
    val counts = HashMap<UserId, Int>()
    println(counts.keys.map { it.raw })
}
