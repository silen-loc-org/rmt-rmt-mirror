// An elvis of a safe call returned as a supertype of its own class (row 15u41e5): as a lambda result, a function
// return, a local with a declared supertype, and an expression body, over nullable and non-null receivers.
class Tag(val label: String?) {
    fun name(): String? = label?.uppercase()
}

fun labels(items: List<Any?>): String =
    items.joinToString(prefix = "[", postfix = "]") { it?.toString() ?: "null" }

fun tagNames(tags: List<Tag?>): String =
    tags.joinToString(";") { it?.name() ?: "none" }

fun pick(s: String?): CharSequence = s?.trim() ?: "blank"

fun viaLocal(s: String?): CharSequence {
    val c: CharSequence = s?.reversed() ?: "empty"
    return c
}

fun viaBody(n: String?): CharSequence = n?.trim() ?: "no-number"

fun main() {
    println(labels(listOf(1, null, "x", 2.5)))
    println(labels(emptyList()))
    println(tagNames(listOf(Tag("ab"), null, Tag(null))))
    println(pick(null))
    println(pick("  pad  "))
    println(viaLocal(null))
    println(viaLocal("abc"))
    println(viaBody(null))
    println(viaBody("  42 "))
    val words: List<String?> = listOf("one", null)
    println(words.joinToString { it?.uppercase() ?: "?" })
}
