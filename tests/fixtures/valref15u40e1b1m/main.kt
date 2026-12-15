// A Kotlin fun interface whose result is a value class over a reference: the lambda is a class with the
// mangled method (`make-s4Pxd3k`) that returns the underlying `String`.
fun interface Mk {
    fun make(): Tag
}

@JvmInline
value class Tag(val name: String)

fun build(m: Mk): Tag = m.make()

fun main() {
    val t = build { Tag("x") }
    println(t.name)
}
