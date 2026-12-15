// A non-generic Kotlin fun interface over a value class over a reference: its method is mangled (`test-txdesME`).
fun interface TagPred {
    fun test(t: Tag): Boolean
}

@JvmInline
value class Tag(val name: String)

fun check(p: TagPred, t: Tag) = p.test(t)

fun main() {
    println(check(TagPred { it.name.length > 1 }, Tag("abc")))
}
