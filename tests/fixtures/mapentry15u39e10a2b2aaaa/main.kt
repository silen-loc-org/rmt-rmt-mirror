data class UserId(val raw: Int)

fun total(counts: HashMap<UserId, Int>): Int = counts.entries.sumOf { it.key.raw + it.value }

fun main() {
    val counts = HashMap<UserId, Int>()
    counts[UserId(1)] = 10
    counts[UserId(2)] = 20
    println(total(counts))
}
