// Elvis values as supertypes: a `String?` left side with a `String` right side, returned, declared as a local,
// nested, passed as an argument, and kept as `Any`, with a class property on the left.
class Tag(val label: String?)

fun pick(s: String?): CharSequence = s ?: "x"

fun nest(s: String?, t: String?): CharSequence = s ?: t ?: "x"

fun declared(s: String?): CharSequence {
    val c: CharSequence = s ?: "z"
    return c
}

fun chain(s: String?, t: String?): CharSequence {
    val c: CharSequence = s ?: t ?: "k"
    return c
}

fun takes(c: CharSequence): Int = c.length

fun argument(s: String?): Int = takes(s ?: "y")

fun asAny(s: String?): Any = s ?: "w"

fun local(s: String?): Any {
    val a: Any = s ?: "w"
    return a
}

fun property(t: Tag): CharSequence = t.label ?: "none"

fun main() {
    println(pick(null))
    println(pick("p"))
    println(nest(null, "t"))
    println(nest(null, null))
    println(declared(null))
    println(declared("d"))
    println(chain(null, null))
    println(chain(null, "c"))
    println(argument(null))
    println(argument("abc"))
    println(asAny(null))
    println(local("q"))
    println(property(Tag(null)))
    println(property(Tag("L")))
    val xs = listOf("a", null)
    println(xs.joinToString { it ?: "?" })
}
