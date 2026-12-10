// `maxOf` of value classes is a `Comparable` (the erased result of the generic call), passed to `println` as it is. A
// non-null cast of a call's value to a value class checks it first, then unboxes it (derived from kotlinc output).
@JvmInline
value class Version(val raw: Int) : Comparable<Version> {
    override fun compareTo(other: Version): Int = raw.compareTo(other.raw)
}

@JvmInline
value class Name(val s: String)

fun main() {
    println(maxOf(Version(3), Version(5)))
    println(minOf(Version(3), Version(5)))
    val xs: List<Any> = listOf(Name("a"), Name("b"))
    val x = xs.first() as Name
    println(x.s)
    println((xs.map { it }.first() as Name).s)
    println((xs.first() as Name?)?.s)
}
