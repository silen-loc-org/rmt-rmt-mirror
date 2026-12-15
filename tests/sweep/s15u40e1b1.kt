// Value classes over a reference (`Tag(String)`) as the parameter and the result of a Kotlin `fun interface`:
// a generic call with a lambda, a direct conversion, and a result, each a class with a mangled method.
fun interface Predicate<T> {
    fun test(t: T): Boolean
}

fun <T> filterWith(xs: List<T>, p: Predicate<T>) = xs.filter { p.test(it) }

fun interface TagPred {
    fun test(t: Tag): Boolean
}

fun interface Mk {
    fun make(): Tag
}

@JvmInline
value class Tag(val name: String)

fun check(p: TagPred, t: Tag) = p.test(t)

fun build(m: Mk): Tag = m.make()

fun main() {
    val tags = listOf(Tag("a"), Tag("bb"), Tag("ccc"))
    println(filterWith(tags) { it.name.length > 1 }.size)
    println(check(TagPred { it.name.length > 1 }, Tag("abc")))
    println(build { Tag("x") }.name)
}
