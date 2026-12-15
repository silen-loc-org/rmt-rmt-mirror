// A platform value class element (`HashMap<UserId, _>.keys`, `UserId!`) read through a lambda `it` of `map`, over a
// value class over Long (row 15u39e10a2b2a). The `it` is checked before its property is read.
@JvmInline
value class UserId(val raw: Long)

@JvmInline
value class Tag(val name: String)

fun main() {
    val counts = HashMap<UserId, Int>()
    counts[UserId(3L)] = 2
    counts[UserId(1L)] = 5
    println(counts.keys.map { it.raw }.sorted())
    println(counts.keys.map { it.raw * 2 })
    val tags = HashMap<Tag, Int>()
    tags[Tag("b")] = 1
    println(tags.keys.map { it.name })
}
