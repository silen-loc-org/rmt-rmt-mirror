// A platform value class element (`HashMap<UserId, _>.keys`, `UserId!`) read through a lambda `it` by `map`, and
// through `first()` after `sortedBy`, for a value class over Long (rows 15u39e10a2b2, 15u39e10a2b2a, 15u39e10a2b2b).
@JvmInline
value class UserId(val raw: Long)

fun main() {
    val counts = HashMap<UserId, Int>()
    counts[UserId(3L)] = 2
    counts[UserId(1L)] = 5
    println(counts.keys.map { it.raw }.sorted())
    println(counts.keys.sortedBy { it.raw }.first().raw)
    println(counts.keys.sortedBy { it.raw }.map { it.raw })
}
